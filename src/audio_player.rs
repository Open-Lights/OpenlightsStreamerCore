use gstreamer::prelude::{ElementExt, GstBinExtManual};
use gstreamer_app as gst_app;
use gstreamer_player::gst;
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::{Arc, Mutex};

pub struct AudioPlayer {
    pipeline: gst::Pipeline,
    volume: Mutex<f64>,
}

impl AudioPlayer {
    pub fn new(
        hls_url: &str,
        mut producer: &Producer<f32>,
    ) -> anyhow::Result<Arc<Self>> {
        gst::init()?;

        let pipeline = gst::Pipeline::new();

        // --- Source & decode ---
        let src = gst::ElementFactory::make("souphttpsrc")?;
        src.set_property("location", &hls_url)?;

        let hlsdemux = gst::ElementFactory::make("hlsdemux")?;
        let decodebin = gst::ElementFactory::make("decodebin")?;

        // --- Common audio path ---
        let convert = gst::ElementFactory::make("audioconvert")?;
        let resample = gst::ElementFactory::make("audioresample")?;
        let tee = gst::ElementFactory::make("tee")?;

        // --- Playback branch ---
        let q_play = gst::ElementFactory::make("queue")?;
        let play_convert = gst::ElementFactory::make("audioconvert")?;
        let play_resample = gst::ElementFactory::make("audioresample")?;
        let audiosink = gst::ElementFactory::make("autoaudiosink")?;

        // --- FFT branch ---
        let q_fft = gst::ElementFactory::make("queue")?;
        let fft_convert = gst::ElementFactory::make("audioconvert")?;
        let fft_resample = gst::ElementFactory::make("audioresample")?;
        let appsink = gst::ElementFactory::make("appsink")?
            .downcast::<gst_app::AppSink>()
            .unwrap();

        appsink.set_caps(Some(
            &gst::Caps::builder("audio/x-raw")
                .field("format", &"F32LE")
                .field("channels", &1i32)
                .field("rate", &44100i32)
                .build(),
        ));

        // --- appsink callback → rtrb ---
        appsink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().unwrap();
                    let buffer = sample.buffer().unwrap();
                    let map = buffer.map_readable().unwrap();

                    let samples: &[f32] =
                        bytemuck::cast_slice(map.as_slice());

                    for &s in samples {
                        let _ = producer.push(s); // drop on overflow
                    }

                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );

        // --- Build pipeline ---
        pipeline.add_many(&[
            &src, &hlsdemux, &decodebin,
            &convert, &resample, &tee,
            &q_play, &play_convert, &play_resample, &audiosink,
            &q_fft, &fft_convert, &fft_resample, &appsink,
        ])?;

        gst::Element::link_many(&[&src, &hlsdemux])?;

        // decodebin is dynamic
        decodebin.connect_pad_added(move |_, src_pad| {
            let sink_pad = convert.static_pad("sink").unwrap();
            if !sink_pad.is_linked() {
                src_pad.link(&sink_pad).unwrap();
            }
        });

        gst::Element::link_many(&[&convert, &resample, &tee])?;
        gst::Element::link_many(&[
            &q_play, &play_convert, &play_resample, &audiosink,
        ])?;
        gst::Element::link_many(&[
            &q_fft, &fft_convert, &fft_resample, &appsink,
        ])?;

        tee.link(&q_play)?;
        tee.link(&q_fft)?;

        Ok(Arc::new(Self {
            pipeline,
            volume: Mutex::new(1.0),
        }))
    }

    pub fn play(&self) {
        let _ = self.pipeline.set_state(gst::State::Playing);
    }

    pub fn pause(&self) {
        let _ = self.pipeline.set_state(gst::State::Paused);
    }

    pub fn stop(&self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}
const RING_CAPACITY: usize = 8192; // ~185 ms @ 44.1kHz

pub struct AudioRing {
    pub producer: Producer<f32>,
    pub consumer: Consumer<f32>,
}

impl AudioRing {
    pub fn new() -> Self {
        let (producer, consumer) = RingBuffer::new(RING_CAPACITY);
        Self { producer, consumer }
    }
}
