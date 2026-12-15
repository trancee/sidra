//! Real-time playback (spec §3.13): an emulation thread fills an SPSC ring that the audio
//! device's callback drains. The device is the master clock; the ring's back-pressure paces
//! the emulation.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use sidra_player::Config as PlayerConfig;

/// Frames rendered at a time.
const CHUNK: usize = 256;
/// How long the producer sleeps while the ring is full enough.
const IDLE: Duration = Duration::from_millis(2);

/// Frames over which an underrun fades the last frame out.
const FADE: u16 = 64;

/// What the audio callback reports to the other threads.
#[derive(Default)]
pub struct Status {
    /// Callbacks that ran out of frames before the song ended.
    pub underruns: AtomicU64,
    /// Set once the producer has finished and every frame has been played.
    pub ended: AtomicBool,
    /// While set, the device gets silence and the ring keeps its frames.
    pub paused: AtomicBool,
    /// Set while the producer seeks or loads, when running short is expected.
    pub seeking: AtomicBool,
}

/// The audio callback's side of the ring.
pub struct Output {
    ring: rtrb::Consumer<f32>,
    channels: usize,
    status: Arc<Status>,
    /// The last frame taken from the ring.
    last: [f32; 2],
    /// Frames left in an underrun's fade-out.
    fade: u16,
    /// Set by a seek until a callback is served in full: the ring is refilling.
    settling: bool,
}

impl Output {
    /// Drains interleaved stereo frames from `ring` into `channels`-wide device buffers.
    pub fn new(ring: rtrb::Consumer<f32>, channels: usize, status: Arc<Status>) -> Self {
        Self {
            ring,
            channels,
            status,
            last: [0.0; 2],
            fade: 0,
            settling: false,
        }
    }

    /// Fills one device buffer. Never allocates, locks or blocks.
    pub fn fill<S: cpal::SizedSample + cpal::FromSample<f32>>(&mut self, out: &mut [S]) {
        if self.status.paused.load(Ordering::Relaxed) {
            out.fill(S::EQUILIBRIUM);
            return;
        }
        let mut short = false;
        for frame in out.chunks_mut(self.channels) {
            let [l, r] = if self.ring.slots() >= 2 {
                self.last = [
                    self.ring.pop().unwrap_or(0.0),
                    self.ring.pop().unwrap_or(0.0),
                ];
                self.fade = FADE;
                self.last
            } else {
                short = true;
                self.fade = self.fade.saturating_sub(1);
                let gain = f32::from(self.fade) / f32::from(FADE);
                self.last.map(|x| x * gain)
            };
            match frame {
                [mono] => *mono = S::from_sample((l + r) / 2.0),
                [left, right, rest @ ..] => {
                    *left = S::from_sample(l);
                    *right = S::from_sample(r);
                    rest.fill(S::EQUILIBRIUM);
                }
                [] => {}
            }
        }
        if self.status.seeking.load(Ordering::Relaxed) {
            self.settling = true;
        }
        if !short {
            self.settling = false;
        } else if self.ring.is_abandoned() {
            self.status.ended.store(true, Ordering::Release);
        } else if !self.settling {
            self.status.underruns.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Renders stereo frames into `ring`, keeping it about `target` frames full, until `render`
/// returns fewer frames than asked for (the end) or `stop`; then drops the ring's end so the
/// callback sees the song end.
pub fn produce(
    mut render: impl FnMut(&mut [f32]) -> usize,
    mut ring: rtrb::Producer<f32>,
    target: usize,
    stop: &AtomicBool,
) {
    let mut buffer = [0.0; 2 * CHUNK];
    while !stop.load(Ordering::Relaxed) {
        let queued = (ring.buffer().capacity() - ring.slots()) / 2;
        let n = CHUNK
            .min(ring.slots() / 2)
            .min(target.saturating_sub(queued));
        if n == 0 {
            std::thread::sleep(IDLE);
            continue;
        }
        let rendered = render(&mut buffer[..2 * n]);
        if let Ok(chunk) = ring.write_chunk_uninit(2 * rendered) {
            chunk.fill_from_iter(buffer[..2 * rendered].iter().copied());
        }
        if rendered < n {
            break;
        }
    }
}

/// An output device as `sidra devices` shows it.
pub struct Device {
    pub name: String,
    /// The default config's sample rate in Hz.
    pub rate: u32,
    /// The default config's channel count.
    pub channels: u16,
    /// Whether it is the system's default output.
    pub default: bool,
}

/// One line per device: 1-based index, name, default rate and channels, and the default marked.
pub fn list(devices: &[Device]) -> String {
    let index = devices.len().to_string().len();
    let name = devices
        .iter()
        .map(|d| d.name.chars().count())
        .max()
        .unwrap_or(0);
    let mut text = String::new();
    for (i, d) in devices.iter().enumerate() {
        let line = format!(
            "{:>index$}  {:name$}  {} Hz, {} ch{}",
            i + 1,
            d.name,
            d.rate,
            d.channels,
            if d.default { "  (default)" } else { "" },
        );
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// The device `wanted` names (all digits: its 1-based index; else its exact name), or the
/// default device; an index into `devices`.
pub fn select(devices: &[Device], wanted: Option<&str>) -> Result<usize, String> {
    let Some(text) = wanted else {
        return devices
            .iter()
            .position(|d| d.default)
            .ok_or_else(|| "there is no default output device".into());
    };
    if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse::<usize>()
            .ok()
            .filter(|n| (1..=devices.len()).contains(n))
            .map(|n| n - 1)
            .ok_or_else(|| match devices.len() {
                0 => format!("--device {text}: there are no output devices"),
                1 => format!("--device {text}: there is only device 1; see `sidra devices`"),
                n => format!("--device {text}: there are devices 1–{n}; see `sidra devices`"),
            })
    } else {
        devices
            .iter()
            .position(|d| d.name == text)
            .ok_or_else(|| format!("--device {text}: no such output device; see `sidra devices`"))
    }
}

/// Of the supported `(min, max)` rate ranges, the index and rate within the player's range
/// nearest 48 kHz, for a device whose default rate the player cannot produce.
pub fn nearest_rate(ranges: &[(u32, u32)]) -> Option<(usize, u32)> {
    let (low, high) = (*PlayerConfig::RATES.start(), *PlayerConfig::RATES.end());
    ranges
        .iter()
        .enumerate()
        .filter_map(|(i, &(min, max))| {
            let (min, max) = (min.max(low), max.min(high));
            (min <= max).then(|| (i, PlayerConfig::DEFAULT_RATE.clamp(min, max)))
        })
        .min_by_key(|&(_, rate)| rate.abs_diff(PlayerConfig::DEFAULT_RATE))
}

/// Milliseconds of audio the ring holds.
const CAPACITY_MS: u32 = 150;
/// Milliseconds of audio the producer keeps queued.
const TARGET_MS: u32 = 50;

/// The host's output devices, as cpal handles and as listed.
pub fn devices() -> Result<(Vec<cpal::Device>, Vec<Device>), String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|d| d.id().ok());
    let mut handles = Vec::new();
    let mut listed = Vec::new();
    for device in host.output_devices().map_err(|e| e.to_string())? {
        let (Ok(description), Ok(config)) = (device.description(), device.default_output_config())
        else {
            continue;
        };
        listed.push(Device {
            name: description.name().to_string(),
            rate: config.sample_rate(),
            channels: config.channels(),
            default: default.is_some() && device.id().ok() == default,
        });
        handles.push(device);
    }
    Ok((handles, listed))
}

/// `device`'s default output config, or, when the player cannot produce its rate, the supported
/// config nearest 48 kHz.
pub fn stream_config(device: &cpal::Device) -> Result<cpal::SupportedStreamConfig, String> {
    use cpal::traits::DeviceTrait;
    let default = device.default_output_config().map_err(|e| e.to_string())?;
    if PlayerConfig::RATES.contains(&default.sample_rate()) {
        return Ok(default);
    }
    let ranges: Vec<_> = device
        .supported_output_configs()
        .map_err(|e| e.to_string())?
        .collect();
    let bounds: Vec<_> = ranges
        .iter()
        .map(|r| (r.min_sample_rate(), r.max_sample_rate()))
        .collect();
    let (i, rate) = nearest_rate(&bounds).ok_or_else(|| {
        format!(
            "the device supports no rate from {} to {} Hz",
            PlayerConfig::RATES.start(),
            PlayerConfig::RATES.end()
        )
    })?;
    Ok(ranges[i].with_sample_rate(rate))
}

/// Plays `render`'s frames (see [`produce`]) on `device` at `config` until they have all been
/// heard or `tick`, called on this thread about every 10 ms, returns false; the number of
/// underruns. `status` is shared with the device's callback.
pub fn play(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    render: impl FnMut(&mut [f32]) -> usize + Send + 'static,
    status: Arc<Status>,
    mut tick: impl FnMut() -> bool,
) -> Result<u64, String> {
    use cpal::traits::{DeviceTrait, StreamTrait};
    let rate = config.sample_rate();
    let frames_in = |ms: u32| (u64::from(rate) * u64::from(ms) / 1000) as usize;
    let (producer, consumer) = rtrb::RingBuffer::new(2 * frames_in(CAPACITY_MS));
    let target = frames_in(TARGET_MS);
    let stop = Arc::new(AtomicBool::new(false));
    let emulation = {
        let stop = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("sidra-emulation".into())
            .spawn(move || produce(render, producer, target, &stop))
            .map_err(|e| e.to_string())?
    };
    while consumer.slots() < 2 * target && !consumer.is_abandoned() {
        std::thread::sleep(IDLE);
    }
    let output = Output::new(
        consumer,
        usize::from(config.channels()),
        Arc::clone(&status),
    );
    let failure = Arc::new(std::sync::Mutex::new(None));
    let stream = {
        let failure = Arc::clone(&failure);
        let on_error = move |e: cpal::Error| {
            if let Ok(mut failure) = failure.lock() {
                failure.get_or_insert(e.to_string());
            }
        };
        let stream_config = config.config();
        macro_rules! build {
            ($sample:ty) => {{
                let mut output = output;
                device.build_output_stream(
                    stream_config,
                    move |data: &mut [$sample], _: &cpal::OutputCallbackInfo| output.fill(data),
                    on_error,
                    None,
                )
            }};
        }
        match config.sample_format() {
            cpal::SampleFormat::F32 => build!(f32),
            cpal::SampleFormat::F64 => build!(f64),
            cpal::SampleFormat::I16 => build!(i16),
            cpal::SampleFormat::I32 => build!(i32),
            cpal::SampleFormat::U16 => build!(u16),
            cpal::SampleFormat::U32 => build!(u32),
            cpal::SampleFormat::I8 => build!(i8),
            cpal::SampleFormat::U8 => build!(u8),
            other => {
                stop.store(true, Ordering::Relaxed);
                let _ = emulation.join();
                return Err(format!("the device's {other} samples are not supported"));
            }
        }
    };
    let result = stream.map_err(|e| e.to_string()).and_then(|stream| {
        stream.play().map_err(|e| e.to_string())?;
        loop {
            if let Some(message) = failure.lock().ok().and_then(|mut f| f.take()) {
                break Err(message);
            }
            if status.ended.load(Ordering::Acquire) {
                // Let the device play out what it was last handed.
                std::thread::sleep(Duration::from_millis(u64::from(TARGET_MS)));
                break Ok(());
            }
            if !tick() {
                break Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    stop.store(true, Ordering::Relaxed);
    let _ = emulation.join();
    result.map(|()| status.underruns.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    use std::sync::atomic::Ordering;

    /// The system allocator, counting each thread's allocations.
    struct Counting;

    thread_local! {
        static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
    }

    // SAFETY: forwards to `System` unchanged.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
            // SAFETY: the caller upholds `alloc`'s contract.
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: the caller upholds `dealloc`'s contract.
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
            // SAFETY: the caller upholds `realloc`'s contract.
            unsafe { System.realloc(ptr, layout, size) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    fn allocations() -> u64 {
        ALLOCATIONS.with(Cell::get)
    }

    fn ring(samples: &[f32]) -> rtrb::Consumer<f32> {
        let (mut producer, consumer) = rtrb::RingBuffer::new(1024);
        for &s in samples {
            producer.push(s).unwrap();
        }
        consumer
    }

    #[test]
    fn a_stereo_device_gets_the_frames_in_order() {
        let mut output = Output::new(ring(&[0.1, 0.2, 0.3, 0.4]), 2, Arc::default());
        let mut out = [9.0f32; 4];

        output.fill(&mut out);

        assert_eq!(out, [0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn a_mono_device_gets_the_mean_of_left_and_right() {
        let mut output = Output::new(ring(&[0.25, 0.75, -0.5, 0.0]), 1, Arc::default());
        let mut out = [9.0f32; 2];

        output.fill(&mut out);

        assert_eq!(out, [0.5, -0.25]);
    }

    #[test]
    fn a_surround_device_gets_left_and_right_then_silence() {
        let mut output = Output::new(ring(&[0.1, 0.2]), 4, Arc::default());
        let mut out = [9.0f32; 4];

        output.fill(&mut out);

        assert_eq!(out, [0.1, 0.2, 0.0, 0.0]);
    }

    #[test]
    fn a_starved_ring_fades_the_last_frame_out_then_falls_silent_and_counts_one_underrun() {
        let status = Arc::<Status>::default();
        let (mut producer, consumer) = rtrb::RingBuffer::new(16);
        producer.push(0.8).unwrap();
        producer.push(-0.4).unwrap();
        let mut output = Output::new(consumer, 2, Arc::clone(&status));
        let mut out = [9.0f32; 2 * 70];

        output.fill(&mut out);

        let frames = out.as_chunks::<2>().0;
        assert_eq!(frames[0], [0.8, -0.4]);
        assert_eq!(frames[32], [0.4, -0.2]);
        assert!(
            frames[1..=64]
                .windows(2)
                .all(|w| w[1][0] < w[0][0] && w[1][1] > w[0][1])
        );
        assert!(frames[64..].iter().all(|&f| f == [0.0, 0.0]));
        assert_eq!(status.underruns.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn draining_a_finished_producer_ends_the_song_without_an_underrun() {
        let status = Arc::<Status>::default();
        let mut output = Output::new(ring(&[0.1, 0.2]), 2, Arc::clone(&status));
        let mut out = [9.0f32; 2 * 4];

        output.fill(&mut out);

        assert!(status.ended.load(Ordering::Acquire));
        assert_eq!(status.underruns.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_paused_device_gets_silence_and_the_ring_keeps_its_frames() {
        let status = Arc::<Status>::default();
        status.paused.store(true, Ordering::Relaxed);
        let mut output = Output::new(ring(&[0.1, 0.2]), 2, Arc::clone(&status));
        let mut out = [9.0f32; 2 * 4];

        output.fill(&mut out);
        status.paused.store(false, Ordering::Relaxed);
        let mut resumed = [9.0f32; 2];
        output.fill(&mut resumed);

        assert_eq!(out, [0.0; 8]);
        assert_eq!(resumed, [0.1, 0.2]);
        assert_eq!(status.underruns.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn running_short_while_seeking_is_not_an_underrun() {
        let status = Arc::<Status>::default();
        status.seeking.store(true, Ordering::Relaxed);
        let (_producer, consumer) = rtrb::RingBuffer::new(16);
        let mut output = Output::new(consumer, 2, Arc::clone(&status));
        let mut out = [9.0f32; 2 * 4];

        output.fill(&mut out);

        assert_eq!(out, [0.0; 8]);
        assert_eq!(status.underruns.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn running_short_after_a_seek_until_the_ring_refills_is_not_an_underrun() {
        let status = Arc::<Status>::default();
        let (mut producer, consumer) = rtrb::RingBuffer::new(16);
        let mut output = Output::new(consumer, 2, Arc::clone(&status));
        let mut out = [0.0f32; 4];
        status.seeking.store(true, Ordering::Relaxed);
        output.fill(&mut out);
        status.seeking.store(false, Ordering::Relaxed);

        output.fill(&mut out);
        for s in [0.1, 0.2, 0.3, 0.4] {
            producer.push(s).unwrap();
        }
        output.fill(&mut out);
        assert_eq!(status.underruns.load(Ordering::Relaxed), 0);
        output.fill(&mut out);
        assert_eq!(status.underruns.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn filling_never_allocates_in_any_format_even_when_starved() {
        let status = Arc::<Status>::default();
        let (mut producer, consumer) = rtrb::RingBuffer::new(64);
        for _ in 0..16 {
            producer.push(0.5).unwrap();
        }
        let mut output = Output::new(consumer, 2, Arc::clone(&status));
        let (mut f32s, mut i16s, mut u16s) = ([0f32; 8], [0i16; 8], [0u16; 8]);
        let before = allocations();

        output.fill(&mut f32s);
        output.fill(&mut i16s);
        output.fill(&mut u16s);

        assert_eq!(allocations() - before, 0);
        assert_eq!(status.underruns.load(Ordering::Relaxed), 1);
    }

    /// A renderer whose samples count up from 0, for `frames` frames (forever when `None`).
    fn counting(frames: Option<u64>) -> impl FnMut(&mut [f32]) -> usize {
        let mut next = 0.0;
        let mut left = frames.unwrap_or(u64::MAX);
        move |buffer| {
            let n = (buffer.len() / 2).min(left as usize);
            for sample in &mut buffer[..2 * n] {
                *sample = next;
                next += 1.0;
            }
            left -= n as u64;
            n
        }
    }

    #[test]
    fn the_producer_renders_exactly_the_songs_frames_then_ends() {
        let (producer, mut consumer) = rtrb::RingBuffer::new(4096);

        produce(
            counting(Some(1000)),
            producer,
            2048,
            &AtomicBool::new(false),
        );

        assert!(consumer.is_abandoned());
        let samples: Vec<f32> = std::iter::from_fn(|| consumer.pop().ok()).collect();
        assert_eq!(samples, (0..2000).map(|n| n as f32).collect::<Vec<_>>());
    }

    #[test]
    fn the_producer_keeps_the_ring_at_most_target_full_while_it_drains() {
        let (producer, mut consumer) = rtrb::RingBuffer::new(4096);
        let drain = std::thread::spawn(move || {
            let (mut samples, mut fullest) = (Vec::new(), 0);
            while !(consumer.is_abandoned() && consumer.is_empty()) {
                fullest = fullest.max(consumer.slots());
                samples.extend(std::iter::from_fn(|| consumer.pop().ok()).take(64));
            }
            (samples, fullest)
        });

        produce(counting(Some(5000)), producer, 100, &AtomicBool::new(false));

        let (samples, fullest) = drain.join().unwrap();
        assert!(fullest <= 2 * 100, "{fullest} samples queued");
        assert_eq!(samples, (0..10_000).map(|n| n as f32).collect::<Vec<_>>());
    }

    #[test]
    fn stopping_ends_a_song_of_unknown_length() {
        let (producer, consumer) = rtrb::RingBuffer::new(64);
        let stop = Arc::new(AtomicBool::new(false));
        let stopper = {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(20));
                stop.store(true, Ordering::Relaxed);
            })
        };

        produce(counting(None), producer, 16, &stop);

        stopper.join().unwrap();
        assert!(consumer.is_abandoned());
    }

    fn devices() -> Vec<Device> {
        let device = |name: &str, rate, channels, default| Device {
            name: name.into(),
            rate,
            channels,
            default,
        };
        vec![
            device("Speakers", 48000, 2, true),
            device("USB Audio Interface", 44100, 6, false),
        ]
    }

    #[test]
    fn devices_are_listed_numbered_and_aligned_with_the_default_marked() {
        assert_eq!(
            list(&devices()),
            "1  Speakers             48000 Hz, 2 ch  (default)\n\
             2  USB Audio Interface  44100 Hz, 6 ch\n"
        );
    }

    #[test]
    fn a_device_is_chosen_by_index_by_exact_name_or_as_the_default() {
        let devices = devices();

        assert_eq!(select(&devices, Some("2")), Ok(1));
        assert_eq!(select(&devices, Some("USB Audio Interface")), Ok(1));
        assert_eq!(select(&devices, None), Ok(0));
    }

    #[test]
    fn an_unknown_device_or_index_is_named_in_the_error() {
        let devices = devices();

        assert_eq!(
            select(&devices, Some("3")),
            Err("--device 3: there are devices 1–2; see `sidra devices`".into())
        );
        assert_eq!(
            select(&devices, Some("speakers")),
            Err("--device speakers: no such output device; see `sidra devices`".into())
        );
        assert_eq!(
            select(&[], None),
            Err("there is no default output device".into())
        );
    }

    #[test]
    fn an_unusable_default_rate_falls_back_to_the_supported_rate_nearest_48_khz() {
        assert_eq!(
            nearest_rate(&[(176_400, 192_000), (8000, 192_000)]),
            Some((1, 48000))
        );
        assert_eq!(
            nearest_rate(&[(176_400, 192_000), (22050, 22050)]),
            Some((1, 22050))
        );
        assert_eq!(nearest_rate(&[(176_400, 192_000), (4000, 7000)]), None);
    }
}
