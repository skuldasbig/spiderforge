//! Ton unter Windows und Linux: ein Gerät, eine Stimme. Wie bei `PlaySound` bricht ein neuer Ton den alten ab.

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{FromSample, SampleFormat, SizedSample, Stream};
use spider_assets::Sound;
use std::sync::{Arc, Mutex, PoisonError};

/// Der laufende Ton. Rechnet auf die Kanäle und die Rate des Geräts um.
#[derive(Default)]
struct Voice {
    sound: Option<Arc<Sound>>,
    /// Stelle im Ton, in seinen eigenen Schritten
    at: f64,
}

impl Voice {
    /// Der nächste Wert für links und rechts
    fn next(&mut self, device_rate: f64) -> [f32; 2] {
        let Some(sound) = &self.sound else { return [0.0; 2] };
        let channels = usize::from(sound.channels);
        let frame = self.at as usize;
        let part = (self.at - frame as f64) as f32;
        let value = |frame: usize, side: usize| {
            let at = frame * channels + side.min(channels - 1);
            sound.samples.get(at).map(|&sample| f32::from(sample) / 32768.0)
        };
        if value(frame, 0).is_none() {
            self.sound = None;
            return [0.0; 2];
        }
        self.at += f64::from(sound.rate) / device_rate;
        [0, 1].map(|side| {
            let (now, next) = (value(frame, side).unwrap_or(0.0), value(frame + 1, side).unwrap_or(0.0));
            now + (next - now) * part
        })
    }

    fn fill<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize, rate: f64) {
        for frame in out.chunks_mut(channels) {
            let [left, right] = self.next(rate);
            let last = frame.len();
            for (i, sample) in frame.iter_mut().enumerate() {
                *sample = T::from_sample(match i {
                    0 if last == 1 => (left + right) / 2.0,
                    0 => left,
                    1 => right,
                    _ => 0.0, // weitere Lautsprecher bleiben still
                });
            }
        }
    }
}

pub struct Speaker {
    _stream: Stream,
    voice: Arc<Mutex<Voice>>,
}

impl Speaker {
    pub fn open() -> Result<Self, String> {
        let device = cpal::default_host().default_output_device().ok_or("kein Tongerät")?;
        let config = device.default_output_config().map_err(|error| error.to_string())?;
        let voice = Arc::<Mutex<Voice>>::default();
        let stream = match config.sample_format() {
            SampleFormat::F32 => stream::<f32>(&device, &config, &voice),
            SampleFormat::I16 => stream::<i16>(&device, &config, &voice),
            SampleFormat::I32 => stream::<i32>(&device, &config, &voice),
            SampleFormat::U16 => stream::<u16>(&device, &config, &voice),
            SampleFormat::U8 => stream::<u8>(&device, &config, &voice),
            other => return Err(format!("unbekannte Tonform {other}")),
        }?;
        stream.play().map_err(|error| error.to_string())?;
        Ok(Self { _stream: stream, voice })
    }

    pub fn play(&self, sound: Arc<Sound>) {
        *self.voice.lock().unwrap_or_else(PoisonError::into_inner) = Voice { sound: Some(sound), at: 0.0 };
    }
}

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    voice: &Arc<Mutex<Voice>>,
) -> Result<Stream, String> {
    let voice = voice.clone();
    let (channels, rate) = (usize::from(config.channels()), f64::from(config.sample_rate()));
    let fill = move |out: &mut [T], _: &_| {
        voice.lock().unwrap_or_else(PoisonError::into_inner).fill(out, channels, rate);
    };
    let failed = |error| eprintln!("Ton: {error}");
    device.build_output_stream((*config).into(), fill, failed, None).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(channels: u16, samples: &[i16]) -> Voice {
        Voice { sound: Some(Arc::new(Sound { channels, rate: 22050, samples: samples.to_vec() })), at: 0.0 }
    }

    /// 7.6: jede Tonform auf jedem Gerät, gleich lang und danach still
    #[test]
    fn sounds_fit_every_device() {
        let samples: Vec<i16> = (0..2205).map(|i| if i % 50 < 25 { 16384 } else { -16384 }).collect();
        for rate in [22050.0, 44100.0, 48000.0, 96000.0] {
            for channels in [1, 2, 6] {
                let mut voice = voice(1, &samples);
                let mut out = vec![9.0f32; rate as usize / 5 * channels];
                voice.fill(&mut out, channels, rate);
                let loud = out.chunks(channels).filter(|frame| frame[0].abs() > 0.1).count() as f64;
                assert!((loud / rate - 0.1).abs() < 0.01, "{rate} Hz: {} s", loud / rate);
                assert!(out[out.len() / 2 + 200..].iter().all(|&value| value == 0.0) && voice.sound.is_none());
                assert!(out.iter().all(|value| value.abs() <= 0.5));
            }
        }
        // zwei Kanäle bleiben getrennt, ein einzelner Lautsprecher bekommt beide
        let mut out = [0.0f32; 2];
        voice(2, &[16384, -8192, 0, 0]).fill(&mut out, 2, 22050.0);
        assert_eq!(out, [0.5, -0.25]);
        let mut out = [0.0f32; 1];
        voice(2, &[16384, -8192, 0, 0]).fill(&mut out, 1, 22050.0);
        assert_eq!(out, [0.125]);
    }
}
