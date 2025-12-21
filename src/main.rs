mod lighting_controller;
mod gpio;
mod fft;
mod audio_player;
mod iheartscraper;

use crate::audio_player::{AudioPlayer, AudioRing};
use crate::fft::{Analyzer, NUM_UNIQUE_CHANNELS};
use crate::gpio::RelayController;
use crate::iheartscraper::get_iheart_christmas_url;
use crate::lighting_controller::{update_lights_dynamic, LightState, CHANNEL_THRESHOLDS};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

fn main() -> anyhow::Result<()> {
    
    // GPIO setup
    let pin_numbers = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let relays = RelayController::new(&pin_numbers)?;

    // FFT channel
    let audio_ring = AudioRing::new();
    let producer = audio_ring.producer;
    let consumer = audio_ring.consumer;

    // FFT & light control thread
    let hls_url = get_iheart_christmas_url()?;

    // FFT thread
    start_analyzer_thread(consumer, relays);

    // Audio playback thread
    let player = AudioPlayer::new(&hls_url, &producer)?;
    player.play();

    // Main thread (reserved for web frontend)
    loop {
        thread::sleep(Duration::from_secs(1));
        // TODO Do web server
    }
}

pub fn start_analyzer_thread(
    mut consumer: rtrb::Consumer<f32>,
    relays: Arc<RelayController>,
) {
    thread::spawn(move || {
        let mut analyzer = Analyzer::new();
        let mut smoothed = [0.0f32; NUM_UNIQUE_CHANNELS];
        let mut states = CHANNEL_THRESHOLDS.map(LightState::new);

        loop {
            while let Ok(sample) = consumer.pop() {
                if let Some(channels) =
                    analyzer.push_sample(sample, &mut smoothed)
                {
                    update_lights_dynamic(
                        &channels,
                        &*relays,
                        &mut states,
                    );
                }
            }

            // Prevent busy spinning
            thread::sleep(Duration::from_micros(200));
        }
    });
}
