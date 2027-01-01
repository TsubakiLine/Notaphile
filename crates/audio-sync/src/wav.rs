use std::fs;
use std::path::Path;

/// Writes mono 16-bit PCM WAV from normalized `[-1.0, 1.0]` `f32` samples.
pub fn write_wav_i16(path: &Path, sample_rate_hz: u32, samples: &[f32]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create audio dir failed: {e}"))?;
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: sample_rate_hz.max(8_000),
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let tmp_path = path.with_extension("wav.tmp");
    let mut writer =
        hound::WavWriter::create(&tmp_path, spec).map_err(|e| format!("create wav failed: {e}"))?;
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let q = (clamped * i16::MAX as f32).round() as i16;
        writer
            .write_sample(q)
            .map_err(|e| format!("write wav sample failed: {e}"))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("finalize wav failed: {e}"))?;
    fs::rename(&tmp_path, path).map_err(|e| format!("rename wav tmp failed: {e}"))?;
    Ok(())
}

/// Reads a WAV file and mixes channels down to mono normalized `f32` samples.
pub fn read_wav_f32(path: &Path) -> Result<(u32, Vec<f32>), String> {
    let mut reader =
        hound::WavReader::open(path).map_err(|e| format!("open wav {:?} failed: {e}", path))?;
    let spec = reader.spec();
    let ch = spec.channels.max(1) as usize;
    let sr = spec.sample_rate.max(8_000);

    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .filter_map(Result::ok)
            .collect(),
        hound::SampleFormat::Int => {
            let max_val = (1_i64 << (spec.bits_per_sample.saturating_sub(1).max(1))) as f32;
            reader
                .samples::<i32>()
                .filter_map(Result::ok)
                .map(|v| (v as f32 / max_val).clamp(-1.0, 1.0))
                .collect()
        }
    };

    if ch == 1 {
        return Ok((sr, interleaved));
    }

    let mut mono = Vec::with_capacity(interleaved.len() / ch + 1);
    for frame in interleaved.chunks(ch) {
        let sum: f32 = frame.iter().sum();
        mono.push(sum / frame.len() as f32);
    }
    Ok((sr, mono))
}

/// Downsamples PCM audio into `bucket_count` normalized peak amplitudes (`0.0..=1.0`).
pub fn compute_waveform_peaks(samples: &[f32], bucket_count: usize) -> Vec<f32> {
    if bucket_count == 0 {
        return Vec::new();
    }
    if samples.is_empty() {
        return vec![0.0; bucket_count];
    }
    let mut peaks = Vec::with_capacity(bucket_count);
    let len = samples.len();
    for b in 0..bucket_count {
        let start = (b * len) / bucket_count;
        let end = (((b + 1) * len) / bucket_count).max(start + 1).min(len);
        let peak = samples[start..end]
            .iter()
            .fold(0.0_f32, |acc, &x| acc.max(x.abs()))
            .clamp(0.0, 1.0);
        peaks.push(peak);
    }
    peaks
}
