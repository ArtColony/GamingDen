//! The little of RIFF/WAVE the speech service needs: PCM16 samples and a
//! loudness envelope for mouth movement.

pub struct Wav {
    pub rate: u32,
    /// Mono samples (channels averaged).
    pub samples: Vec<i16>,
}

impl Wav {
    pub fn duration_ms(&self) -> u64 {
        if self.rate == 0 {
            return 0;
        }
        self.samples.len() as u64 * 1000 / self.rate as u64
    }
}

/// A 16-bit mono RIFF/WAVE file of the samples times `gain`.
pub fn encode(w: &Wav, gain: f64) -> Vec<u8> {
    let size = w.samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + size).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // one channel
    out.extend_from_slice(&w.rate.to_le_bytes());
    out.extend_from_slice(&(w.rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size.to_le_bytes());
    for s in &w.samples {
        out.extend_from_slice(&((*s as f64 * gain).round() as i16).to_le_bytes()); // `as` saturates
    }
    out
}

/// Parse a 16-bit PCM WAV file.
pub fn parse(bytes: &[u8]) -> Result<Wav, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".into());
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let mut pos = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32_at(pos + 4) as usize;
        let body = pos + 8;
        if id == b"fmt " && body + 16 <= bytes.len() {
            fmt = Some((u16_at(body), u16_at(body + 2), u32_at(body + 4), u16_at(body + 14)));
        } else if id == b"data" {
            let (format, channels, rate, bits) = fmt.ok_or("data chunk before fmt chunk")?;
            if !(format == 1 || format == 0xFFFE) || bits != 16 || channels == 0 || rate < 8000 {
                return Err(format!("unsupported WAV: format {format}, {bits} bit, {channels} ch, {rate} Hz"));
            }
            // A streamed file may carry a size of 0 or 0xFFFFFFFF: take what is there.
            let end = if size == 0 || body + size > bytes.len() { bytes.len() } else { body + size };
            let ch = channels as usize;
            let samples = bytes[body..end]
                .chunks_exact(2 * ch)
                .map(|frame| {
                    let sum: i32 = frame
                        .chunks_exact(2)
                        .map(|s| i16::from_le_bytes([s[0], s[1]]) as i32)
                        .sum();
                    (sum / ch as i32) as i16
                })
                .collect();
            return Ok(Wav { rate, samples });
        }
        pos = body + size + (size & 1);
    }
    Err("no data chunk".into())
}

/// RMS loudness in 0..1 at about `hz` values per second, relative to the
/// loudest window of the clip (so every voice opens the mouth fully).
pub fn envelope(wav: &Wav, hz: u32) -> Vec<f64> {
    let window = (wav.rate / hz.max(1)).max(1) as usize;
    let rms: Vec<f64> = wav
        .samples
        .chunks(window)
        .map(|c| (c.iter().map(|&s| (s as f64) * (s as f64)).sum::<f64>() / c.len() as f64).sqrt())
        .collect();
    let peak = rms.iter().cloned().fold(0.0_f64, f64::max);
    if peak < 50.0 {
        return vec![0.0; rms.len()];
    }
    let floor = (peak * 0.04).max(60.0);
    rms.iter()
        .map(|r| {
            let v = ((r - floor) / (peak - floor)).clamp(0.0, 1.0);
            (v * 1000.0).round() / 1000.0
        })
        .collect()
}

#[cfg(test)]
pub(crate) fn test_wav(rate: u32, samples: &[i16]) -> Vec<u8> {
    let mut b = vec![];
    let data_len = (samples.len() * 2) as u32;
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoded_samples_read_back_louder() {
        let w = parse(&encode(&Wav { rate: 16000, samples: vec![0, 100, -200, 30000] }, 2.0)).unwrap();
        assert_eq!((w.rate, w.samples), (16000, vec![0, 200, -400, i16::MAX]));
    }

    #[test]
    fn parses_and_measures() {
        // one second: half silence, half a loud square wave
        let mut samples = vec![0i16; 8000];
        samples.extend((0..8000).map(|i| if i % 2 == 0 { 9000 } else { -9000 }));
        let wav = parse(&test_wav(16000, &samples)).unwrap();
        assert_eq!(wav.rate, 16000);
        assert_eq!(wav.duration_ms(), 1000);
        let env = envelope(&wav, 30);
        assert!((30..=31).contains(&env.len()), "{}", env.len());
        assert_eq!(env[2], 0.0);
        assert_eq!(env[25], 1.0);
        assert!(parse(b"not a wav").is_err());
    }
}
