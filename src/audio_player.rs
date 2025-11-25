use gstreamer_player::{gst, Player};
use std::sync::{Arc, Mutex};
use gstreamer_app as gst_app;
use std::sync::mpsc::Sender;
use gstreamer::prelude::{ElementExt, GstBinExtManual};
use crate::iheartscraper::get_iheart_christmas_url;

pub struct AudioPlayer {
    player: Mutex<Player>,
    volume: Mutex<f32>,
}

impl AudioPlayer {
    /// Initialize GStreamer (safe to call multiple times)
    pub fn new() -> Arc<Self> {
        gst::init().expect("Failed to init GStreamer");

        let player = Player::new(None, None);

        Arc::new(Self {
            player: Mutex::new(player),
            volume: Mutex::new(1.0),
        })
    }

    /// Load a new HLS URL (or any supported stream)
    pub fn load(&self) {
        let mut p = self.player.lock().unwrap();
        if let Ok(url) = get_iheart_christmas_url() {
            p.set_uri(Some(&*url));
        }
    }

    /// Start playback
    pub fn play(&self) {
        let mut p = self.player.lock().unwrap();
        p.play();
    }

    /// Pause playback
    pub fn pause(&self) {
        let mut p = self.player.lock().unwrap();
        p.pause();
    }

    /// Set volume (0.0 - 1.0)
    pub fn set_volume(&self, value: f32) {
        let clamped = value.clamp(0.0, 1.0);

        // Store internal volume
        {
            let mut v = self.volume.lock().unwrap();
            *v = clamped;
        }

        // Apply to GStreamer
        let mut p = self.player.lock().unwrap();
        p.set_volume(clamped as f64);
    }

    /// Get the current volume (0.0 - 1.0)
    pub fn get_volume(&self) -> f32 {
        *self.volume.lock().unwrap()
    }
}

pub fn start_pcm_pipeline(hls_url: &str, sender: Sender<f32>) -> anyhow::Result<()> {
    gst::init()?;

    // Build pipeline: decode audio to raw f32 PCM
    let pipeline = gst::Pipeline::new();

    let src = gst::ElementFactory::make("souphttpsrc")?;
    src.set_property("location", &hls_url)?;

    let hlsdemux = gst::ElementFactory::make("hlsdemux")?;
    let decodebin = gst::ElementFactory::make("decodebin")?;
    let convert = gst::ElementFactory::make("audioconvert")?;
    let resample = gst::ElementFactory::make("audioresample")?;
    let appsink = gst::ElementFactory::make("appsink")?
        .dynamic_cast::<gst_app::AppSink>()
        .unwrap();

    appsink.set_caps(Some(&gst::Caps::builder("audio/x-raw")
        .field("format", &"F32LE")
        .field("channels", &1i32)
        .field("rate", &44100i32)
        .build()));

    appsink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |appsink| {
                let sample = appsink.pull_sample().unwrap();
                let buffer = sample.buffer().unwrap();
                let map = buffer.map_readable().unwrap();
                let data = map.as_slice();

                for chunk in data.chunks_exact(4) {
                    let sample_f32 = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                    sender.send(sample_f32).unwrap();
                }

                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );

    pipeline.add_many(&[&src, &hlsdemux, &decodebin, &convert, &resample, &appsink])?;
    gst::Element::link_many(&[&src, &hlsdemux])?;
    gst::Element::link_many(&[&decodebin, &convert, &resample, &appsink])?;

    pipeline.set_state(gst::State::Playing)?;
    Ok(())
}
