use num_traits::{AsPrimitive, PrimInt};
use std::{marker::PhantomData, mem::MaybeUninit, ops::BitXorAssign};

#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
pub struct Index {
    index: u16,
    generation: u16,
}

impl Index {
    const fn new(index: usize, generation: u16) -> Self {
        Self {
            index: index as u16,
            generation,
        }
    }
}

struct Slot<T> {
    value: Option<T>,
    generation: u16,
}

impl<T> Slot<T> {
    fn is_init(&self) -> bool {
        self.generation & 0xFFF == 0
    }

    fn get(&self, g: u16) -> Option<&T> {
        self.value.as_ref().filter(|_| self.generation == g)
    }

    fn get_mut(&mut self, g: u16) -> Option<&mut T> {
        self.value.as_mut().filter(|_| self.generation == g)
    }

    fn insert(&mut self, val: T) -> u16 {
        self.value = Some(val);
        self.generation
    }

    fn try_take(&mut self, generation: u16) -> Option<T> {
        if generation == self.generation {
            if self.value.is_some() {
                self.generation = self.generation.wrapping_add(1);
                return self.value.take();
            }
        }
        None
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self {
            value: None,
            generation: 0,
        }
    }
}

/// Arena with length limited to the capacity of the BitViewSized.
/// The BitViewSized is used for occupancy tracking.
pub struct Arena<T, O> {
    occupied: Aligned8<O>,
    slots: Vec<Slot<T>>,
    len: usize,
}

impl<T, O> Arena<T, O>
where
    O: Occupancy,
{
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            occupied: Aligned8(O::default()),
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub fn insert(&mut self, val: T) -> Result<Index, ()> {
        if let Ok(i) = self.occupied.0.allocate() {
            if i >= self.slots.len() {
                self.slots.resize_with(i + 1, Slot::default);
            }
            let generation = self.slots[i].insert(val);
            self.len += 1;
            Ok(Index::new(i, generation))
        } else {
            Err(())
        }
    }

    pub fn remove(&mut self, i: Index) -> Option<T> {
        let j = i.index as usize;
        let val = self.slots.get_mut(j)?.try_take(i.generation)?;
        assert!(self.occupied.0.deallocate(j));
        self.len -= 1;
        Some(val)
    }

    #[inline]
    pub fn get(&self, i: Index) -> Option<&T> {
        self.slots
            .get(i.index as usize)
            .and_then(|slot| slot.get(i.generation))
    }

    #[inline]
    pub fn get_mut(&mut self, i: Index) -> Option<&mut T> {
        self.slots
            .get_mut(i.index as usize)
            .and_then(|slot| slot.get_mut(i.generation))
    }

    pub fn iter<'a>(&'a self) -> Iter<'a, T, O::Iter> {
        Iter {
            slots: &self.slots,
            occupied: self.occupied.0.iter(),
        }
    }

    pub fn iter_mut<'a>(&'a mut self) -> IterMut<'a, T, O::Iter> {
        IterMut {
            slots: &mut self.slots,
            occupied: self.occupied.0.iter(),
        }
    }

    pub fn values<'a>(&'a self) -> impl Iterator<Item = &'a T> {
        self.iter().map(|(_, v)| v)
    }

    pub fn values_mut<'a>(&'a mut self) -> impl Iterator<Item = &'a mut T> {
        self.iter_mut().map(|(_, v)| v)
    }
}

impl<T, O> Default for Arena<T, O>
where
    O: Default,
{
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            occupied: Aligned8(O::default()),
            len: 0,
        }
    }
}

pub struct Iter<'a, T, I: Iterator<Item = usize>> {
    slots: &'a [Slot<T>],
    occupied: I,
}

impl<'a, T, I: Iterator<Item = usize>> Iterator for Iter<'a, T, I> {
    type Item = (Index, &'a T);

    fn next(&mut self) -> Option<Self::Item> {
        self.occupied.next().map(|i| {
            (
                Index::new(i, self.slots[i].generation),
                self.slots[i].value.as_ref().unwrap(),
            )
        })
    }
}

pub struct IterMut<'a, T, I: Iterator<Item = usize>> {
    slots: &'a mut [Slot<T>],
    occupied: I,
}

impl<'a, T, I: Iterator<Item = usize>> Iterator for IterMut<'a, T, I> {
    type Item = (Index, &'a mut T);

    fn next(&mut self) -> Option<Self::Item> {
        // unsafe because mutable iterator, fun
        self.occupied.next().map(|i| {
            (Index::new(i, self.slots[i].generation), unsafe {
                &mut *(self.slots[i].value.as_mut().unwrap() as *mut T)
            })
        })
    }
}

pub trait Occupancy: Default {
    type Iter: Iterator<Item = usize>;
    /// The MAX capacity of the occupancy mask, not
    /// the allocated capacity. Useful for bounded
    /// occupancies like [usize; 4].
    fn capacity() -> Option<usize>;
    /// The number of allocations.
    fn pop_count(&self) -> usize;
    /// Returns "Err(())" if out of space.
    fn allocate(&mut self) -> Result<usize, ()>;
    /// Returns "true" if index i was allocated.
    fn deallocate(&mut self, i: usize) -> bool;
    /// Iterate occupied indices.
    fn iter(&self) -> Self::Iter;
    /// Sets the bit at `i` to `to`.
    fn set(&mut self, i: usize, to: bool);
}

macro_rules! impl_occupancy {
    ($num:ident) => {
        impl Occupancy for $num {
            type Iter = BitIter<$num>;

            fn capacity() -> Option<usize> {
                Some($num::BITS as usize)
            }

            fn pop_count(&self) -> usize {
                self.count_ones() as usize
            }

            fn allocate(&mut self) -> Result<usize, ()> {
                let j = self.trailing_ones();
                if j == $num::BITS {
                    Err(())
                } else {
                    *self |= 1 << j;
                    Ok(j as usize)
                }
            }

            fn deallocate(&mut self, i: usize) -> bool {
                if i >= $num::BITS as usize {
                    return false;
                }
                let j = 1 << i;
                let prev = *self;
                *self &= !j;
                prev == *self
            }

            fn iter(&self) -> Self::Iter {
                BitIter(*self)
            }

            fn set(&mut self, i: usize, to: bool) {
                if to {
                    *self |= 1 << i;
                } else {
                    *self &= !(1 << i)
                }
            }
        }

        impl Iterator for BitIter<$num> {
            type Item = usize;

            fn next(&mut self) -> Option<Self::Item> {
                let j = self.0.trailing_zeros();
                if j >= $num::BITS {
                    None
                } else {
                    self.0 ^= 1 << j;
                    Some(j as usize)
                }
            }
        }
    };
}

impl_occupancy!(u8);
impl_occupancy!(u16);
impl_occupancy!(u32);
impl_occupancy!(u64);
impl_occupancy!(u128);
impl_occupancy!(usize);

pub struct BitIter<I>(I);

#[repr(align(8))]
struct Aligned8<T>(T);

pub struct DeferredArena<T, O> {
    slots: Vec<Slot<T>>,
    occupied: Aligned8<O>,
    len: usize,
}

impl<T, O> DeferredArena<T, O>
where
    O: Occupancy,
{
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            occupied: Aligned8(O::default()),
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub fn insert(&mut self, i: Index, val: T) -> Option<(Index, T)> {
        let j = i.index as usize;
        if j >= self.slots.len() {
            self.slots.resize_with(j + 1, Slot::default);
        }
        let slot = &mut self.slots[j];
        let ret = slot
            .value
            .replace(val)
            .map(|v| (Index::new(j, slot.generation), v));
        self.occupied.0.set(j, true);
        slot.generation = i.generation;
        if ret.is_none() {
            self.len += 1;
        }
        ret
    }

    pub fn remove(&mut self, i: Index) -> Option<T> {
        let j = i.index as usize;
        let val = self.slots.get_mut(j)?.try_take(i.generation)?;
        self.occupied.0.set(j, false);
        self.len -= 1;
        Some(val)
    }

    #[inline]
    pub fn get(&self, i: Index) -> Option<&T> {
        self.slots
            .get(i.index as usize)
            .and_then(|slot| slot.get(i.generation))
    }

    #[inline]
    pub fn get_mut(&mut self, i: Index) -> Option<&mut T> {
        self.slots
            .get_mut(i.index as usize)
            .and_then(|slot| slot.get_mut(i.generation))
    }

    pub fn iter<'a>(&'a self) -> Iter<'a, T, O::Iter> {
        Iter {
            slots: &self.slots,
            occupied: self.occupied.0.iter(),
        }
    }

    pub fn iter_mut<'a>(&'a mut self) -> IterMut<'a, T, O::Iter> {
        IterMut {
            slots: &mut self.slots,
            occupied: self.occupied.0.iter(),
        }
    }

    pub fn values<'a>(&'a self) -> impl Iterator<Item = &'a T> {
        self.iter().map(|(_, v)| v)
    }

    pub fn values_mut<'a>(&'a mut self) -> impl Iterator<Item = &'a mut T> {
        self.iter_mut().map(|(_, v)| v)
    }
}

impl<T, O> Default for DeferredArena<T, O>
where
    O: Default,
{
    fn default() -> Self {
        Self {
            occupied: Aligned8(O::default()),
            slots: Vec::new(),
            len: 0,
        }
    }
}
