use crate::canvas::CanvasBoard;
use crate::color::ColorRgba;
use crate::document::{NoteDocument, Page};
use crate::id::StrokeId;
use crate::media::{ImageItem, StickyNoteItem, TextBoxItem};
use crate::paper::PaperTemplate;
use crate::stroke::Stroke;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Minimum 100-step undo history required; default cap is 128 steps.
pub const MAX_UNDO_STEPS: usize = 128;

/// Reversible document mutation command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EditCommand {
    AddStroke {
        page_idx: usize,
        stroke: Stroke,
    },
    DeleteStrokes {
        page_idx: usize,
        removed: Vec<(usize, Stroke)>,
    },
    ReplaceStrokes {
        page_idx: usize,
        removed: Vec<(usize, Stroke)>,
        added: Vec<Stroke>,
    },
    SetShapeFill {
        page_idx: usize,
        stroke_id: StrokeId,
        before: Option<ColorRgba>,
        after: Option<ColorRgba>,
    },
    AddElements {
        page_idx: usize,
        strokes: Vec<Stroke>,
        text_boxes: Vec<TextBoxItem>,
        images: Vec<ImageItem>,
        sticky_notes: Vec<StickyNoteItem>,
    },
    DeleteElements {
        page_idx: usize,
        strokes: Vec<(usize, Stroke)>,
        text_boxes: Vec<(usize, TextBoxItem)>,
        images: Vec<(usize, ImageItem)>,
        sticky_notes: Vec<(usize, StickyNoteItem)>,
    },
    TransformSelection {
        page_idx: usize,
        before_strokes: Vec<Stroke>,
        after_strokes: Vec<Stroke>,
        before_texts: Vec<TextBoxItem>,
        after_texts: Vec<TextBoxItem>,
        before_images: Vec<ImageItem>,
        after_images: Vec<ImageItem>,
        before_stickies: Vec<StickyNoteItem>,
        after_stickies: Vec<StickyNoteItem>,
    },
    UpdateTextBox {
        page_idx: usize,
        before: TextBoxItem,
        after: TextBoxItem,
    },
    UpdateImage {
        page_idx: usize,
        before: ImageItem,
        after: ImageItem,
    },
    UpdateStickyNote {
        page_idx: usize,
        before: StickyNoteItem,
        after: StickyNoteItem,
    },
    AddPage {
        page_idx: usize,
        page: Page,
    },
    DeletePage {
        page_idx: usize,
        page: Page,
    },
    ReorderPage {
        from_idx: usize,
        to_idx: usize,
    },
    ClearPage {
        page_idx: usize,
        prev_strokes: Vec<Stroke>,
        prev_texts: Vec<TextBoxItem>,
        prev_images: Vec<ImageItem>,
        prev_stickies: Vec<StickyNoteItem>,
    },
    SetPageBookmark {
        page_idx: usize,
        before: bool,
        after: bool,
    },
    SetPageTemplateOverride {
        page_idx: usize,
        before: Option<PaperTemplate>,
        after: Option<PaperTemplate>,
    },
    UpdateCanvas {
        before: CanvasBoard,
        after: CanvasBoard,
    },
}

fn replace_vec_items<T: Clone>(
    vec: &mut [T],
    items: &[T],
    id_of: impl Fn(&T) -> u64,
) {
    for item in items {
        let target_id = id_of(item);
        if let Some(slot) = vec.iter_mut().find(|v| id_of(v) == target_id) {
            *slot = item.clone();
        }
    }
}

fn remove_by_ids<T>(
    vec: &mut Vec<T>,
    removed: &[(usize, T)],
    id_of: impl Fn(&T) -> u64,
) {
    for (_, item) in removed.iter().rev() {
        let id = id_of(item);
        if let Some(pos) = vec.iter().position(|v| id_of(v) == id) {
            vec.remove(pos);
        }
    }
}

fn restore_by_indices<T: Clone>(vec: &mut Vec<T>, removed: &[(usize, T)]) {
    for (orig_idx, item) in removed {
        let idx = (*orig_idx).min(vec.len());
        vec.insert(idx, item.clone());
    }
}

impl EditCommand {
    pub fn apply(&self, doc: &mut NoteDocument) {
        match self {
            Self::AddStroke { page_idx, stroke } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    page.strokes.push(stroke.clone());
                }
            }
            Self::DeleteStrokes { page_idx, removed } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    remove_by_ids(&mut page.strokes, removed, |s| s.id.0);
                }
            }
            Self::ReplaceStrokes {
                page_idx,
                removed,
                added,
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    remove_by_ids(&mut page.strokes, removed, |s| s.id.0);
                    page.strokes.extend(added.iter().cloned());
                }
            }
            Self::SetShapeFill {
                page_idx,
                stroke_id,
                after,
                ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(stroke) = page.strokes.iter_mut().find(|s| s.id == *stroke_id) {
                        if let Some(shape) = &mut stroke.shape {
                            shape.fill_color = *after;
                        }
                    }
                }
            }
            Self::AddElements {
                page_idx,
                strokes,
                text_boxes,
                images,
                sticky_notes,
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    page.strokes.extend(strokes.iter().cloned());
                    page.text_boxes.extend(text_boxes.iter().cloned());
                    page.images.extend(images.iter().cloned());
                    page.sticky_notes.extend(sticky_notes.iter().cloned());
                }
            }
            Self::DeleteElements {
                page_idx,
                strokes,
                text_boxes,
                images,
                sticky_notes,
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    remove_by_ids(&mut page.strokes, strokes, |s| s.id.0);
                    remove_by_ids(&mut page.text_boxes, text_boxes, |t| t.id.0);
                    remove_by_ids(&mut page.images, images, |i| i.id.0);
                    remove_by_ids(&mut page.sticky_notes, sticky_notes, |n| n.id.0);
                }
            }
            Self::TransformSelection {
                page_idx,
                after_strokes,
                after_texts,
                after_images,
                after_stickies,
                ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    replace_vec_items(&mut page.strokes, after_strokes, |s| s.id.0);
                    replace_vec_items(&mut page.text_boxes, after_texts, |t| t.id.0);
                    replace_vec_items(&mut page.images, after_images, |i| i.id.0);
                    replace_vec_items(&mut page.sticky_notes, after_stickies, |n| n.id.0);
                }
            }
            Self::UpdateTextBox { page_idx, after, .. } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(slot) = page.text_boxes.iter_mut().find(|t| t.id == after.id) {
                        *slot = after.clone();
                    }
                }
            }
            Self::UpdateImage { page_idx, after, .. } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(slot) = page.images.iter_mut().find(|i| i.id == after.id) {
                        *slot = after.clone();
                    }
                }
            }
            Self::UpdateStickyNote { page_idx, after, .. } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(slot) = page.sticky_notes.iter_mut().find(|n| n.id == after.id) {
                        *slot = after.clone();
                    }
                }
            }
            Self::AddPage { page_idx, page } => {
                let idx = (*page_idx).min(doc.pages.len());
                doc.pages.insert(idx, page.clone());
            }
            Self::DeletePage { page_idx, page } => {
                if *page_idx < doc.pages.len() && doc.pages[*page_idx].id == page.id {
                    doc.pages.remove(*page_idx);
                } else if let Some(pos) = doc.pages.iter().position(|p| p.id == page.id) {
                    doc.pages.remove(pos);
                }
            }
            Self::ReorderPage { from_idx, to_idx } => {
                if *from_idx < doc.pages.len() && *to_idx < doc.pages.len() && from_idx != to_idx {
                    let page = doc.pages.remove(*from_idx);
                    doc.pages.insert(*to_idx, page);
                }
            }
            Self::ClearPage { page_idx, .. } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    page.strokes.clear();
                    page.text_boxes.clear();
                    page.images.clear();
                    page.sticky_notes.clear();
                }
            }
            Self::SetPageBookmark {
                page_idx, after, ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    page.bookmarked = *after;
                }
            }
            Self::SetPageTemplateOverride {
                page_idx, after, ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    page.template_override = *after;
                }
            }
            Self::UpdateCanvas { after, .. } => {
                doc.canvas_board = after.clone();
            }
        }
    }

    pub fn revert(&self, doc: &mut NoteDocument) {
        match self {
            Self::AddStroke { page_idx, stroke } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(pos) = page.strokes.iter().rposition(|s| s.id == stroke.id) {
                        page.strokes.remove(pos);
                    }
                }
            }
            Self::DeleteStrokes { page_idx, removed } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    restore_by_indices(&mut page.strokes, removed);
                }
            }
            Self::ReplaceStrokes {
                page_idx,
                removed,
                added,
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    for added_stroke in added {
                        if let Some(pos) = page.strokes.iter().rposition(|s| s.id == added_stroke.id)
                        {
                            page.strokes.remove(pos);
                        }
                    }
                    restore_by_indices(&mut page.strokes, removed);
                }
            }
            Self::SetShapeFill {
                page_idx,
                stroke_id,
                before,
                ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(stroke) = page.strokes.iter_mut().find(|s| s.id == *stroke_id) {
                        if let Some(shape) = &mut stroke.shape {
                            shape.fill_color = *before;
                        }
                    }
                }
            }
            Self::AddElements {
                page_idx,
                strokes,
                text_boxes,
                images,
                sticky_notes,
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    for s in strokes {
                        page.strokes.retain(|x| x.id != s.id);
                    }
                    for t in text_boxes {
                        page.text_boxes.retain(|x| x.id != t.id);
                    }
                    for i in images {
                        page.images.retain(|x| x.id != i.id);
                    }
                    for n in sticky_notes {
                        page.sticky_notes.retain(|x| x.id != n.id);
                    }
                }
            }
            Self::DeleteElements {
                page_idx,
                strokes,
                text_boxes,
                images,
                sticky_notes,
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    restore_by_indices(&mut page.strokes, strokes);
                    restore_by_indices(&mut page.text_boxes, text_boxes);
                    restore_by_indices(&mut page.images, images);
                    restore_by_indices(&mut page.sticky_notes, sticky_notes);
                }
            }
            Self::TransformSelection {
                page_idx,
                before_strokes,
                before_texts,
                before_images,
                before_stickies,
                ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    replace_vec_items(&mut page.strokes, before_strokes, |s| s.id.0);
                    replace_vec_items(&mut page.text_boxes, before_texts, |t| t.id.0);
                    replace_vec_items(&mut page.images, before_images, |i| i.id.0);
                    replace_vec_items(&mut page.sticky_notes, before_stickies, |n| n.id.0);
                }
            }
            Self::UpdateTextBox {
                page_idx, before, ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(slot) = page.text_boxes.iter_mut().find(|t| t.id == before.id) {
                        *slot = before.clone();
                    }
                }
            }
            Self::UpdateImage {
                page_idx, before, ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(slot) = page.images.iter_mut().find(|i| i.id == before.id) {
                        *slot = before.clone();
                    }
                }
            }
            Self::UpdateStickyNote {
                page_idx, before, ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    if let Some(slot) = page.sticky_notes.iter_mut().find(|n| n.id == before.id) {
                        *slot = before.clone();
                    }
                }
            }
            Self::AddPage { page_idx, page } => {
                if *page_idx < doc.pages.len() && doc.pages[*page_idx].id == page.id {
                    doc.pages.remove(*page_idx);
                } else if let Some(pos) = doc.pages.iter().rposition(|p| p.id == page.id) {
                    doc.pages.remove(pos);
                }
            }
            Self::DeletePage { page_idx, page } => {
                let idx = (*page_idx).min(doc.pages.len());
                doc.pages.insert(idx, page.clone());
            }
            Self::ReorderPage { from_idx, to_idx } => {
                if *to_idx < doc.pages.len() && *from_idx < doc.pages.len() && from_idx != to_idx {
                    let page = doc.pages.remove(*to_idx);
                    doc.pages.insert(*from_idx, page);
                }
            }
            Self::ClearPage {
                page_idx,
                prev_strokes,
                prev_texts,
                prev_images,
                prev_stickies,
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    page.strokes = prev_strokes.clone();
                    page.text_boxes = prev_texts.clone();
                    page.images = prev_images.clone();
                    page.sticky_notes = prev_stickies.clone();
                }
            }
            Self::SetPageBookmark {
                page_idx, before, ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    page.bookmarked = *before;
                }
            }
            Self::SetPageTemplateOverride {
                page_idx, before, ..
            } => {
                if let Some(page) = doc.pages.get_mut(*page_idx) {
                    page.template_override = *before;
                }
            }
            Self::UpdateCanvas { before, .. } => {
                doc.canvas_board = before.clone();
            }
        }
    }
}

/// Per-note bounded undo/redo stack (retains up to `MAX_UNDO_STEPS` commands).
#[derive(Clone, Debug)]
pub struct UndoStack {
    undo_stack: VecDeque<EditCommand>,
    redo_stack: VecDeque<EditCommand>,
    max_steps: usize,
    revision: u64,
}

impl Default for UndoStack {
    fn default() -> Self {
        Self::new(MAX_UNDO_STEPS)
    }
}

impl UndoStack {
    pub fn new(max_steps: usize) -> Self {
        Self {
            undo_stack: VecDeque::with_capacity(max_steps),
            redo_stack: VecDeque::with_capacity(max_steps),
            max_steps: max_steps.max(100),
            revision: 0,
        }
    }

    pub fn execute(&mut self, cmd: EditCommand, doc: &mut NoteDocument) {
        cmd.apply(doc);
        self.push_applied(cmd);
    }

    pub fn push_applied(&mut self, cmd: EditCommand) {
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_steps {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(cmd);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn undo(&mut self, doc: &mut NoteDocument) -> bool {
        let Some(cmd) = self.undo_stack.pop_back() else {
            return false;
        };
        cmd.revert(doc);
        if self.redo_stack.len() >= self.max_steps {
            self.redo_stack.pop_front();
        }
        self.redo_stack.push_back(cmd);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub fn redo(&mut self, doc: &mut NoteDocument) -> bool {
        let Some(cmd) = self.redo_stack.pop_back() else {
            return false;
        };
        cmd.apply(doc);
        if self.undo_stack.len() >= self.max_steps {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(cmd);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.revision = 0;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}
