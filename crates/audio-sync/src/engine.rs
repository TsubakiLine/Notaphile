use crate::replay::ReplayState;
use crate::wav::{compute_waveform_peaks, read_wav_f32, write_wav_i16};
use core_model::{AudioRecordingMeta, AudioTimestamp, RecordingId};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const PLAYBACK_SPEEDS: [f32; 5] = [0.7, 1.0, 1.25, 1.5, 2.0];

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum RecordingStatus {
    #[default]
    Idle,
    Recording,
    Paused,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
}

struct AudioSharedState {
    recording_active: AtomicBool,
    recording_samples: Mutex<Vec<f32>>,
    recorded_frames: AtomicU64,
    recording_sample_rate: AtomicU32,

    playing: AtomicBool,
    playback_samples: Mutex<Arc<Vec<f32>>>,
    playback_sample_rate: AtomicU32,
    playhead_frame_bits: AtomicU64,
    speed_bits: AtomicU32,
}

impl Default for AudioSharedState {
    fn default() -> Self {
        Self {
            recording_active: AtomicBool::new(false),
            recording_samples: Mutex::new(Vec::new()),
            recorded_frames: AtomicU64::new(0),
            recording_sample_rate: AtomicU32::new(DEFAULT_SAMPLE_RATE_HZ),
            playing: AtomicBool::new(false),
            playback_samples: Mutex::new(Arc::new(Vec::new())),
            playback_sample_rate: AtomicU32::new(DEFAULT_SAMPLE_RATE_HZ),
            playhead_frame_bits: AtomicU64::new(0.0_f64.to_bits()),
            speed_bits: AtomicU32::new(1.0_f32.to_bits()),
        }
    }
}

impl AudioSharedState {
    fn playhead_frame(&self) -> f64 {
        f64::from_bits(self.playhead_frame_bits.load(Ordering::Relaxed))
    }

    fn set_playhead_frame(&self, frame: f64) {
        self.playhead_frame_bits
            .store(frame.max(0.0).to_bits(), Ordering::Relaxed);
    }

    fn speed(&self) -> f32 {
        f32::from_bits(self.speed_bits.load(Ordering::Relaxed))
    }
}

#[cfg(target_os = "android")]
mod android_oboe {
    use super::AudioSharedState;
    use oboe::{
        AudioInputCallback, AudioInputStreamSafe, AudioOutputCallback, AudioOutputStreamSafe,
        AudioStream, AudioStreamAsync, AudioStreamBase, AudioStreamBuilder, DataCallbackResult,
        Input, InputPreset, Mono, Output, PerformanceMode, SharingMode, Usage,
    };
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    pub struct InputHandler {
        pub shared: Arc<AudioSharedState>,
    }

    impl AudioInputCallback for InputHandler {
        type FrameType = (f32, Mono);

        fn on_audio_ready(
            &mut self,
            _stream: &mut dyn AudioInputStreamSafe,
            audio_data: &[f32],
        ) -> DataCallbackResult {
            if self.shared.recording_active.load(Ordering::Relaxed) {
                if let Ok(mut buf) = self.shared.recording_samples.try_lock() {
                    buf.extend_from_slice(audio_data);
                    self.shared
                        .recorded_frames
                        .store(buf.len() as u64, Ordering::Relaxed);
                }
            }
            DataCallbackResult::Continue
        }
    }

    pub struct OutputHandler {
        pub shared: Arc<AudioSharedState>,
        pub pcm_cache: Arc<Vec<f32>>,
    }

    impl AudioOutputCallback for OutputHandler {
        type FrameType = (f32, Mono);

        fn on_audio_ready(
            &mut self,
            _stream: &mut dyn AudioOutputStreamSafe,
            audio_data: &mut [f32],
        ) -> DataCallbackResult {
            if !self.shared.playing.load(Ordering::Relaxed) {
                audio_data.fill(0.0);
                return DataCallbackResult::Continue;
            }
            if let Ok(guard) = self.shared.playback_samples.try_lock() {
                if !Arc::ptr_eq(&self.pcm_cache, &guard) {
                    self.pcm_cache = Arc::clone(&guard);
                }
            }

            let pcm = &self.pcm_cache;
            if pcm.is_empty() {
                audio_data.fill(0.0);
                self.shared.playing.store(false, Ordering::Relaxed);
                return DataCallbackResult::Continue;
            }

            let speed = self.shared.speed().clamp(0.5, 2.5) as f64;
            let start_pos_bits = self.shared.playhead_frame_bits.load(Ordering::Relaxed);
            let mut pos = f64::from_bits(start_pos_bits);
            let max_idx = pcm.len() - 1;

            for out_sample in audio_data.iter_mut() {
                let idx = pos as usize;
                if idx >= max_idx {
                    *out_sample = 0.0;
                    self.shared.playing.store(false, Ordering::Relaxed);
                } else {
                    let frac = (pos - idx as f64) as f32;
                    let a = pcm[idx];
                    let b = pcm[idx + 1];
                    *out_sample = a + (b - a) * frac;
                    pos += speed;
                }
            }
            if self.shared.playing.load(Ordering::Relaxed) {
                let next_bits = pos.min(pcm.len() as f64).max(0.0).to_bits();
                let _ = self.shared.playhead_frame_bits.compare_exchange(
                    start_pos_bits,
                    next_bits,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
            }
            DataCallbackResult::Continue
        }
    }

    pub struct OboeStreams {
        input: Option<AudioStreamAsync<Input, InputHandler>>,
        output: Option<AudioStreamAsync<Output, OutputHandler>>,
    }

    impl Default for OboeStreams {
        fn default() -> Self {
            Self {
                input: None,
                output: None,
            }
        }
    }

    impl OboeStreams {
        pub fn start_input(&mut self, shared: Arc<AudioSharedState>) -> Result<u32, String> {
            self.stop_input();
            let mut stream = AudioStreamBuilder::default()
                .set_direction::<Input>()
                .set_performance_mode(PerformanceMode::None)
                .set_sharing_mode(SharingMode::Shared)
                .set_input_preset(InputPreset::Generic)
                .set_format::<f32>()
                .set_channel_count::<Mono>()
                .set_sample_rate(super::DEFAULT_SAMPLE_RATE_HZ as i32)
                .set_callback(InputHandler {
                    shared: Arc::clone(&shared),
                })
                .open_stream()
                .map_err(|e| format!("oboe open input stream failed: {e:?}"))?;
            let sr = stream.get_sample_rate().max(8_000) as u32;
            shared.recording_sample_rate.store(sr, Ordering::Relaxed);
            if let Err(err) = stream.start() {
                log::error!("oboe start input stream failed: {err:?}");
            }
            self.input = Some(stream);
            Ok(sr)
        }

        pub fn stop_input(&mut self) {
            if let Some(mut s) = self.input.take() {
                let _ = s.stop();
                let _ = s.close();
            }
        }

        pub fn start_output(&mut self, shared: Arc<AudioSharedState>, sample_rate_hz: u32) -> Result<(), String> {
            self.stop_output();
            let pcm_cache = shared
                .playback_samples
                .lock()
                .map(|g| Arc::clone(&g))
                .unwrap_or_default();
            let mut stream = AudioStreamBuilder::default()
                .set_direction::<Output>()
                .set_performance_mode(PerformanceMode::LowLatency)
                .set_usage(Usage::Media)
                .set_format::<f32>()
                .set_channel_count::<Mono>()
                .set_sample_rate(sample_rate_hz as i32)
                .set_callback(OutputHandler { shared, pcm_cache })
                .open_stream()
                .map_err(|e| format!("oboe open output stream failed: {e:?}"))?;
            if let Err(err) = stream.start() {
                log::error!("oboe start output stream failed: {err:?}");
            }
            self.output = Some(stream);
            Ok(())
        }

        pub fn stop_output(&mut self) {
            if let Some(mut s) = self.output.take() {
                let _ = s.stop();
                let _ = s.close();
            }
        }
    }

    impl Drop for OboeStreams {
        fn drop(&mut self) {
            self.stop_input();
            self.stop_output();
        }
    }
}

/// Manages AAudio capture/playback, WAV persistence, variable-speed seek, and stroke sync.
pub struct AudioSyncEngine {
    shared: Arc<AudioSharedState>,
    pub rec_status: RecordingStatus,
    pub active_rec_id: Option<RecordingId>,
    pub active_rec_name: String,

    pub playback_status: PlaybackStatus,
    pub loaded_rec_id: Option<RecordingId>,
    pub loaded_duration_ms: u64,
    pub loaded_peaks: Vec<f32>,
    stt_read_cursor: usize,
    pub speed_index: usize,

    #[cfg(target_os = "android")]
    streams: android_oboe::OboeStreams,
}

impl Default for AudioSyncEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioSyncEngine {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(AudioSharedState::default()),
            rec_status: RecordingStatus::Idle,
            active_rec_id: None,
            active_rec_name: String::new(),
            playback_status: PlaybackStatus::Stopped,
            loaded_rec_id: None,
            loaded_duration_ms: 0,
            loaded_peaks: Vec::new(),
            stt_read_cursor: 0,
            speed_index: 1, // 1.0x
            #[cfg(target_os = "android")]
            streams: android_oboe::OboeStreams::default(),
        }
    }

    pub fn start_recording(&mut self, id: RecordingId, name: impl Into<String>) -> Result<(), String> {
        self.stop();
        if let Ok(mut buf) = self.shared.recording_samples.lock() {
            buf.clear();
        }
        self.shared.recorded_frames.store(0, Ordering::Relaxed);
        self.stt_read_cursor = 0;
        self.shared
            .recording_sample_rate
            .store(DEFAULT_SAMPLE_RATE_HZ, Ordering::Relaxed);

        self.active_rec_id = Some(id);
        self.active_rec_name = name.into();
        self.rec_status = RecordingStatus::Recording;
        self.shared.recording_active.store(true, Ordering::Relaxed);

        #[cfg(target_os = "android")]
        {
            if let Err(err) = self.streams.start_input(Arc::clone(&self.shared)) {
                self.shared.recording_active.store(false, Ordering::Relaxed);
                self.rec_status = RecordingStatus::Idle;
                self.active_rec_id = None;
                return Err(err);
            }
        }
        Ok(())
    }

    /// Drains newly recorded audio since the last call, downsampled to 16kHz mono PCM16 LE bytes,
    /// suitable for feeding Android's `SpeechRecognizer` via `EXTRA_AUDIO_SOURCE`.
    pub fn drain_stt_pcm16_16k(&mut self) -> Vec<u8> {
        let sr = self
            .shared
            .recording_sample_rate
            .load(Ordering::Relaxed)
            .max(8_000) as f64;
        let Ok(buf) = self.shared.recording_samples.lock() else {
            return Vec::new();
        };
        if self.stt_read_cursor >= buf.len() {
            return Vec::new();
        }
        let slice = &buf[self.stt_read_cursor..];
        let step = sr / 16_000.0;
        let out_frames = ((slice.len() as f64) / step).floor() as usize;
        if out_frames == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(out_frames * 2);
        for i in 0..out_frames {
            let src_idx = ((i as f64) * step) as usize;
            let sample = slice.get(src_idx).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
            let s16 = (sample * 32767.0) as i16;
            out.extend_from_slice(&s16.to_le_bytes());
        }
        let consumed = ((out_frames as f64) * step).floor() as usize;
        self.stt_read_cursor = (self.stt_read_cursor + consumed).min(buf.len());
        out
    }

    pub fn pause_recording(&mut self) {
        if self.rec_status == RecordingStatus::Recording {
            self.rec_status = RecordingStatus::Paused;
            self.shared.recording_active.store(false, Ordering::Relaxed);
        }
    }

    pub fn resume_recording(&mut self) {
        if self.rec_status == RecordingStatus::Paused {
            self.rec_status = RecordingStatus::Recording;
            self.shared.recording_active.store(true, Ordering::Relaxed);
        }
    }

    /// Stops recording, writes `<rec_id>.wav`, computes waveform peaks, and returns metadata.
    pub fn stop_recording(&mut self, audio_dir: &Path) -> Result<Option<AudioRecordingMeta>, String> {
        if self.rec_status == RecordingStatus::Idle {
            return Ok(None);
        }
        self.shared.recording_active.store(false, Ordering::Relaxed);
        self.rec_status = RecordingStatus::Idle;

        #[cfg(target_os = "android")]
        self.streams.stop_input();

        let Some(rec_id) = self.active_rec_id.take() else {
            return Ok(None);
        };
        let sr = self.shared.recording_sample_rate.load(Ordering::Relaxed).max(8_000);
        let samples = self
            .shared
            .recording_samples
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default();

        let duration_ms = ((samples.len() as u64) * 1000) / sr as u64;
        let file_name = format!("rec_{}.wav", rec_id.0);
        if let Err(err) = write_wav_i16(&audio_dir.join(&file_name), sr, &samples) {
            if let Ok(mut g) = self.shared.recording_samples.lock() {
                *g = samples;
            }
            self.active_rec_id = Some(rec_id);
            self.rec_status = RecordingStatus::Paused;
            return Err(err);
        }
        let waveform_peaks = compute_waveform_peaks(&samples, 160);

        let meta = AudioRecordingMeta {
            id: rec_id,
            name: std::mem::take(&mut self.active_rec_name),
            sample_rate_hz: sr,
            duration_ms,
            file_name,
            waveform_peaks: waveform_peaks.clone(),
            transcript: Vec::new(),
        };

        // Immediately load newly recorded audio for instant playback & review.
        if let Ok(mut slot) = self.shared.playback_samples.lock() {
            *slot = Arc::new(samples);
        }
        self.shared.playback_sample_rate.store(sr, Ordering::Relaxed);
        self.shared.set_playhead_frame(0.0);
        self.loaded_rec_id = Some(rec_id);
        self.loaded_duration_ms = duration_ms;
        self.loaded_peaks = waveform_peaks;
        self.playback_status = PlaybackStatus::Stopped;

        Ok(Some(meta))
    }

    pub fn current_recording_ms(&self) -> u64 {
        let frames = self.shared.recorded_frames.load(Ordering::Relaxed);
        let sr = self.shared.recording_sample_rate.load(Ordering::Relaxed).max(8_000) as u64;
        (frames * 1000) / sr
    }

    pub fn current_recording_timestamp(&self) -> Option<AudioTimestamp> {
        let rec_id = self.active_rec_id?;
        if self.rec_status == RecordingStatus::Idle {
            return None;
        }
        Some(AudioTimestamp {
            recording_id: rec_id,
            timestamp_ms: self.current_recording_ms(),
        })
    }

    /// Loads an existing recording WAV from disk for playback & Note Replay.
    pub fn load_recording(
        &mut self,
        audio_dir: &Path,
        meta: &AudioRecordingMeta,
    ) -> Result<(), String> {
        self.stop();
        let (sr, samples) = read_wav_f32(&audio_dir.join(&meta.file_name))?;
        let duration_ms = ((samples.len() as u64) * 1000) / sr as u64;
        let peaks = if meta.waveform_peaks.is_empty() {
            compute_waveform_peaks(&samples, 160)
        } else {
            meta.waveform_peaks.clone()
        };

        if let Ok(mut slot) = self.shared.playback_samples.lock() {
            *slot = Arc::new(samples);
        }
        self.shared.playback_sample_rate.store(sr, Ordering::Relaxed);
        self.shared.set_playhead_frame(0.0);
        self.loaded_rec_id = Some(meta.id);
        self.loaded_duration_ms = duration_ms;
        self.loaded_peaks = peaks;
        self.playback_status = PlaybackStatus::Stopped;
        Ok(())
    }

    pub fn play(&mut self) -> Result<(), String> {
        if self.loaded_rec_id.is_none() {
            return Ok(());
        }
        if self.current_playhead_ms() >= self.loaded_duration_ms && self.loaded_duration_ms > 0 {
            self.shared.set_playhead_frame(0.0);
        }
        self.playback_status = PlaybackStatus::Playing;
        self.shared.playing.store(true, Ordering::Relaxed);

        #[cfg(target_os = "android")]
        {
            let sr = self.shared.playback_sample_rate.load(Ordering::Relaxed).max(8_000);
            self.streams.start_output(Arc::clone(&self.shared), sr)?;
        }
        Ok(())
    }

    pub fn pause(&mut self) {
        if self.playback_status == PlaybackStatus::Playing {
            self.playback_status = PlaybackStatus::Paused;
            self.shared.playing.store(false, Ordering::Relaxed);
        }
    }

    pub fn stop(&mut self) {
        self.playback_status = PlaybackStatus::Stopped;
        self.shared.playing.store(false, Ordering::Relaxed);
        self.shared.set_playhead_frame(0.0);
        #[cfg(target_os = "android")]
        self.streams.stop_output();
    }

    pub fn seek_ms(&mut self, ms: u64) {
        let clamped_ms = ms.min(self.loaded_duration_ms);
        let sr = self.shared.playback_sample_rate.load(Ordering::Relaxed).max(8_000) as f64;
        self.shared.set_playhead_frame((clamped_ms as f64 * sr) / 1000.0);
    }

    pub fn skip_delta_ms(&mut self, delta_ms: i64) {
        let cur = self.current_playhead_ms() as i64;
        let next = (cur + delta_ms).clamp(0, self.loaded_duration_ms as i64) as u64;
        self.seek_ms(next);
    }

    pub fn speed(&self) -> f32 {
        self.shared.speed()
    }

    pub fn set_speed(&mut self, speed: f32) {
        let clamped = speed.clamp(0.5, 2.5);
        self.shared
            .speed_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
        if let Some((idx, _)) = PLAYBACK_SPEEDS
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| ((*a - clamped).abs()).total_cmp(&(*b - clamped).abs()))
        {
            self.speed_index = idx;
        }
    }

    pub fn cycle_speed(&mut self) -> f32 {
        self.speed_index = (self.speed_index + 1) % PLAYBACK_SPEEDS.len();
        let next = PLAYBACK_SPEEDS[self.speed_index];
        self.set_speed(next);
        next
    }

    pub fn current_playhead_ms(&self) -> u64 {
        let frame = self.shared.playhead_frame();
        let sr = self.shared.playback_sample_rate.load(Ordering::Relaxed).max(8_000) as f64;
        ((frame * 1000.0) / sr).round() as u64
    }

    /// Syncs playback status on Android (detecting EOF) and advances playhead on host tests.
    pub fn tick(&mut self, _dt_secs: f32) {
        #[cfg(not(target_os = "android"))]
        if self.playback_status == PlaybackStatus::Playing {
            let sr = self.shared.playback_sample_rate.load(Ordering::Relaxed).max(8_000) as f64;
            let advance = (_dt_secs.max(0.0) as f64) * sr * self.speed() as f64;
            let next = self.shared.playhead_frame() + advance;
            let max_frames = (self.loaded_duration_ms as f64 * sr) / 1000.0;
            if next >= max_frames {
                self.shared.set_playhead_frame(max_frames);
                self.shared.playing.store(false, Ordering::Relaxed);
                self.playback_status = PlaybackStatus::Paused;
            } else {
                self.shared.set_playhead_frame(next);
            }
        }

        #[cfg(target_os = "android")]
        if self.playback_status == PlaybackStatus::Playing
            && !self.shared.playing.load(Ordering::Relaxed)
        {
            self.playback_status = PlaybackStatus::Paused;
        }
    }

    /// Returns the active `ReplayState` when Note Replay dimming should be rendered.
    pub fn replay_state(&self, dim_enabled: bool) -> Option<ReplayState> {
        if !dim_enabled || self.playback_status == PlaybackStatus::Stopped {
            return None;
        }
        let rec_id = self.loaded_rec_id?;
        Some(ReplayState {
            active: true,
            recording_id: rec_id,
            playhead_ms: self.current_playhead_ms(),
        })
    }

    /// Appends synthetic PCM samples while recording (for unit tests).
    pub fn push_test_pcm(&self, samples: &[f32]) {
        if self.shared.recording_active.load(Ordering::Relaxed) {
            if let Ok(mut buf) = self.shared.recording_samples.lock() {
                buf.extend_from_slice(samples);
                self.shared
                    .recorded_frames
                    .store(buf.len() as u64, Ordering::Relaxed);
            }
        }
    }
}
