pub mod engine;
pub mod replay;
pub mod wav;

pub use engine::{
    AudioSyncEngine, PlaybackStatus, RecordingStatus, DEFAULT_SAMPLE_RATE_HZ, PLAYBACK_SPEEDS,
};
pub use replay::{point_replay_opacity, ReplayState, REPLAY_DIM_ALPHA, REPLAY_FADE_WINDOW_MS};
pub use wav::{compute_waveform_peaks, read_wav_f32, write_wav_i16};

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::{AudioTimestamp, RecordingId};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("notaphile_audio_{tag}_{nanos}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn wav_round_trip_and_waveform_peaks() {
        let dir = temp_dir("wav");
        let path = dir.join("clip.wav");
        let samples: Vec<f32> = (0..4800)
            .map(|i| (i as f32 * 0.05).sin() * 0.75)
            .collect();
        write_wav_i16(&path, 48_000, &samples).unwrap();
        let (sr, decoded) = read_wav_f32(&path).unwrap();
        assert_eq!(sr, 48_000);
        assert_eq!(decoded.len(), 4800);

        let peaks = compute_waveform_peaks(&decoded, 32);
        assert_eq!(peaks.len(), 32);
        assert!(peaks.iter().all(|&p| p > 0.4 && p <= 1.0));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn engine_record_pause_resume_stop_seek_speed_and_replay() {
        let dir = temp_dir("engine");
        let mut engine = AudioSyncEngine::new();
        let rec_id = RecordingId(7);

        // Record 1.0s of 48kHz PCM (with a pause in between)
        engine.start_recording(rec_id, "Lecture 1").unwrap();
        engine.push_test_pcm(&vec![0.4; 24_000]);
        assert_eq!(engine.current_recording_ms(), 500);
        assert_eq!(
            engine.current_recording_timestamp(),
            Some(AudioTimestamp {
                recording_id: rec_id,
                timestamp_ms: 500
            })
        );

        engine.pause_recording();
        engine.push_test_pcm(&vec![0.9; 10_000]); // ignored while paused
        assert_eq!(engine.current_recording_ms(), 500);

        engine.resume_recording();
        engine.push_test_pcm(&vec![0.6; 24_000]);
        let meta = engine.stop_recording(&dir).unwrap().unwrap();
        assert_eq!(meta.duration_ms, 1000);
        assert_eq!(meta.waveform_peaks.len(), 160);

        // Speed cycle, play, seek, skip +/-10s
        assert!((engine.cycle_speed() - 1.25).abs() < 1e-4);
        engine.play().unwrap();
        engine.tick(0.4); // 0.4s * 1.25x = 500ms
        assert_eq!(engine.current_playhead_ms(), 500);

        engine.skip_delta_ms(-10_000);
        assert_eq!(engine.current_playhead_ms(), 0);
        engine.seek_ms(600);
        assert_eq!(engine.current_playhead_ms(), 600);

        let replay = engine.replay_state(true).unwrap();
        assert_eq!(replay.playhead_ms, 600);
        assert_eq!(
            point_replay_opacity(
                Some(AudioTimestamp {
                    recording_id: rec_id,
                    timestamp_ms: 400
                }),
                Some(&replay)
            ),
            1.0
        );
        assert_eq!(
            point_replay_opacity(
                Some(AudioTimestamp {
                    recording_id: rec_id,
                    timestamp_ms: 1500
                }),
                Some(&replay)
            ),
            REPLAY_DIM_ALPHA
        );
        let mid_alpha = point_replay_opacity(
            Some(AudioTimestamp {
                recording_id: rec_id,
                timestamp_ms: 600 + REPLAY_FADE_WINDOW_MS / 2,
            }),
            Some(&replay),
        );
        assert!(mid_alpha > REPLAY_DIM_ALPHA && mid_alpha < 1.0);

        let _ = fs::remove_dir_all(&dir);
    }
}
