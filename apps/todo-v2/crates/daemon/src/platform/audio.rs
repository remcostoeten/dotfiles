use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, DeviceSinkBuilder, Player};
use std::f32::consts::TAU;
use std::fs::File;
use std::num::{NonZeroU16, NonZeroU32};
use std::path::Path;

/// Play an alert sound asynchronously without blocking the daemon runtime.
///
/// Supported values for `sound`:
/// - `Some("none" | "off" | "mute" | "silent")` (case-insensitive): no sound.
/// - `None` or `Some("default")`: synthesized soft two-tone chime (zero external assets).
/// - `Some(path)`: custom audio file (WAV/MP3/OGG/FLAC) decoded via `rodio`, falling back
///   to the default chime if the file cannot be opened or decoded.
///
/// Silently becomes a no-op on headless machines without an audio sink.
pub fn play_alert_sound(sound: Option<&str>) {
    if let Some(s) = sound {
        let trimmed = s.trim();
        if matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "none" | "off" | "mute" | "silent"
        ) {
            return;
        }
    }

    let spec = sound.map(|s| s.trim().to_string());
    tokio::task::spawn_blocking(move || {
        play_blocking(spec.as_deref());
    });
}

fn play_blocking(sound: Option<&str>) {
    let mut handle = match DeviceSinkBuilder::open_default_sink() {
        Ok(h) => h,
        Err(_) => {
            // Headless / SSH / container without an audio sink: silently skip.
            return;
        }
    };
    handle.log_on_drop(false);

    let player = Player::connect_new(handle.mixer());

    match sound {
        None | Some("") | Some("default") => {
            player.append(default_chime_source());
        }
        Some(path_str) => {
            let path = Path::new(path_str);
            match File::open(path).and_then(|file| {
                Decoder::try_from(file).map_err(|e| std::io::Error::other(e.to_string()))
            }) {
                Ok(source) => {
                    player.append(source);
                }
                Err(err) => {
                    eprintln!(
                        "[todod] failed to play custom sound '{}': {err} (falling back to default chime)",
                        path.display()
                    );
                    player.append(default_chime_source());
                }
            }
        }
    }

    player.sleep_until_end();
}

/// Synthesize a crisp, pleasant two-tone notification chime (A5 -> D6) in pure Rust.
fn default_chime_source() -> SamplesBuffer {
    const SAMPLE_RATE: u32 = 44_100;
    let mut samples = Vec::with_capacity((SAMPLE_RATE as f32 * 0.48) as usize);

    append_tone(&mut samples, SAMPLE_RATE, 880.0, 0.14, 0.22);
    // Tiny 25ms gap between notes
    samples.resize(samples.len() + (SAMPLE_RATE as f32 * 0.025) as usize, 0.0);
    append_tone(&mut samples, SAMPLE_RATE, 1174.66, 0.28, 0.20);

    SamplesBuffer::new(
        NonZeroU16::new(1).expect("non-zero channel count"),
        NonZeroU32::new(SAMPLE_RATE).expect("non-zero sample rate"),
        samples,
    )
}

fn append_tone(out: &mut Vec<f32>, sample_rate: u32, freq_hz: f32, duration_secs: f32, gain: f32) {
    let count = (sample_rate as f32 * duration_secs) as usize;
    let attack = (sample_rate as f32 * 0.008).max(1.0);
    for i in 0..count {
        let t = i as f32 / sample_rate as f32;
        let progress = i as f32 / count as f32;
        let env_attack = (i as f32 / attack).min(1.0);
        let env_decay = (-4.5 * progress).exp();
        // Fundamental + subtle octave harmonic for warmth
        let wave = (TAU * freq_hz * t).sin() + 0.18 * (TAU * freq_hz * 2.0 * t).sin();
        out.push(wave * gain * env_attack * env_decay);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_chime_generates_bounded_audio_samples() {
        let mut samples = Vec::new();
        append_tone(&mut samples, 44_100, 880.0, 0.10, 0.22);
        assert_eq!(samples.len(), 4_410);
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(samples.iter().any(|s| s.abs() > 0.05));
    }
}
