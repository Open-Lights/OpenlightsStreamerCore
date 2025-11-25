use crate::gpio::RelayController;

const NUM_UNIQUE_CHANNELS: usize = 8;
pub(crate) const CHANNEL_THRESHOLDS: [f32; 8] = [
    20.0,  // Bass
    15.0,  // Low mids
    10.0,  // Mids
    8.0,   // Upper mids
    6.0,   // High mids
    5.0,   // Highs
    4.0,   // Cymbals / sparkle
    3.0,   // Ultra-high
];

/// Struct to track light state and dynamic thresholds
pub(crate) struct LightState {
    pub(crate) is_on: bool,
    threshold: f32,
    max_energy: f32,
}

impl LightState {
    pub(crate) fn new(initial_threshold: f32) -> Self {
        Self {
            is_on: false,
            threshold: initial_threshold,
            max_energy: 1.0, // avoid division by zero
        }
    }

    /// Update threshold based on recent max
    fn update_threshold(&mut self, alpha: f32) {
        // alpha: how fast the max decays (0..1)
        self.max_energy *= alpha;
        if self.max_energy < 1.0 {
            self.max_energy = 1.0; // floor to avoid too low
        }
        self.threshold = self.max_energy * 0.3; // 30% of recent max
    }

    /// Update max energy for this channel
    fn update_max(&mut self, energy: f32) {
        if energy > self.max_energy {
            self.max_energy = energy;
        }
    }
}

/// Update lights based on smoothed FFT values
pub fn update_lights_dynamic(
    smoothed: &[f32; NUM_UNIQUE_CHANNELS],
    relays: &RelayController,
    states: &mut [LightState; NUM_UNIQUE_CHANNELS],
) {
    let decay_factor = 0.95; // slower decay → keeps threshold high longer

    for (i, &energy) in smoothed.iter().enumerate() {
        states[i].update_max(energy);
        states[i].update_threshold(decay_factor);

        let currently_on = states[i].is_on;
        let threshold = states[i].threshold;

        let relay_a = i * 2;
        let relay_b = i * 2 + 1;

        if energy >= threshold && !currently_on {
            relays.set_high(relay_a).unwrap();
            relays.set_high(relay_b).unwrap();
            states[i].is_on = true;
        } else if energy < threshold && currently_on {
            relays.set_low(relay_a).unwrap();
            relays.set_low(relay_b).unwrap();
            states[i].is_on = false;
        }
    }
}