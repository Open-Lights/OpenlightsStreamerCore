use rustfft::{num_complex::Complex, FftPlanner};
use std::sync::Arc;
use rustfft::num_traits::Zero;

const FFT_SIZE: usize = 1024;
pub const NUM_UNIQUE_CHANNELS: usize = 8;
const SMOOTHING_FACTOR: f32 = 0.5;

/// Analyzer for splitting audio into 16 light-show channels
pub struct Analyzer {
    fft: Arc<dyn rustfft::Fft<f32>>,
    buffer: [f32; FFT_SIZE],
    spectrum: [Complex<f32>; FFT_SIZE],
    mags: [f32; FFT_SIZE],
    index: usize,
}

impl Analyzer {
    pub fn new() -> Self {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);

        Self {
            fft,
            buffer: [0.0; FFT_SIZE],
            spectrum: [Complex::zero(); FFT_SIZE],
            mags: [0.0; FFT_SIZE],
            index: 0,
        }
    }

    /// Push a single PCM sample into the analyzer
    /// Returns 16 channel energies when a full FFT window is ready
    pub fn push_sample(&mut self, sample: f32, smoothed: &mut [f32; NUM_UNIQUE_CHANNELS]) -> Option<[f32; NUM_UNIQUE_CHANNELS]> {
        self.buffer[self.index] = sample;
        self.index += 1;

        if self.index >= FFT_SIZE {
            self.index = 0;

            for i in 0..FFT_SIZE {
                self.spectrum[i].re = self.buffer[i];
                self.spectrum[i].im = 0.0;
            }

            self.fft.process(&mut self.spectrum);

            for i in 0..FFT_SIZE {
                self.mags[i] = self.spectrum[i].norm();
            }

            // Map FFT bins to 16 channels (custom band ranges)
            let channels = [
                band_energy(&self.mags, 0, 40),    // Channel 1,2: Bass 20–150 Hz
                band_energy(&self.mags, 40, 80),   // Channel 3,4: Low mids
                band_energy(&self.mags, 80, 160),  // Channel 5, 6: Mids
                band_energy(&self.mags, 160, 320), // Channel 7, 8: Upper mids
                band_energy(&self.mags, 320, 480), // Channel 9, 10: High mids
                band_energy(&self.mags, 480, 640), // Channel 11, 12: Highs
                band_energy(&self.mags, 640, 800), // Channel 13, 14: Cymbals / sparkle
                band_energy(&self.mags, 800, 1024),// Channel 15, 16: Ultra-high
            ];

            // Apply smoothing
            for i in 0..NUM_UNIQUE_CHANNELS {
                smoothed[i] = SMOOTHING_FACTOR * smoothed[i] + (1.0 - SMOOTHING_FACTOR) * channels[i];
            }

            return Some(*smoothed);
        }

        None
    }
}

/// Sum and average the FFT bins in a given range
fn band_energy(mags: &[f32], start_bin: usize, end_bin: usize) -> f32 {
    let sum: f32 = mags[start_bin..end_bin.min(mags.len())].iter().sum();
    sum / ((end_bin - start_bin) as f32)
}
