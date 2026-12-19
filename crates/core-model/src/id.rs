use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

/// Unique identifier for a note document.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NoteId(pub u64);

/// Unique identifier for a page within a note.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PageId(pub u64);

/// Unique identifier for an ink stroke.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StrokeId(pub u64);

/// Unique identifier for an audio recording attached to a note.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RecordingId(pub u64);

/// Unique identifier for a typed rich-text box.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextBoxId(pub u64);

/// Unique identifier for an inserted image item.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ImageId(pub u64);

/// Unique identifier for a floating sticky note.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StickyNoteId(pub u64);

/// Unique identifier for a grouped selection of elements.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GroupId(pub u64);

/// Unique identifier for an Obsidian-like canvas node (card, note link, or group).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CanvasNodeId(pub u64);

/// Unique identifier for a connecting edge between two canvas nodes.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CanvasEdgeId(pub u64);

/// Thread-safe monotonic ID generator for all document entities.
#[derive(Debug)]
pub struct IdGenerator {
    next: AtomicU64,
}

impl Default for IdGenerator {
    fn default() -> Self {
        Self::new(1)
    }
}

impl IdGenerator {
    /// Creates a new generator starting from `initial` (clamped to at least 1).
    pub fn new(initial: u64) -> Self {
        Self {
            next: AtomicU64::new(initial.max(1)),
        }
    }

    pub fn next_raw(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    pub fn next_note_id(&self) -> NoteId {
        NoteId(self.next_raw())
    }

    pub fn next_page_id(&self) -> PageId {
        PageId(self.next_raw())
    }

    pub fn next_stroke_id(&self) -> StrokeId {
        StrokeId(self.next_raw())
    }

    pub fn next_recording_id(&self) -> RecordingId {
        RecordingId(self.next_raw())
    }

    pub fn next_text_box_id(&self) -> TextBoxId {
        TextBoxId(self.next_raw())
    }

    pub fn next_image_id(&self) -> ImageId {
        ImageId(self.next_raw())
    }

    pub fn next_sticky_id(&self) -> StickyNoteId {
        StickyNoteId(self.next_raw())
    }

    pub fn next_group_id(&self) -> GroupId {
        GroupId(self.next_raw())
    }

    pub fn next_canvas_node_id(&self) -> CanvasNodeId {
        CanvasNodeId(self.next_raw())
    }

    pub fn next_canvas_edge_id(&self) -> CanvasEdgeId {
        CanvasEdgeId(self.next_raw())
    }
}
