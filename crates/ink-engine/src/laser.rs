use core_model::{LaserColor, LaserMode};

pub const LASER_TRAIL_LIFETIME_US: u64 = 1_200_000;

/// A single fading laser trail sample in world coordinates.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LaserPoint {
    pub world_x: f32,
    pub world_y: f32,
    pub timestamp_us: u64,
}

/// Non-destructive presentation laser pointer state.
#[derive(Clone, Debug, Default)]
pub struct LaserState {
    pub mode: LaserMode,
    pub color: LaserColor,
    pub custom_rgb: Option<[f32; 3]>,
    pub active: bool,
    pub current_pos: Option<(f32, f32)>,
    pub trail: Vec<LaserPoint>,
    pub now_us: u64,
}

impl LaserState {
    pub fn on_down(&mut self, wx: f32, wy: f32, timestamp_us: u64) {
        self.active = true;
        self.current_pos = Some((wx, wy));
        self.now_us = timestamp_us;
        self.trail.clear();
        if self.mode == LaserMode::Trail {
            self.trail.push(LaserPoint {
                world_x: wx,
                world_y: wy,
                timestamp_us,
            });
        }
    }

    pub fn on_move(&mut self, wx: f32, wy: f32, timestamp_us: u64) {
        if !self.active {
            return;
        }
        self.current_pos = Some((wx, wy));
        self.now_us = timestamp_us;
        if self.mode == LaserMode::Trail {
            self.trail.push(LaserPoint {
                world_x: wx,
                world_y: wy,
                timestamp_us,
            });
        }
        self.decay(timestamp_us);
    }

    pub fn on_up(&mut self, timestamp_us: u64) {
        self.active = false;
        self.current_pos = None;
        self.decay(timestamp_us);
    }

    pub fn decay(&mut self, now_us: u64) {
        self.now_us = self.now_us.max(now_us);
        let cutoff = self.now_us.saturating_sub(LASER_TRAIL_LIFETIME_US);
        self.trail.retain(|p| p.timestamp_us >= cutoff);
    }

    pub fn point_alpha(&self, pt: &LaserPoint) -> f32 {
        let age = self.now_us.saturating_sub(pt.timestamp_us) as f32;
        (1.0 - age / LASER_TRAIL_LIFETIME_US as f32).clamp(0.0, 1.0)
    }

    pub fn rgb(&self) -> [f32; 3] {
        if let Some(rgb) = self.custom_rgb {
            return rgb;
        }
        match self.color {
            LaserColor::Red => [0.96, 0.16, 0.16],
            LaserColor::Blue => [0.16, 0.54, 1.0],
        }
    }
}
