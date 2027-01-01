use ink_engine::MotionSample;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

const MAX_QUEUED_SAMPLES: usize = 4096;
const MAX_PICKED_IMAGES: usize = 8;
const MAX_PICKED_PDFS: usize = 4;

/// Decoded RGBA8 image (or animated GIF) returned from Android SAF photo picker.
#[derive(Clone, Debug)]
pub struct PickedImage {
    pub width_px: u32,
    pub height_px: u32,
    pub rgba_pixels: Vec<u8>,
    pub first_frame_delay_ms: u32,
    pub anim_frames: Vec<(u32, Vec<u8>)>,
}

/// Raw PDF bytes + filename returned from Android SAF PDF picker.
#[derive(Clone, Debug)]
pub struct PickedPdf {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

/// Live speech-to-text event returned from Android `SpeechRecognizer`.
#[derive(Clone, Debug)]
pub struct TranscriptEvent {
    pub text: String,
    pub is_final: bool,
}

/// Thread-safe ring queue transferring packed motion batches and SAF media from the Android UI thread
/// to the native Rust `android_main` loop.
pub struct SharedInputQueue {
    queue: Mutex<VecDeque<MotionSample>>,
    picked_images: Mutex<VecDeque<PickedImage>>,
    picked_pdfs: Mutex<VecDeque<PickedPdf>>,
    transcript_events: Mutex<VecDeque<TranscriptEvent>>,
    density_bits: AtomicU32,
    refresh_rate_bits: AtomicU32,
}

impl Default for SharedInputQueue {
    fn default() -> Self {
        Self {
            queue: Mutex::new(VecDeque::with_capacity(512)),
            picked_images: Mutex::new(VecDeque::with_capacity(4)),
            picked_pdfs: Mutex::new(VecDeque::with_capacity(4)),
            transcript_events: Mutex::new(VecDeque::with_capacity(32)),
            density_bits: AtomicU32::new(2.0_f32.to_bits()),
            refresh_rate_bits: AtomicU32::new(120.0_f32.to_bits()),
        }
    }
}

impl SharedInputQueue {
    pub fn push_batch(&self, samples: Vec<MotionSample>) {
        if samples.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.queue.lock() {
            for sample in samples {
                if guard.len() >= MAX_QUEUED_SAMPLES {
                    guard.pop_front();
                }
                guard.push_back(sample);
            }
        }
    }

    pub fn drain_all(&self) -> Vec<MotionSample> {
        if let Ok(mut guard) = self.queue.lock() {
            guard.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    pub fn push_picked_image(&self, img: PickedImage) {
        if let Ok(mut guard) = self.picked_images.lock() {
            if guard.len() >= MAX_PICKED_IMAGES {
                guard.pop_front();
            }
            guard.push_back(img);
        }
    }

    pub fn drain_picked_images(&self) -> Vec<PickedImage> {
        if let Ok(mut guard) = self.picked_images.lock() {
            guard.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    pub fn push_picked_pdf(&self, pdf: PickedPdf) {
        if let Ok(mut guard) = self.picked_pdfs.lock() {
            if guard.len() >= MAX_PICKED_PDFS {
                guard.pop_front();
            }
            guard.push_back(pdf);
        }
    }

    pub fn drain_picked_pdfs(&self) -> Vec<PickedPdf> {
        if let Ok(mut guard) = self.picked_pdfs.lock() {
            guard.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    pub fn push_transcript_event(&self, event: TranscriptEvent) {
        if let Ok(mut guard) = self.transcript_events.lock() {
            if guard.len() >= 256 {
                guard.pop_front();
            }
            guard.push_back(event);
        }
    }

    pub fn drain_transcript_events(&self) -> Vec<TranscriptEvent> {
        if let Ok(mut guard) = self.transcript_events.lock() {
            guard.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    pub fn set_display_metrics(&self, density: f32, refresh_rate_hz: f32) {
        if density.is_finite() && density > 0.25 {
            self.density_bits.store(density.to_bits(), Ordering::Relaxed);
        }
        if refresh_rate_hz.is_finite() && refresh_rate_hz > 1.0 {
            self.refresh_rate_bits
                .store(refresh_rate_hz.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn density(&self) -> f32 {
        f32::from_bits(self.density_bits.load(Ordering::Relaxed))
    }

    pub fn refresh_rate_hz(&self) -> f32 {
        f32::from_bits(self.refresh_rate_bits.load(Ordering::Relaxed))
    }
}

static INPUT_QUEUE: OnceLock<SharedInputQueue> = OnceLock::new();

pub fn global() -> &'static SharedInputQueue {
    INPUT_QUEUE.get_or_init(SharedInputQueue::default)
}
