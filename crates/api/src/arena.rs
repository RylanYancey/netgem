use bitvec::vec::BitVec;

/// A key that can be used to access a value in an Arena.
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

    pub const fn into_bits(self) -> u32 {
        self.index as u32 | ((self.generation as u32) << 16)
    }

    pub const fn from_bits(u: u32) -> Self {
        Self {
            index: u as u16,
            generation: (u >> 16) as u16,
        }
    }
}

struct Slot<T> {
    value: Option<T>,
    generation: u16,
}

impl<T> Slot<T> {
    const fn empty() -> Self {
        Self {
            value: None,
            generation: 0,
        }
    }

    unsafe fn cast_lifetime<'a, 'b>(&'a mut self) -> &'b mut T {
        unsafe { &mut *(self.value.as_mut().unwrap() as *mut T) }
    }
}

type Occupancy = usize;

/// An box-backed arena.
/// Capacity must be less than or equal to usize::BITS.
pub struct ArenaBox<T> {
    slots: Box<[Slot<T>]>,
    occupied: Occupancy,
    len: usize,
}

impl<T> ArenaBox<T> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity <= Occupancy::BITS as usize);
        Self {
            slots: Box::from_iter((0..capacity).map(|_| Slot::empty())),
            occupied: 0,
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub fn insert(&mut self, val: T) -> Result<Index, T> {
        let j = self.occupied.trailing_ones() as usize;
        let Some(slot) = self.slots.get_mut(j) else {
            return Err(val);
        };
        self.occupied |= 1 << j;
        slot.value = Some(val);
        let ret = Index::new(j, slot.generation);
        self.len += 1;
        Ok(ret)
    }

    pub fn insert_deferred(&mut self, i: Index, val: T) -> Result<Option<(Index, T)>, T> {
        let j = i.index as usize;
        let Some(slot) = self.slots.get_mut(j) else {
            return Err(val);
        };
        let ret = if let Some(old) = slot.value.replace(val) {
            if slot.generation == i.generation {
                None
            } else {
                Some((Index::new(j, slot.generation), old))
            }
        } else {
            self.occupied |= 1 << j;
            self.len += 1;
            None
        };
        slot.generation = i.generation;
        Ok(ret)
    }

    pub fn remove(&mut self, i: Index) -> Option<T> {
        let j = i.index as usize;
        if let Some(slot) = self.slots.get_mut(j) {
            if slot.generation == i.generation {
                if let Some(val) = slot.value.take() {
                    self.occupied ^= 1 << j;
                    slot.generation = slot.generation.wrapping_add(1);
                    self.len -= 1;
                    return Some(val);
                }
            }
        }
        None
    }

    #[inline]
    pub fn get(&self, i: Index) -> Option<&T> {
        if let Some(slot) = self.slots.get(i.index as usize) {
            if slot.generation == i.generation {
                return slot.value.as_ref();
            }
        }
        None
    }

    #[inline]
    pub fn get_mut(&mut self, i: Index) -> Option<&mut T> {
        if let Some(slot) = self.slots.get_mut(i.index as usize) {
            if slot.generation == i.generation {
                return slot.value.as_mut();
            }
        }
        None
    }

    pub fn indices(&self) -> impl Iterator<Item = Index> {
        BitIter(self.occupied).map(|i| Index::new(i, self.slots[i].generation))
    }

    pub fn iter(&self) -> impl Iterator<Item = (Index, &T)> {
        BitIter(self.occupied).map(|i| {
            let slot = &self.slots[i];
            (Index::new(i, slot.generation), slot.value.as_ref().unwrap())
        })
    }

    pub fn iter_mut<'a>(&'a mut self) -> impl Iterator<Item = (Index, &'a mut T)> {
        BitIter(self.occupied).map(|i| {
            let slot = &mut self.slots[i];
            (Index::new(i, slot.generation), unsafe {
                slot.cast_lifetime()
            })
        })
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        BitIter(self.occupied).map(|i| self.slots[i].value.as_ref().unwrap())
    }

    pub fn values_mut<'a>(&'a mut self) -> impl Iterator<Item = &'a mut T> {
        BitIter(self.occupied).map(|i| unsafe { self.slots[i].cast_lifetime() })
    }
}

pub struct BitIter(Occupancy);

impl Iterator for BitIter {
    type Item = usize;
    fn next(&mut self) -> Option<Self::Item> {
        if self.0 == 0 {
            None
        } else {
            let j = self.0.trailing_zeros();
            self.0 ^= 1 << j;
            Some(j as usize)
        }
    }
}

/// Vector-backed arena.
pub struct Arena<T> {
    slots: Vec<Slot<T>>,
    occupied: BitVec,
    len: usize,
}

impl<T> Arena<T> {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            occupied: BitVec::new(),
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub fn insert(&mut self, val: T) -> Index {
        let i = self.occupied.first_zero().unwrap_or_else(|| {
            self.reserve(1);
            self.slots.len() - 1
        });
        self.occupied.set(i, true);
        self.len += 1;
        let slot = &mut self.slots[i];
        slot.value = Some(val);
        Index::new(i, slot.generation)
    }

    pub fn insert_deferred(&mut self, i: Index, val: T) -> Option<(Index, T)> {
        let j = i.index as usize;
        if self.slots.len() >= j {
            self.reserve((self.slots.len() - j) + 1);
        }
        let slot = &mut self.slots[j];
        let ret = if let Some(old) = slot.value.replace(val) {
            Some((Index::new(j, slot.generation), old))
        } else {
            self.occupied.set(j, true);
            self.len += 1;
            None
        };
        let ret = ret.filter(|v| v.0.generation == i.generation);
        slot.generation = i.generation;
        ret
    }

    pub fn reserve(&mut self, additional: usize) {
        if additional != 0 {
            let new_size = self.slots.len() + additional;
            self.slots.resize_with(new_size, Slot::empty);
            self.occupied.resize(new_size, false);
        }
    }

    pub fn remove(&mut self, i: Index) -> Option<T> {
        let j = i.index as usize;
        if let Some(slot) = self.slots.get_mut(j) {
            if slot.generation == i.generation {
                if let Some(val) = slot.value.take() {
                    self.occupied.set(j, false);
                    self.len -= 1;
                    slot.generation = slot.generation.wrapping_add(1);
                    return Some(val);
                }
            }
        }
        None
    }

    #[inline]
    pub fn get(&self, i: Index) -> Option<&T> {
        if let Some(slot) = self.slots.get(i.index as usize) {
            if slot.generation == i.generation {
                return slot.value.as_ref();
            }
        }
        None
    }

    #[inline]
    pub fn get_mut(&mut self, i: Index) -> Option<&mut T> {
        if let Some(slot) = self.slots.get_mut(i.index as usize) {
            if slot.generation == i.generation {
                return slot.value.as_mut();
            }
        }
        None
    }

    pub fn indices(&self) -> impl Iterator<Item = Index> {
        self.occupied
            .iter_ones()
            .map(|i| Index::new(i, self.slots[i].generation))
    }

    pub fn iter(&self) -> impl Iterator<Item = (Index, &T)> {
        self.occupied.iter_ones().map(|i| {
            let slot = &self.slots[i];
            (Index::new(i, slot.generation), slot.value.as_ref().unwrap())
        })
    }

    pub fn iter_mut<'a>(&'a mut self) -> impl Iterator<Item = (Index, &'a mut T)> {
        self.occupied.iter_ones().map(|i| {
            let slot = &mut self.slots[i];
            (Index::new(i, slot.generation), unsafe {
                slot.cast_lifetime()
            })
        })
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.occupied
            .iter_ones()
            .map(|i| self.slots[i].value.as_ref().unwrap())
    }

    pub fn values_mut<'a>(&'a mut self) -> impl Iterator<Item = &'a mut T> {
        self.occupied
            .iter_ones()
            .map(|i| unsafe { self.slots[i].cast_lifetime() })
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}
