mod lighting_controller;
mod gpio;
mod fft;
mod audio_player;
mod iheartscraper;

use crate::audio_player::{start_pcm_pipeline, AudioPlayer};
use crate::fft::{Analyzer, NUM_UNIQUE_CHANNELS};
use crate::gpio::RelayController;
use crate::iheartscraper::get_iheart_christmas_url;
use crate::lighting_controller::update_lights_dynamic;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

fn main() -> anyhow::Result<()> {
    // -------------------------------
    // GPIO setup
    // -------------------------------
    let pin_numbers = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let relays = RelayController::new(&pin_numbers)?;

    // -------------------------------
    // FFT channel
    // -------------------------------
    let (pcm_sender, pcm_receiver) = mpsc::channel::<f32>();

    // -------------------------------
    // Audio playback thread
    // -------------------------------
    thread::spawn(move || {
        let mut player = AudioPlayer::new();
        player.play();
    });

    // -------------------------------
    // FFT & light control thread
    // -------------------------------
    let hls_url = get_iheart_christmas_url()?; // iHeart scraper URL

    thread::spawn(move || {
        start_pcm_pipeline(&hls_url, pcm_sender).unwrap();
    });

    // FFT thread
    thread::spawn(move || {
        let mut analyzer = Analyzer::new();
        let mut smoothed = [0.0f32; NUM_UNIQUE_CHANNELS];
        let mut states: [lighting_controller::LightState; NUM_UNIQUE_CHANNELS] = [
            lighting_controller::LightState::new(lighting_controller::CHANNEL_THRESHOLDS[0]),
            lighting_controller::LightState::new(lighting_controller::CHANNEL_THRESHOLDS[1]),
            lighting_controller::LightState::new(lighting_controller::CHANNEL_THRESHOLDS[2]),
            lighting_controller::LightState::new(lighting_controller::CHANNEL_THRESHOLDS[3]),
            lighting_controller::LightState::new(lighting_controller::CHANNEL_THRESHOLDS[4]),
            lighting_controller::LightState::new(lighting_controller::CHANNEL_THRESHOLDS[5]),
            lighting_controller::LightState::new(lighting_controller::CHANNEL_THRESHOLDS[6]),
            lighting_controller::LightState::new(lighting_controller::CHANNEL_THRESHOLDS[7]),
        ];

        while let Ok(sample) = pcm_receiver.recv() {
            if let Some(bands) = analyzer.push_sample(sample, &mut smoothed) {
                update_lights_dynamic(&bands, &relays, &mut states);

                // Map 8 bands → 16 pins
                for (i, _) in bands.iter().enumerate() {
                    let pin_a = i * 2;
                    let pin_b = i * 2 + 1;
                    if states[i].is_on {
                        relays.set_high(pin_a).unwrap();
                        relays.set_high(pin_b).unwrap();
                    } else {
                        relays.set_low(pin_a).unwrap();
                        relays.set_low(pin_b).unwrap();
                    }
                }
            }
        }
    });

    // -------------------------------
    // Main thread (reserved for web frontend)
    // -------------------------------
    loop {
        thread::sleep(Duration::from_secs(1));
        // TODO Do web server
    }
}
