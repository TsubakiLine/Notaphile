use core_model::{AudioTimestamp, RecordingId};

pub const REPLAY_DIM_ALPHA: f32 = 0.20;
pub const REPLAY_FADE_WINDOW_MS: u64 = 250;

/// Active Note Replay playback cursor used to dim future ink and reveal strokes in real time.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ReplayState {
    pub active: bool,
    pub recording_id: RecordingId,
    pub playhead_ms: u64,
}

/// Computes the opacity multiplier (`0.20..=1.0`) for a stroke sample during Note Replay.
pub fn point_replay_opacity(
    audio_time: Option<AudioTimestamp>,
    replay: Option<&ReplayState>,
) -> f32 {
    let Some(r) = replay else {
        return 1.0;
    };
    if !r.active {
        return 1.0;
    }
    let Some(ts) = audio_time else {
        return 1.0;
    };
    if ts.recording_id != r.recording_id {
        return 1.0;
    }

    if ts.timestamp_ms <= r.playhead_ms {
        1.0
    } else if ts.timestamp_ms <= r.playhead_ms + REPLAY_FADE_WINDOW_MS {
        let dt = (ts.timestamp_ms - r.playhead_ms) as f32 / REPLAY_FADE_WINDOW_MS as f32;
        (1.0 - dt * (1.0 - REPLAY_DIM_ALPHA)).clamp(REPLAY_DIM_ALPHA, 1.0)
    } else {
        REPLAY_DIM_ALPHA
    }
}
