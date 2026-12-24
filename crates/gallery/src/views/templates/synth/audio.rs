//! Plays an [`Engine`] through the speakers, without ever making the audio callback wait.
//!
//! Commands go to the callback through a ring buffer, and the last samples and the time come back
//! through atomics. Without a device, or without the `sound` feature, the engine runs in silence:
//! notes, the sequence and the meters work the same.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use super::dsp::{Command, Engine, Tuning};

/// How many of the last samples can be looked at.
pub const WINDOW: usize = 1024;

/// The last samples and the time, written by whoever runs the engine and read by the window.
struct Tap {
    /// The bits of the samples, in a ring.
    ring: [AtomicU32; WINDOW],
    /// How many samples there have been.
    count: AtomicU64,
}

impl Tap {
    fn new() -> Self {
        Self {
            ring: std::array::from_fn(|_| AtomicU32::new(0)),
            count: AtomicU64::new(0),
        }
    }

    fn write(&self, sample: f32) {
        let count = self.count.load(Ordering::Relaxed);
        self.ring[count as usize % WINDOW].store(sample.to_bits(), Ordering::Relaxed);
        self.count.store(count + 1, Ordering::Release);
    }

    /// The last samples, oldest first. The newest may already have replaced a few of the oldest,
    /// which does not show in a drawing.
    fn read(&self) -> Vec<f32> {
        let count = self.count.load(Ordering::Acquire) as usize;
        (count..count + WINDOW)
            .map(|place| f32::from_bits(self.ring[place % WINDOW].load(Ordering::Relaxed)))
            .collect()
    }
}

pub struct Audio {
    tap: Arc<Tap>,
    rate: f64,
    output: Output,
}

enum Output {
    #[cfg(feature = "sound")]
    Speaker(speaker::Speaker),
    Silence(Box<Silence>),
}

/// Runs the engine as fast as time passes, for nobody to hear.
struct Silence {
    engine: Engine,
    start: Instant,
}

/// The sample rate without a device, which would have its own.
const RATE: u32 = 48_000;

/// The longest time to catch up on, in samples. After a sleep, nobody misses the rest.
const BACKLOG: u64 = RATE as u64 / 4;

impl Audio {
    /// Start the engine on the default device, or in silence. `now` is the time in the app.
    pub fn open(tuning: Tuning, now: Instant) -> Self {
        // Tests are silent, and do not depend on the machine.
        #[cfg(feature = "sound")]
        if !cfg!(test)
            && let Some(audio) = speaker::open(tuning)
        {
            return audio;
        }
        let silence = Silence {
            engine: Engine::new(RATE.into(), tuning),
            start: now,
        };
        Self {
            tap: Arc::new(Tap::new()),
            rate: RATE.into(),
            output: Output::Silence(Box::new(silence)),
        }
    }

    /// Whether the device is gone, for example because its cable was pulled. Open another one.
    pub fn is_lost(&self) -> bool {
        match &self.output {
            #[cfg(feature = "sound")]
            Output::Speaker(speaker) => speaker.is_lost(),
            Output::Silence(_) => false,
        }
    }

    pub fn send(&mut self, command: Command) {
        match &mut self.output {
            #[cfg(feature = "sound")]
            Output::Speaker(speaker) => speaker.send(command),
            Output::Silence(silence) => silence.engine.apply(command),
        }
    }

    /// Seconds of sound so far, which is the time that notes are played at.
    pub fn time(&mut self, now: Instant) -> f64 {
        #[cfg_attr(not(feature = "sound"), allow(irrefutable_let_patterns))]
        if let Output::Silence(silence) = &mut self.output {
            let elapsed = now.duration_since(silence.start).as_secs_f64();
            let behind = ((elapsed - silence.engine.time()) * self.rate).max(0.0) as u64;
            for _ in 0..behind.min(BACKLOG) {
                self.tap.write(silence.engine.sample());
            }
            if behind > BACKLOG {
                // Give up on the rest, so that time does not race.
                silence.start = now - std::time::Duration::from_secs_f64(silence.engine.time());
            }
        }
        self.tap.count.load(Ordering::Acquire) as f64 / self.rate
    }

    /// The last [`WINDOW`] samples, oldest first.
    pub fn samples(&self) -> Vec<f32> {
        self.tap.read()
    }
}

#[cfg(feature = "sound")]
mod speaker {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{
        Device, ErrorKind, FromSample, I24, SampleFormat, SizedSample, Stream, StreamConfig,
    };
    use rtrb::{Consumer, Producer, RingBuffer};

    use super::super::dsp::{Command, Engine, Tuning};
    use super::{Audio, Output, Tap};

    /// How many commands can wait for the callback, which comes around every few milliseconds.
    const QUEUE: usize = 1024;

    pub struct Speaker {
        /// The sound stops when this is dropped.
        _stream: Stream,
        commands: Producer<Command>,
        lost: Arc<AtomicBool>,
    }

    impl Speaker {
        pub fn is_lost(&self) -> bool {
            self.lost.load(Ordering::Relaxed)
        }

        pub fn send(&mut self, command: Command) {
            // The queue is only ever full if the device has stopped asking for sound.
            if self.commands.push(command).is_err() {
                self.lost.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn open(tuning: Tuning) -> Option<Audio> {
        let device = cpal::default_host().default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let format = supported.sample_format();
        let config = supported.config();
        let rate = f64::from(config.sample_rate);
        let tap = Arc::new(Tap::new());
        let (commands, queue) = RingBuffer::new(QUEUE);
        let callback = Callback {
            engine: Engine::new(rate, tuning),
            queue,
            tap: tap.clone(),
            channels: usize::from(config.channels),
        };
        let lost = Arc::new(AtomicBool::new(false));
        let stream = match format {
            SampleFormat::F32 => callback.play::<f32>(&device, config, &lost),
            SampleFormat::F64 => callback.play::<f64>(&device, config, &lost),
            SampleFormat::I16 => callback.play::<i16>(&device, config, &lost),
            SampleFormat::I24 => callback.play::<I24>(&device, config, &lost),
            SampleFormat::I32 => callback.play::<i32>(&device, config, &lost),
            SampleFormat::U8 => callback.play::<u8>(&device, config, &lost),
            SampleFormat::U16 => callback.play::<u16>(&device, config, &lost),
            _ => None,
        }?;
        Some(Audio {
            tap,
            rate,
            output: Output::Speaker(Speaker {
                _stream: stream,
                commands,
                lost,
            }),
        })
    }

    /// What the audio thread owns.
    struct Callback {
        engine: Engine,
        queue: Consumer<Command>,
        tap: Arc<Tap>,
        channels: usize,
    }

    impl Callback {
        /// Fill a buffer. The device is waiting, so this must not lock, allocate or block.
        fn fill<T: SizedSample + FromSample<f32>>(&mut self, buffer: &mut [T]) {
            while let Ok(command) = self.queue.pop() {
                self.engine.apply(command);
            }
            for frame in buffer.chunks_mut(self.channels) {
                let sample = self.engine.sample().clamp(-1.0, 1.0);
                self.tap.write(sample);
                frame.fill(T::from_sample(sample));
            }
        }

        fn play<T: SizedSample + FromSample<f32>>(
            mut self,
            device: &Device,
            config: StreamConfig,
            lost: &Arc<AtomicBool>,
        ) -> Option<Stream> {
            let lost = lost.clone();
            let on_error = move |error: cpal::Error| {
                // The stream goes on after these.
                let harmless = matches!(
                    error.kind(),
                    ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
                );
                if !harmless {
                    lost.store(true, Ordering::Relaxed);
                }
            };
            let fill = move |buffer: &mut [T], _: &cpal::OutputCallbackInfo| self.fill(buffer);
            let stream = device
                .build_output_stream(config, fill, on_error, None)
                .ok()?;
            stream.play().ok()?;
            Some(stream)
        }
    }
}
