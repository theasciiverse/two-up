//! Pennies ringing and a crowd, made here from sine waves and noise and mixed
//! on a thread of its own. Without a sound device the game is silent.

use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use log::{info, warn};

pub const RATE: u32 = 48_000;
const BLOCK: usize = 480;

#[derive(Clone, Copy, Debug)]
pub enum Noise {
    Toss,
    Clink,
    Cheer,
    Groan,
    Tick,
}

struct Mixer {
    clips: [Vec<f32>; 5],
    /// Clip, place in it, loudness.
    voices: Vec<(usize, f64, f32)>,
    muted: bool,
    quit: bool,
    loud: f32,
}

impl Mixer {
    fn new(muted: bool) -> Self {
        Self {
            clips: [toss(), clink(), crowd(true), crowd(false), tick()],
            voices: Vec::new(),
            muted,
            quit: false,
            loud: 0.0,
        }
    }

    fn next(&mut self, step: f64) -> f32 {
        let mut sum = 0.0;
        for (clip, place, loud) in &mut self.voices {
            sum += self.clips[*clip]
                .get(*place as usize)
                .copied()
                .unwrap_or(0.0)
                * *loud;
            *place += step;
        }
        let goal = if self.muted { 0.0 } else { 1.0 };
        self.loud += (goal - self.loud) * 0.002;
        (sum * self.loud).tanh() * 0.8
    }

    /// Lets go of what has been played.
    fn tidy(&mut self) {
        let clips = &self.clips;
        self.voices
            .retain(|(clip, place, _)| (*place as usize) < clips[*clip].len());
    }
}

pub struct Sound(Arc<Mutex<Mixer>>);

impl Sound {
    pub fn start(muted: bool) -> Self {
        let mixer = Arc::new(Mutex::new(Mixer::new(muted)));
        let ours = Arc::clone(&mixer);
        std::thread::spawn(move || {
            if let Err(error) = play(&ours) {
                warn!("no sound: {error}");
            }
        });
        Self(mixer)
    }

    pub fn play(&self, noise: Noise, loud: f32) {
        if let Ok(mut mixer) = self.0.lock()
            && mixer.voices.len() < 12
        {
            mixer.voices.push((noise as usize, 0.0, loud));
        }
    }

    pub fn mute(&self, muted: bool) {
        if let Ok(mut mixer) = self.0.lock() {
            mixer.muted = muted;
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        if let Ok(mut mixer) = self.0.lock() {
            mixer.quit = true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(target_os = "linux")]
fn play(mixer: &Mutex<Mixer>) -> Result<(), String> {
    let mut device = crate::alsa::Output::open()?;
    info!("sound device open at {RATE} Hz");
    let mut block = [0i16; BLOCK * 2];
    loop {
        {
            let mut mixer = mixer.lock().map_err(|_| "the game stopped")?;
            if mixer.quit {
                return Ok(());
            }
            for frame in block.chunks_exact_mut(2) {
                frame.fill((mixer.next(1.0) * 32_000.0) as i16);
            }
            mixer.tidy();
        }
        let mut rest = &block[..];
        while !rest.is_empty() {
            let taken = device.write(rest)?;
            rest = &rest[taken * 2..];
            if taken == 0 {
                if mixer.lock().map_or(true, |mixer| mixer.quit) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(3));
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn play(mixer: &Arc<Mutex<Mixer>>) -> Result<(), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no output device")?;
    let usual = device
        .default_output_config()
        .map_err(|error| error.to_string())?;
    let (rate, channels) = (usual.sample_rate(), usize::from(usual.channels()).max(1));
    let config = cpal::StreamConfig {
        channels: usual.channels(),
        sample_rate: rate,
        buffer_size: cpal::BufferSize::Default,
    };
    let ours = Arc::clone(mixer);
    let step = f64::from(RATE) / f64::from(rate.max(1));
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &_| {
                let Ok(mut mixer) = ours.lock() else { return };
                for frame in out.chunks_mut(channels) {
                    let value = mixer.next(step);
                    frame.fill(0.0);
                    frame.iter_mut().take(2).for_each(|v| *v = value);
                }
                mixer.tidy();
            },
            |error| warn!("sound: {error}"),
            None,
        )
        .map_err(|error| error.to_string())?;
    stream.play().map_err(|error| error.to_string())?;
    info!("sound device open at {rate} Hz, {channels} channels, blocks of {BLOCK}");
    while !mixer.lock().map_or(true, |mixer| mixer.quit) {
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn clip(seconds: f32, mut at: impl FnMut(f32) -> f32) -> Vec<f32> {
    let count = (seconds * RATE as f32) as usize;
    (0..count).map(|i| at(i as f32 / RATE as f32)).collect()
}

/// Bronze: partials that do not fit one another, the high ones gone first.
fn ring(t: f32, pitch: f32) -> f32 {
    [
        (1.0, 0.5, 9.0),
        (2.32, 0.35, 13.0),
        (4.25, 0.25, 20.0),
        (6.63, 0.15, 30.0),
    ]
    .iter()
    .map(|(times, loud, fade)| (t * pitch * times * TAU).sin() * loud * (-t * fade).exp())
    .sum()
}

/// Two pennies leave the kip and flutter as they turn.
fn toss() -> Vec<f32> {
    clip(1.1, |t| {
        let flutter = 0.6 + 0.4 * (t * 17.0 * TAU).sin();
        (ring(t * 0.45, 2_350.0) + ring(t * 0.45, 2_610.0)) * 0.14 * flutter
    })
}

/// On hard dirt: a dull knock and a short ring, then a smaller one.
fn clink() -> Vec<f32> {
    clip(0.6, |t| {
        let hit = |t: f32, pitch: f32| {
            if t < 0.0 {
                return 0.0;
            }
            ring(t, pitch) * 0.4 + (t * 170.0 * TAU).sin() * 0.5 * (-t * 45.0).exp()
        };
        hit(t, 2_050.0) * 0.5 + hit(t - 0.13, 2_240.0) * 0.22 + hit(t - 0.21, 2_240.0) * 0.1
    })
}

fn tick() -> Vec<f32> {
    clip(0.05, |t| (t * 900.0 * TAU).sin() * 0.15 * (-t * 90.0).exp())
}

/// A few dozen voices, each a buzz with two vowel tones: glad or sorry.
fn crowd(glad: bool) -> Vec<f32> {
    let mut rng = crate::game::Rng::new(if glad { 5 } else { 6 });
    let mut roll = |from: f32, to: f32| from + (to - from) * rng.below(1000) as f32 / 1000.0;
    let length = 1.5;
    let mut out = clip(length, |_| 0.0);
    for _ in 0..26 {
        let (start, pitch, loud) = (roll(0.0, 0.25), roll(105.0, 260.0), roll(0.4, 1.0));
        let (low, high) = if glad {
            (650.0, 1_150.0)
        } else {
            (420.0, 800.0)
        };
        let (low, high) = (low * roll(0.9, 1.1), high * roll(0.9, 1.1));
        let mut phase = 0.0f32;
        for (i, value) in out.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32 - start;
            if t < 0.0 {
                continue;
            }
            let bend = if glad {
                1.0 + 0.3 * (t * 5.0).min(1.0) - 0.1 * t
            } else {
                1.1 - 0.22 * t
            };
            phase = (phase + pitch * bend / RATE as f32).fract();
            // Bursts of the two vowel tones at the pace of the voice.
            let s = phase / (pitch * bend);
            let tone = (s * low * TAU).sin() + 0.6 * (s * high * TAU).sin();
            let shape = (t * 14.0).min(1.0) * ((length - 0.3 - t) * 2.2).clamp(0.0, 1.0);
            *value += tone * (-s * 420.0).exp() * shape * loud * 0.045;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_are_audible_and_do_not_clip() {
        for (i, clip) in Mixer::new(false).clips.iter().enumerate() {
            let peak = clip.iter().fold(0.0f32, |most, v| most.max(v.abs()));
            assert!((0.05..1.2).contains(&peak), "clip {i} peaks at {peak}");
            let end = clip.last().unwrap().abs();
            assert!(end < 0.02, "clip {i} ends at {end}");
        }
    }

    #[test]
    fn muting_silences_and_played_clips_are_let_go() {
        let mut mixer = Mixer::new(true);
        mixer.voices.push((Noise::Clink as usize, 0.0, 1.0));
        assert!((0..RATE).all(|_| mixer.next(1.0).abs() < 1e-6));
        mixer.tidy();
        assert!(mixer.voices.is_empty());
    }
}
