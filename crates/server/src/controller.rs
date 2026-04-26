use std::time::Instant;

use api::arena::{ArenaBox, Index};
use platform::VirtualGamepad;
use types::gamepad::{Buttons, GamepadState, RumbleState};

use crate::Config;

pub struct Controller {
    /// Handle used to write input events and read rumble events.
    gamepad: VirtualGamepad,

    /// Connections (remotes) to this gamepad and their state.
    connections: ArenaBox<GamepadState>,

    /// The last time the gamepad received an input event.
    last_update: Instant,
}

impl Controller {
    pub fn update(&mut self, id: Index, state: GamepadState, config: &Config) {
        if let Some(prev) = self.connections.get_mut(id) {
            self.last_update = Instant::now();
            let prev = std::mem::replace(prev, state);
            if prev != state {
                let new = if self.connections.len() == 1 {
                    state
                } else {
                    let mut combined = GamepadState::default();

                    // state for averaging axes
                    let mut dpad = AxisAverages::new(config.activation_bias);
                    let mut stick_left = AxisAverages::new(config.activation_bias);
                    let mut stick_right = AxisAverages::new(config.activation_bias);

                    // trigger activation sums for computing the average.
                    let mut trigger_sum_left = 0f32;
                    let mut trigger_sum_right = 0f32;

                    // number of connections holding each button down.
                    let mut buttons: [u8; 11] = [0u8; 11];
                    for client in self.connections.values() {
                        // Add 1 for each button pressed by this connection
                        for button in client.buttons.iter() {
                            buttons[button.bits().trailing_zeros() as usize] += 1;
                        }
                        // directional pad contribution
                        dpad.add(client.dpad_x as f32, client.dpad_y as f32);

                        // stick contributions
                        stick_left.add(client.stick_left_x as f32, client.stick_left_y as f32);
                        stick_right.add(client.stick_right_x as f32, client.stick_right_y as f32);

                        // trigger contributions
                        trigger_sum_left += client.trigger_left as f32 * config.activation_bias;
                        trigger_sum_right += client.trigger_right as f32 * config.activation_bias;
                    }

                    // average by the number of connections
                    let count = self.connections.len() as f32;

                    // activate buttons if the threshold is met
                    let threshold = (count as f32 * config.activation_threshold) as u8;
                    for (i, value) in buttons.into_iter().enumerate() {
                        if value > threshold {
                            combined.buttons |= Buttons::from_bits_retain(1 << i);
                        }
                    }

                    // average DPad and activate only if the average is greater than the threshold.
                    let threshold = 127.0 * config.activation_threshold.max(0.1);
                    let [dpad_x, dpad_y] = dpad.compute(count, threshold, -128.0, 127.0);
                    combined.dpad_x = dpad_x as i8;
                    combined.dpad_y = dpad_y as i8;

                    // Average the sticks
                    let threshold = i16::MAX as f32 * config.activation_threshold.max(0.1);
                    let [stick_x, stick_y] =
                        stick_left.compute(count, threshold, i16::MIN as f32, i16::MAX as f32);
                    combined.stick_left_x = stick_x as i16;
                    combined.stick_left_y = stick_y as i16;
                    let [stick_x, stick_y] =
                        stick_right.compute(count, threshold, i16::MIN as f32, i16::MAX as f32);
                    combined.stick_right_x = stick_x as i16;
                    combined.stick_right_y = stick_y as i16;

                    // Average triggers and activate only if the average is greater than the threshold.
                    let threshold = 255.0 * config.activation_threshold.max(0.01);
                    let left = trigger_sum_left / count;
                    let right = trigger_sum_right / count;
                    if left > threshold {
                        combined.trigger_left = left.clamp(0.0, 255.0) as u8;
                    }
                    if right > threshold {
                        combined.trigger_right = right.clamp(0.0, 255.0) as u8;
                    }

                    combined
                };

                self.gamepad.update(new);
            }
        }
    }

    pub fn rumble(&mut self) -> RumbleState {
        self.gamepad.rumble()
    }
}

#[derive(Copy, Clone, Default)]
struct AxisAverages {
    bias: f32,
    x_pos: f32,
    x_neg: f32,
    y_pos: f32,
    y_neg: f32,
}

impl AxisAverages {
    fn new(bias: f32) -> Self {
        Self {
            bias,
            ..Default::default()
        }
    }

    #[inline]
    fn add(&mut self, x: f32, y: f32) {
        if x >= 0.0 {
            self.x_pos += x * self.bias;
        } else {
            self.x_neg += x * self.bias
        }

        if y >= 0.0 {
            self.y_pos += y * self.bias
        } else {
            self.y_neg += y * self.bias
        }
    }

    #[inline]
    fn compute(&self, total: f32, threshold: f32, min: f32, max: f32) -> [f32; 2] {
        let x = if self.x_pos > self.x_neg.abs() {
            self.x_pos
        } else {
            self.x_neg
        } / total;
        let y = if self.y_pos > self.y_pos.abs() {
            self.y_pos
        } else {
            self.y_neg
        } / total;
        [
            if x.abs() > threshold { x } else { 0.0 }.clamp(min, max),
            if y.abs() > threshold { y } else { 0.0 }.clamp(min, max),
        ]
    }
}
