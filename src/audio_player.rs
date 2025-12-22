use anyhow::Result;
use ffmpeg::{
    codec,
    format,
    frame::Audio,
    media::Type
    ,
    util::{
        channel_layout::ChannelLayout,
        format::{sample::Type as SampleType, Sample},
    },
};
use ffmpeg_next as ffmpeg;
use ffmpeg_next::software::resampling::Context;
use rodio::{buffer::SamplesBuffer, OutputStream, OutputStreamBuilder, Sink};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;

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

pub struct AudioPlayer {
    _stream: OutputStream,
    sink: Arc<Sink>,
    pub(crate) volume: f32,
}

impl AudioPlayer {
    pub fn new(
        hls_url: &str,
        producer: Producer<f32>,
    ) -> Result<Arc<Self>> {
        ffmpeg::init()?;

        let stream = OutputStreamBuilder::open_default_stream()?;
        let sink = Arc::new(Sink::connect_new(stream.mixer()));

        let player = Arc::new(Self {
            _stream: stream,
            sink: sink.clone(),
            volume: 1.0,
        });

        let url = hls_url.to_string();
        let sink_for_thread = sink.clone();

        std::thread::spawn(move || {
            if let Err(e) =
                run_ffmpeg_audio(url, producer, sink_for_thread)
            {
                eprintln!("audio thread failed: {e}");
            }
        });

        Ok(player)
    }

    pub fn set_volume(&mut self, v: f32) {
        self.sink.set_volume(v);
        self.volume = v;
    }

    pub fn stop(&self) {
        self.sink.stop();
    }
    
    pub fn pause(&self) {
        self.sink.pause();
    }
    
    pub fn play(&self) {
        self.sink.play();
    }
}

fn run_ffmpeg_audio(
    url: String,
    mut producer: Producer<f32>,
    sink: Arc<Sink>,
) -> Result<()> {
    use ffmpeg_next::{
        codec, format,
        frame::Audio,
        media::Type,
        software::resampling::Context,
        util::{
            channel_layout::ChannelLayout,
            format::Sample,
            format::sample::Type as SampleType,
        },
    };

    let mut ictx = format::input(&url)?;

    let input = ictx
        .streams()
        .best(Type::Audio)
        .ok_or_else(|| anyhow::anyhow!("no audio stream"))?;

    let stream_index = input.index();

    let context = codec::context::Context::from_parameters(input.parameters())?;
    let mut decoder = context.decoder().audio()?;

    let mut resampler = Context::get(
        decoder.format(),
        decoder.channel_layout(),
        decoder.rate(),
        Sample::F32(SampleType::Packed),
        ChannelLayout::MONO,
        44_100,
    )?;

    for (stream, packet) in ictx.packets() {
        if stream.index() != stream_index {
            continue;
        }

        decoder.send_packet(&packet)?;

        let mut decoded = Audio::empty();
        while decoder.receive_frame(&mut decoded).is_ok() {
            let mut output = Audio::empty();
            resampler.run(&decoded, &mut output)?;

            let samples: &[f32] =
                bytemuck::cast_slice(output.data(0));

            // Playback
            sink.append(SamplesBuffer::new(
                1,
                44_100,
                samples.to_vec(),
            ));

            // FFT tap
            for &s in samples {
                let _ = producer.push(s);
            }
        }
    }

    Ok(())
}