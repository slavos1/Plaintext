use std::{
    fs::File,
    io::{self, Write},
    process::Command,
    time::{Duration, Instant},
};
use gtk4::gdk;

use crate::models::support_directory;

pub struct KeySoundPlayer {
    last_played: Option<Instant>,
}

impl KeySoundPlayer {
    pub fn new() -> Self {
        Self { last_played: None }
    }

    pub fn play(&mut self, keyval: gdk::Key) {
        if self
            .last_played
            .is_some_and(|last_played| last_played.elapsed() < Duration::from_millis(25))
        {
            return;
        }
        self.last_played = Some(Instant::now());

        let is_enter = keyval == gdk::Key::Return || keyval == gdk::Key::KP_Enter;
        let filename = if is_enter {
            "enter-key.wav"
        } else {
            "soft-key.wav"
        };
        let path = support_directory().join(filename);

        if !path.exists() && write_soft_key(&path, is_enter).is_err() {
            return;
        }

        if Command::new("paplay").arg(&path).spawn().is_err() {
            let _ = Command::new("aplay").arg(&path).spawn();
        }
    }
}

fn write_soft_key(path: &std::path::Path, is_enter: bool) -> io::Result<()> {
    std::fs::create_dir_all(support_directory())?;

    const SAMPLE_RATE: u32 = 44_100;
    let duration = if is_enter { 0.12 } else { 0.058 };
    let sample_count = (SAMPLE_RATE as f64 * duration) as usize;
    let mut samples = Vec::with_capacity(sample_count);

    for index in 0..sample_count {
        let time = index as f64 / SAMPLE_RATE as f64;

        let low_noise = (noise(index as i32)
            + noise(index as i32 - 1)
            + noise(index as i32 - 2)
            + noise(index as i32 - 3)
            + noise(index as i32 - 4))
            / 5.0;

        let cushion = low_noise * (-time / 0.018).exp() * 0.20;

        let warmth = if is_enter {
            // A longer, brighter two-tone sound for Enter.
            let envelope = (-time / 0.045).exp();
            ((std::f64::consts::TAU * 440.0 * time).sin() * 0.08
                + (std::f64::consts::TAU * 660.0 * time).sin() * 0.05)
                * envelope
        } else {
            (std::f64::consts::TAU * 235.0 * time).sin()
                * (-time / 0.024).exp()
                * 0.10
        };

        let sample = ((cushion + warmth) * 0.60).clamp(-1.0, 1.0);
        samples.push((sample * i16::MAX as f64) as i16);
    }

    let mut file = File::create(path)?;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + samples.len() as u32 * 2).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&SAMPLE_RATE.to_le_bytes())?;
    file.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&(samples.len() as u32 * 2).to_le_bytes())?;
    for sample in samples {
        file.write_all(&sample.to_le_bytes())?;
    }
    Ok(())
}

fn noise(index: i32) -> f64 {
    // the cast produces a large u64 resulting in panic, fix
    let mut value = (index as u64).wrapping_add(0x50F7);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D049BB133111EB);
    value ^= value >> 31;
    (value & 0xFFFF) as f64 / 32767.5 - 1.0
}
