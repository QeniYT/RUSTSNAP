use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const SAMPLE_RATE: u32 = 44_100;
const SLIDER_THROTTLE: Duration = Duration::from_millis(30);

#[derive(Clone, Copy)]
pub enum Effect {
    Tap,
    TapSoft,
    SubtleClick,
    WaterDrop,
    SliderRubber { pan: f32 },
}

struct SoundBus {
    sender: SyncSender<Effect>,
    last_slider: Mutex<Option<Instant>>,
}

static SOUND_BUS: OnceLock<SoundBus> = OnceLock::new();

fn bus() -> &'static SoundBus {
    SOUND_BUS.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel(2);
        let _ = std::thread::Builder::new()
            .name("rustsnap-ui-sounds".into())
            .spawn(move || {
                while let Ok(effect) = receiver.recv() {
                    play_effect(effect);
                }
            });
        SoundBus {
            sender,
            last_slider: Mutex::new(None),
        }
    })
}

pub fn play(effect: Effect) {
    match bus().sender.try_send(effect) {
        Ok(()) | Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {}
    }
}

pub fn play_slider(value: f32) {
    let sound_bus = bus();
    let now = Instant::now();
    let Ok(mut last_play) = sound_bus.last_slider.lock() else {
        return;
    };
    if last_play.is_some_and(|last| now.duration_since(last) < SLIDER_THROTTLE) {
        return;
    }
    if sound_bus
        .sender
        .try_send(Effect::SliderRubber {
            pan: value.clamp(0.0, 1.0),
        })
        .is_ok()
    {
        *last_play = Some(now);
    }
}

fn play_effect(effect: Effect) {
    #[cfg(target_os = "windows")]
    {
        let wave = synthesize(effect);
        const SND_MEMORY: u32 = 0x0004;
        const SND_NODEFAULT: u32 = 0x0002;
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn PlaySoundW(sound: *const u16, module: *mut std::ffi::c_void, flags: u32) -> i32;
        }
        unsafe {
            PlaySoundW(
                wave.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_NODEFAULT,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = effect;
}

#[cfg(target_os = "windows")]
fn synthesize(effect: Effect) -> Vec<u8> {
    let mut pcm = match effect {
        Effect::Tap => render_tone(1_100.0, 1_100.0, 50.0, 0.080, 6.0, 0.0, false),
        Effect::TapSoft => render_tone(760.0, 760.0, 70.0, 0.060, 10.0, 0.0, false),
        Effect::WaterDrop => render_tone(900.0, 405.0, 90.0, 0.080, 5.0, 0.0, true),
        Effect::SliderRubber { pan } => {
            render_tone(300.0, 450.0, 50.0, 0.040, 8.0, pan * 2.0 - 1.0, false)
        }
        Effect::SubtleClick => render_subtle_click(),
    };
    let data_length = pcm.len() as u32;
    let mut wave = Vec::with_capacity(44 + pcm.len());
    wave.extend_from_slice(b"RIFF");
    wave.extend_from_slice(&(36 + data_length).to_le_bytes());
    wave.extend_from_slice(b"WAVEfmt ");
    wave.extend_from_slice(&16_u32.to_le_bytes());
    wave.extend_from_slice(&1_u16.to_le_bytes());
    wave.extend_from_slice(&2_u16.to_le_bytes());
    wave.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wave.extend_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
    wave.extend_from_slice(&4_u16.to_le_bytes());
    wave.extend_from_slice(&16_u16.to_le_bytes());
    wave.extend_from_slice(b"data");
    wave.extend_from_slice(&data_length.to_le_bytes());
    wave.append(&mut pcm);
    wave
}

#[cfg(target_os = "windows")]
fn render_tone(
    start_hz: f32,
    end_hz: f32,
    duration_ms: f32,
    peak: f32,
    attack_ms: f32,
    pan: f32,
    exponential_glide: bool,
) -> Vec<u8> {
    let frames = (SAMPLE_RATE as f32 * duration_ms / 1_000.0).ceil() as usize;
    let duration = duration_ms / 1_000.0;
    let attack = attack_ms / 1_000.0;
    let pan = pan.clamp(-1.0, 1.0);
    let angle = (pan + 1.0) * std::f32::consts::PI / 4.0;
    let (left_gain, right_gain) = (angle.cos(), angle.sin());
    let mut samples = Vec::with_capacity(frames * 4);
    let mut phase = 0.0_f32;

    for frame in 0..frames {
        let t = frame as f32 / SAMPLE_RATE as f32;
        let progress = (t / duration).clamp(0.0, 1.0);
        let frequency = if exponential_glide {
            start_hz * (end_hz / start_hz).powf(progress)
        } else {
            start_hz + (end_hz - start_hz) * progress
        };
        phase += std::f32::consts::TAU * frequency / SAMPLE_RATE as f32;
        let sample = phase.sin() * envelope(t, attack, duration, peak);
        append_stereo(&mut samples, sample * left_gain, sample * right_gain);
    }
    samples
}

#[cfg(target_os = "windows")]
fn render_subtle_click() -> Vec<u8> {
    let duration = 0.040_f32;
    let frames = (SAMPLE_RATE as f32 * duration).ceil() as usize;
    let noise_duration = 0.005_f32;
    let tone_duration = 0.015_f32;
    let echo_delay = 0.019_f32;
    let echo_duration = 0.018_f32;
    let noise_alpha = 1.0 - (-std::f32::consts::TAU * 4_000.0 / SAMPLE_RATE as f32).exp();
    let mut noise_state = 0x6d2b_79f5_u32;
    let mut low_pass = 0.0_f32;
    let mut samples = Vec::with_capacity(frames * 4);

    for frame in 0..frames {
        let t = frame as f32 / SAMPLE_RATE as f32;
        noise_state = noise_state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let noise = ((noise_state >> 16) as f32 / 65_535.0) * 2.0 - 1.0;
        low_pass += noise_alpha * (noise - low_pass);
        let noise_part = low_pass * envelope(t, 0.001, noise_duration, 0.060);
        let tone_part =
            (std::f32::consts::TAU * 1_800.0 * t).sin() * envelope(t, 0.001, tone_duration, 0.030);
        let echo_t = t - echo_delay;
        let echo = if echo_t >= 0.0 {
            (std::f32::consts::TAU * 1_420.0 * echo_t).sin()
                * envelope(echo_t, 0.001, echo_duration, 0.012)
        } else {
            0.0
        };
        let sample = (noise_part + tone_part) * 0.5 + echo;
        append_stereo(&mut samples, sample, sample);
    }
    samples
}

#[cfg(target_os = "windows")]
fn envelope(t: f32, attack: f32, duration: f32, peak: f32) -> f32 {
    const FLOOR: f32 = 0.0001;
    if t < 0.0 || t >= duration || peak <= 0.0 {
        return 0.0;
    }
    if t < attack {
        FLOOR * (peak / FLOOR).powf(t / attack.max(f32::EPSILON))
    } else {
        let decay = ((t - attack) / (duration - attack).max(f32::EPSILON)).clamp(0.0, 1.0);
        peak * (FLOOR / peak).powf(decay)
    }
}

#[cfg(target_os = "windows")]
fn append_stereo(samples: &mut Vec<u8>, left: f32, right: f32) {
    for sample in [left, right] {
        let pcm = (sample * i16::MAX as f32)
            .round()
            .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        samples.extend_from_slice(&pcm.to_le_bytes());
    }
}
