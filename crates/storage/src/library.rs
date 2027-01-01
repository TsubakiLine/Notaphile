use crate::bundle::{delete_rnote_files, load_rnote_with_recovery, save_rnote_atomic};
use crate::models::{
    Divider, LibraryFilter, NoteRecord, SortOrder, Subject, ThumbnailSummary,
};
use core_model::{NoteDocument, NoteId};
use rusqlite::{params, Connection};
use std::fs;
use std::path::{Path, PathBuf};

/// 30-day soft-delete trash retention window in milliseconds.
pub const TRASH_RETENTION_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// Persistent SQLite library index + `.rnote` bundle, PDF attachment, & thumbnail store.
pub struct LibraryStore {
    conn: Connection,
    notes_dir: PathBuf,
    thumbs_dir: PathBuf,
    pdfs_dir: PathBuf,
}

impl LibraryStore {
    /// Opens (or initializes) a persistent `LibraryStore` rooted at `root_dir`.
    pub fn open(root_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(root_dir).map_err(|e| format!("create root_dir failed: {e}"))?;
        let db_path = root_dir.join("library.sqlite");
        let conn = Connection::open(&db_path).map_err(|e| format!("open sqlite failed: {e}"))?;
        Self::init_with_conn(conn, root_dir)
    }

    /// Opens an in-memory SQLite index paired with `root_dir` for disk bundles (ideal for tests).
    pub fn open_in_memory(root_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(root_dir).map_err(|e| format!("create root_dir failed: {e}"))?;
        let conn = Connection::open_in_memory().map_err(|e| format!("open sqlite failed: {e}"))?;
        Self::init_with_conn(conn, root_dir)
    }

    fn init_with_conn(conn: Connection, root_dir: &Path) -> Result<Self, String> {
        let notes_dir = root_dir.join("notes");
        let thumbs_dir = root_dir.join("thumbs");
        let pdfs_dir = root_dir.join("pdfs");
        fs::create_dir_all(&notes_dir).map_err(|e| format!("create notes_dir failed: {e}"))?;
        fs::create_dir_all(&thumbs_dir).map_err(|e| format!("create thumbs_dir failed: {e}"))?;
        fs::create_dir_all(&pdfs_dir).map_err(|e| format!("create pdfs_dir failed: {e}"))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA busy_timeout = 5000;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS dividers (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0,
                collapsed INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS subjects (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                divider_id INTEGER NULL REFERENCES dividers(id) ON DELETE SET NULL,
                name TEXT NOT NULL,
                color_hex TEXT NOT NULL DEFAULT '#3B82F6',
                sort_order INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS notes (
                note_id INTEGER PRIMARY KEY,
                subject_id INTEGER NULL REFERENCES subjects(id) ON DELETE SET NULL,
                title TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL,
                modified_at_ms INTEGER NOT NULL,
                favorite INTEGER NOT NULL DEFAULT 0,
                trashed_at_ms INTEGER NULL,
                page_count INTEGER NOT NULL DEFAULT 1,
                bookmarked_pages INTEGER NOT NULL DEFAULT 0,
                template_label TEXT NOT NULL DEFAULT 'Lined',
                paper_bg_label TEXT NOT NULL DEFAULT 'White',
                searchable_text TEXT NOT NULL DEFAULT ''
            );

            CREATE INDEX IF NOT EXISTS idx_notes_subject ON notes(subject_id);
            CREATE INDEX IF NOT EXISTS idx_notes_trashed ON notes(trashed_at_ms);
            CREATE INDEX IF NOT EXISTS idx_notes_modified ON notes(modified_at_ms DESC);

            CREATE TABLE IF NOT EXISTS app_prefs (
                key TEXT PRIMARY KEY,
                value BLOB NOT NULL
            );
            ",
        )
        .map_err(|e| format!("init sqlite schema failed: {e}"))?;

        Ok(Self {
            conn,
            notes_dir,
            thumbs_dir,
            pdfs_dir,
        })
    }

    pub fn notes_dir(&self) -> &Path {
        &self.notes_dir
    }

    pub fn pdfs_dir(&self) -> &Path {
        &self.pdfs_dir
    }

    pub fn pdf_blob_path(&self, pdf_id: &str) -> PathBuf {
        let safe: String = pdf_id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        self.pdfs_dir.join(format!("{safe}.pdf"))
    }

    pub fn save_pdf_blob(&self, pdf_id: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        fs::create_dir_all(&self.pdfs_dir).map_err(|e| format!("create pdfs_dir failed: {e}"))?;
        let path = self.pdf_blob_path(pdf_id);
        let tmp = path.with_extension("pdf.tmp");
        fs::write(&tmp, bytes).map_err(|e| format!("write pdf blob tmp failed: {e}"))?;
        fs::rename(&tmp, &path).map_err(|e| format!("rename pdf blob failed: {e}"))?;
        Ok(path)
    }

    pub fn load_pdf_blob(&self, pdf_id: &str) -> Result<Vec<u8>, String> {
        let path = self.pdf_blob_path(pdf_id);
        fs::read(&path).map_err(|e| format!("read pdf blob `{}` failed: {e}", path.display()))
    }

    pub fn create_divider(&self, name: &str) -> Result<i64, String> {
        let next_order: i32 = self
            .conn
            .query_row("SELECT COALESCE(MAX(sort_order) + 1, 0) FROM dividers", [], |r| r.get(0))
            .unwrap_or(0);
        self.conn
            .execute(
                "INSERT INTO dividers (name, sort_order, collapsed) VALUES (?1, ?2, 0)",
                params![name.trim(), next_order],
            )
            .map_err(|e| format!("insert divider failed: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn toggle_divider_collapsed(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE dividers SET collapsed = CASE WHEN collapsed = 0 THEN 1 ELSE 0 END WHERE id = ?1",
                params![id],
            )
            .map_err(|e| format!("toggle divider failed: {e}"))?;
        Ok(())
    }

    pub fn update_subject_color(&self, subject_id: i64, color_hex: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE subjects SET color_hex = ?1 WHERE id = ?2",
                params![color_hex, subject_id],
            )
            .map_err(|e| format!("update subject color failed: {e}"))?;
        Ok(())
    }

    pub fn rename_divider(&self, id: i64, name: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE dividers SET name = ?1 WHERE id = ?2",
                params![name.trim(), id],
            )
            .map_err(|e| format!("rename divider failed: {e}"))?;
        Ok(())
    }

    pub fn rename_subject(&self, id: i64, name: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE subjects SET name = ?1 WHERE id = ?2",
                params![name.trim(), id],
            )
            .map_err(|e| format!("rename subject failed: {e}"))?;
        Ok(())
    }

    pub fn list_dividers(&self) -> Result<Vec<Divider>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, sort_order, collapsed FROM dividers ORDER BY sort_order ASC, id ASC")
            .map_err(|e| format!("prepare list_dividers failed: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Divider {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    sort_order: row.get(2)?,
                    collapsed: row.get::<_, i64>(3)? != 0,
                })
            })
            .map_err(|e| format!("query list_dividers failed: {e}"))?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn create_subject(
        &self,
        divider_id: Option<i64>,
        name: &str,
        color_hex: &str,
    ) -> Result<i64, String> {
        let next_order: i32 = self
            .conn
            .query_row("SELECT COALESCE(MAX(sort_order) + 1, 0) FROM subjects", [], |r| r.get(0))
            .unwrap_or(0);
        self.conn
            .execute(
                "INSERT INTO subjects (divider_id, name, color_hex, sort_order) VALUES (?1, ?2, ?3, ?4)",
                params![divider_id, name.trim(), color_hex, next_order],
            )
            .map_err(|e| format!("insert subject failed: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_subjects(&self) -> Result<Vec<Subject>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, divider_id, name, color_hex, sort_order FROM subjects ORDER BY sort_order ASC, id ASC",
            )
            .map_err(|e| format!("prepare list_subjects failed: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Subject {
                    id: row.get(0)?,
                    divider_id: row.get(1)?,
                    name: row.get(2)?,
                    color_hex: row.get(3)?,
                    sort_order: row.get(4)?,
                })
            })
            .map_err(|e| format!("query list_subjects failed: {e}"))?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    /// Updates `sort_order` for library dividers/workspaces according to `ordered_ids`.
    pub fn reorder_dividers(&self, ordered_ids: &[i64]) -> Result<(), String> {
        for (idx, &id) in ordered_ids.iter().enumerate() {
            self.conn
                .execute(
                    "UPDATE dividers SET sort_order = ?1 WHERE id = ?2",
                    params![idx as i32, id],
                )
                .map_err(|e| format!("reorder_dividers failed: {e}"))?;
        }
        Ok(())
    }

    /// Updates `sort_order` (and optionally `divider_id`) for subjects according to `ordered_ids`.
    pub fn reorder_subjects(
        &self,
        divider_id: Option<i64>,
        ordered_ids: &[i64],
    ) -> Result<(), String> {
        for (idx, &id) in ordered_ids.iter().enumerate() {
            self.conn
                .execute(
                    "UPDATE subjects SET divider_id = ?1, sort_order = ?2 WHERE id = ?3",
                    params![divider_id, idx as i32, id],
                )
                .map_err(|e| format!("reorder_subjects failed: {e}"))?;
        }
        Ok(())
    }

    /// Saves a `NoteDocument` atomically as `.rnote`, writes its cached thumbnail, and updates SQLite.
    pub fn save_note(
        &self,
        doc: &NoteDocument,
        subject_id: Option<i64>,
        now_ms: i64,
    ) -> Result<(), String> {
        save_rnote_atomic(&self.notes_dir, doc)?;
        self.save_thumbnail(doc);

        let searchable_text = collect_searchable_text(doc);
        let bookmarked_pages = doc.pages.iter().filter(|p| p.bookmarked).count() as i64;
        let page_count = doc.pages.len() as i64;
        let tpl = if doc.obsidian_canvas {
            "Canvas".to_string()
        } else {
            doc.default_template.short_label().to_string()
        };
        let bg = doc.default_background.label().to_string();

        self.conn
            .execute(
                "
                INSERT INTO notes (
                    note_id, subject_id, title, created_at_ms, modified_at_ms,
                    favorite, trashed_at_ms, page_count, bookmarked_pages,
                    template_label, paper_bg_label, searchable_text
                )
                VALUES (?1, ?2, ?3, ?4, ?4, 0, NULL, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT(note_id) DO UPDATE SET
                    subject_id = COALESCE(?2, notes.subject_id),
                    title = excluded.title,
                    modified_at_ms = excluded.modified_at_ms,
                    page_count = excluded.page_count,
                    bookmarked_pages = excluded.bookmarked_pages,
                    template_label = excluded.template_label,
                    paper_bg_label = excluded.paper_bg_label,
                    searchable_text = excluded.searchable_text
                ",
                params![
                    doc.id.0 as i64,
                    subject_id,
                    doc.title,
                    now_ms,
                    page_count,
                    bookmarked_pages,
                    tpl,
                    bg,
                    searchable_text
                ],
            )
            .map_err(|e| format!("upsert note index failed: {e}"))?;

        Ok(())
    }

    pub fn load_note(&self, note_id: NoteId) -> Result<NoteDocument, String> {
        load_rnote_with_recovery(&self.notes_dir, note_id)
    }

    fn thumb_path(&self, note_id: NoteId) -> PathBuf {
        self.thumbs_dir.join(format!("note_{}.thumb", note_id.0))
    }

    fn save_thumbnail(&self, doc: &NoteDocument) {
        let thumb = ThumbnailSummary::from_document(doc);
        if let Ok(bytes) = rmp_serde::to_vec(&thumb) {
            let _ = fs::write(self.thumb_path(doc.id), bytes);
        }
    }

    pub fn load_thumbnail(&self, note_id: NoteId) -> Option<ThumbnailSummary> {
        let bytes = fs::read(self.thumb_path(note_id)).ok()?;
        rmp_serde::from_slice(&bytes).ok()
    }

    pub fn set_favorite(&self, note_id: NoteId, favorite: bool) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE notes SET favorite = ?1 WHERE note_id = ?2",
                params![if favorite { 1 } else { 0 }, note_id.0 as i64],
            )
            .map_err(|e| format!("set_favorite failed: {e}"))?;
        Ok(())
    }

    pub fn rename_note(&self, note_id: NoteId, title: &str, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE notes SET title = ?1, modified_at_ms = ?2 WHERE note_id = ?3",
                params![title.trim(), now_ms, note_id.0 as i64],
            )
            .map_err(|e| format!("rename_note failed: {e}"))?;
        if let Ok(mut doc) = self.load_note(note_id) {
            doc.title = title.trim().to_string();
            let _ = save_rnote_atomic(&self.notes_dir, &doc);
        }
        Ok(())
    }

    pub fn move_note_to_subject(
        &self,
        note_id: NoteId,
        subject_id: Option<i64>,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE notes SET subject_id = ?1 WHERE note_id = ?2",
                params![subject_id, note_id.0 as i64],
            )
            .map_err(|e| format!("move_note_to_subject failed: {e}"))?;
        Ok(())
    }

    pub fn trash_note(&self, note_id: NoteId, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE notes SET trashed_at_ms = ?1 WHERE note_id = ?2",
                params![now_ms, note_id.0 as i64],
            )
            .map_err(|e| format!("trash_note failed: {e}"))?;
        Ok(())
    }

    pub fn restore_note(&self, note_id: NoteId) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE notes SET trashed_at_ms = NULL WHERE note_id = ?1",
                params![note_id.0 as i64],
            )
            .map_err(|e| format!("restore_note failed: {e}"))?;
        Ok(())
    }

    pub fn purge_note(&self, note_id: NoteId) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM notes WHERE note_id = ?1", params![note_id.0 as i64])
            .map_err(|e| format!("purge_note failed: {e}"))?;
        delete_rnote_files(&self.notes_dir, note_id);
        let _ = fs::remove_file(self.thumb_path(note_id));
        Ok(())
    }

    /// Permanently purges notes trashed longer than `TRASH_RETENTION_MS` (30 days).
    pub fn purge_expired_trash(&self, now_ms: i64) -> Result<usize, String> {
        self.purge_expired_trash_returning_ids(now_ms)
            .map(|ids| ids.len())
    }

    /// Permanently purges notes trashed longer than `TRASH_RETENTION_MS` (30 days)
    /// and returns the purged `NoteId`s so callers can clean up associated WAV/PDF files.
    pub fn purge_expired_trash_returning_ids(&self, now_ms: i64) -> Result<Vec<NoteId>, String> {
        let cutoff = now_ms - TRASH_RETENTION_MS;
        let mut stmt = self
            .conn
            .prepare("SELECT note_id FROM notes WHERE trashed_at_ms IS NOT NULL AND trashed_at_ms <= ?1")
            .map_err(|e| format!("prepare purge_expired_trash failed: {e}"))?;
        let ids: Vec<NoteId> = stmt
            .query_map(params![cutoff], |row| Ok(NoteId(row.get::<_, i64>(0)? as u64)))
            .map_err(|e| format!("query purge_expired_trash failed: {e}"))?
            .filter_map(Result::ok)
            .collect();
        drop(stmt);

        for id in &ids {
            self.purge_note(*id)?;
        }
        Ok(ids)
    }

    /// Queries notes with folder filter, sort order, and instant substring search across
    /// note titles, subject names, typed text/sticky notes, and bookmarked pages.
    pub fn query_notes(
        &self,
        filter: LibraryFilter,
        sort: SortOrder,
        search_query: &str,
    ) -> Result<Vec<NoteRecord>, String> {
        let where_clause = match filter {
            LibraryFilter::AllNotes | LibraryFilter::Recent => "n.trashed_at_ms IS NULL",
            LibraryFilter::Favorites => "n.trashed_at_ms IS NULL AND n.favorite = 1",
            LibraryFilter::Trash => "n.trashed_at_ms IS NOT NULL",
            LibraryFilter::Subject(_) => "n.trashed_at_ms IS NULL AND n.subject_id = ?1",
        };
        let order_clause = match (filter, sort) {
            (LibraryFilter::Recent, _) => "n.modified_at_ms DESC",
            (_, SortOrder::ModifiedDesc) => "n.modified_at_ms DESC",
            (_, SortOrder::CreatedDesc) => "n.created_at_ms DESC",
            (_, SortOrder::NameAsc) => "LOWER(n.title) ASC, n.modified_at_ms DESC",
        };
        let q_lower = search_query.trim().to_lowercase();
        let limit_clause = if filter == LibraryFilter::Recent && q_lower.is_empty() {
            "LIMIT 20"
        } else {
            ""
        };

        let sql = format!(
            "
            SELECT
                n.note_id, n.subject_id, n.title, n.created_at_ms, n.modified_at_ms,
                n.favorite, n.trashed_at_ms, n.page_count, n.bookmarked_pages,
                n.template_label, n.paper_bg_label, n.searchable_text,
                COALESCE(s.name, '') AS subject_name
            FROM notes n
            LEFT JOIN subjects s ON s.id = n.subject_id
            WHERE {where_clause}
            ORDER BY {order_clause}
            {limit_clause}
            "
        );

        let mut stmt = self
            .conn
            .prepare(&sql)
            .map_err(|e| format!("prepare query_notes failed: {e}"))?;

        let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<(NoteRecord, String)> {
            let rec = NoteRecord {
                note_id: NoteId(row.get::<_, i64>(0)? as u64),
                subject_id: row.get(1)?,
                title: row.get(2)?,
                created_at_ms: row.get(3)?,
                modified_at_ms: row.get(4)?,
                favorite: row.get::<_, i64>(5)? != 0,
                trashed_at_ms: row.get(6)?,
                page_count: row.get::<_, i64>(7)? as usize,
                bookmarked_pages: row.get::<_, i64>(8)? as usize,
                template_label: row.get(9)?,
                paper_bg_label: row.get(10)?,
                searchable_text: row.get(11)?,
            };
            let subj_name: String = row.get(12)?;
            Ok((rec, subj_name))
        };

        let mapped: Vec<(NoteRecord, String)> = match filter {
            LibraryFilter::Subject(sid) => stmt
                .query_map(params![sid], map_row)
                .map_err(|e| format!("query subject notes failed: {e}"))?
                .filter_map(Result::ok)
                .collect(),
            _ => stmt
                .query_map([], map_row)
                .map_err(|e| format!("query notes failed: {e}"))?
                .filter_map(Result::ok)
                .collect(),
        };

        let mut results: Vec<NoteRecord> = mapped
            .into_iter()
            .filter(|(rec, subj_name)| {
                if q_lower.is_empty() {
                    return true;
                }
                rec.title.to_lowercase().contains(&q_lower)
                    || subj_name.to_lowercase().contains(&q_lower)
                    || rec.searchable_text.to_lowercase().contains(&q_lower)
                    || (rec.bookmarked_pages > 0
                        && q_lower.len() >= 4
                        && "bookmark".starts_with(&q_lower))
            })
            .map(|(rec, _)| rec)
            .collect();
        if filter == LibraryFilter::Recent && !q_lower.is_empty() {
            results.truncate(20);
        }

        Ok(results)
    }

    /// Returns the highest numeric ID currently stored so `IdGenerator` never collides after restart.
    pub fn max_note_id(&self) -> u64 {
        self.conn
            .query_row("SELECT COALESCE(MAX(note_id), 0) FROM notes", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0)
            .max(0) as u64
    }

    pub fn delete_subject(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE notes SET subject_id = NULL WHERE subject_id = ?1",
                rusqlite::params![id],
            )
            .map_err(|e| format!("unassign notes from subject failed: {e}"))?;
        self.conn
            .execute("DELETE FROM subjects WHERE id = ?1", rusqlite::params![id])
            .map_err(|e| format!("delete_subject failed: {e}"))?;
        Ok(())
    }

    pub fn delete_divider(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE subjects SET divider_id = NULL WHERE divider_id = ?1",
                rusqlite::params![id],
            )
            .map_err(|e| format!("unassign subjects from divider failed: {e}"))?;
        self.conn
            .execute("DELETE FROM dividers WHERE id = ?1", rusqlite::params![id])
            .map_err(|e| format!("delete_divider failed: {e}"))?;
        Ok(())
    }

    pub fn save_preferences(&self, prefs: &crate::models::UserPreferences) -> Result<(), String> {
        let bytes = rmp_serde::to_vec_named(prefs)
            .map_err(|e| format!("encode preferences failed: {e}"))?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO app_prefs (key, value) VALUES ('user_prefs', ?1)",
                rusqlite::params![bytes],
            )
            .map_err(|e| format!("save preferences failed: {e}"))?;
        Ok(())
    }

    pub fn load_preferences(&self) -> Option<crate::models::UserPreferences> {
        let bytes: Vec<u8> = self
            .conn
            .query_row(
                "SELECT value FROM app_prefs WHERE key = 'user_prefs'",
                [],
                |row| row.get(0),
            )
            .ok()?;
        rmp_serde::from_slice(&bytes).ok()
    }
}

fn collect_searchable_text(doc: &NoteDocument) -> String {
    let mut parts = Vec::new();
    for (idx, page) in doc.pages.iter().enumerate() {
        if page.bookmarked {
            parts.push(format!("bookmark page {}", idx + 1));
        }
        for tb in &page.text_boxes {
            if !tb.text.trim().is_empty() {
                parts.push(tb.text.trim().to_string());
            }
        }
        for st in &page.sticky_notes {
            if !st.text.trim().is_empty() {
                parts.push(st.text.trim().to_string());
            }
        }
        for img in &page.images {
            if !img.caption.trim().is_empty() {
                parts.push(img.caption.trim().to_string());
            }
        }
    }
    for node in &doc.canvas_board.nodes {
        match &node.kind {
            core_model::CanvasNodeKind::Card { title, body, .. } => {
                if !title.trim().is_empty() {
                    parts.push(title.trim().to_string());
                }
                if !body.trim().is_empty() {
                    parts.push(body.trim().to_string());
                }
            }
            core_model::CanvasNodeKind::NoteLink { title_cache, .. } => {
                if !title_cache.trim().is_empty() {
                    parts.push(title_cache.trim().to_string());
                }
            }
            core_model::CanvasNodeKind::Group { label } => {
                if !label.trim().is_empty() {
                    parts.push(label.trim().to_string());
                }
            }
        }
    }
    for edge in &doc.canvas_board.edges {
        if !edge.label.trim().is_empty() {
            parts.push(edge.label.trim().to_string());
        }
    }
    parts.join(" | ")
}
