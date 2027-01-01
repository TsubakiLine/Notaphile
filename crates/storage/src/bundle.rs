use core_model::{NoteDocument, NoteId};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"RNOTE01\0";
const HEADER_LEN: usize = 12; // 8-byte magic + 4-byte LE CRC32
pub const MAX_RNOTE_BYTES: usize = 256 * 1024 * 1024; // 256 MB

/// Encodes a `NoteDocument` into the `.rnote` binary envelope:
/// `[MAGIC: 8B][CRC32: u32 LE][MessagePack payload]`.
pub fn encode_rnote(doc: &NoteDocument) -> Result<Vec<u8>, String> {
    let payload = rmp_serde::to_vec_named(doc).map_err(|e| format!("msgpack encode failed: {e}"))?;
    let total_len = HEADER_LEN
        .checked_add(payload.len())
        .ok_or_else(|| "rnote file size overflow".to_string())?;
    if total_len > MAX_RNOTE_BYTES {
        return Err(format!(
            "rnote file exceeds maximum allowed size ({total_len} > {MAX_RNOTE_BYTES} bytes)"
        ));
    }
    let crc = crc32fast::hash(&payload);
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Decodes and checksum-verifies a `.rnote` byte buffer.
pub fn decode_rnote(bytes: &[u8]) -> Result<NoteDocument, String> {
    decode_rnote_with_limit(bytes, MAX_RNOTE_BYTES)
}

fn decode_rnote_with_limit(bytes: &[u8], max_bytes: usize) -> Result<NoteDocument, String> {
    if bytes.len() > max_bytes {
        return Err("rnote file exceeds maximum allowed size".to_string());
    }
    if bytes.len() < HEADER_LEN {
        return Err("rnote file too short".to_string());
    }
    if &bytes[..8] != MAGIC {
        return Err("invalid rnote magic header".to_string());
    }
    let expected_crc = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let payload = &bytes[HEADER_LEN..];
    let actual_crc = crc32fast::hash(payload);
    if expected_crc != actual_crc {
        return Err(format!(
            "rnote crc32 mismatch: expected {expected_crc:#x}, got {actual_crc:#x}"
        ));
    }
    rmp_serde::from_slice(payload).map_err(|e| format!("msgpack decode failed: {e}"))
}

pub fn note_paths(notes_dir: &Path, note_id: NoteId) -> (PathBuf, PathBuf, PathBuf) {
    let base = format!("note_{}", note_id.0);
    (
        notes_dir.join(format!("{base}.rnote")),
        notes_dir.join(format!("{base}.rnote.bak")),
        notes_dir.join(format!("{base}.rnote.tmp")),
    )
}

/// Atomically writes `<id>.rnote` using a `.tmp` staging file + `.bak` backup copy.
pub fn save_rnote_atomic(notes_dir: &Path, doc: &NoteDocument) -> Result<PathBuf, String> {
    fs::create_dir_all(notes_dir).map_err(|e| format!("create notes_dir failed: {e}"))?;
    let bytes = encode_rnote(doc)?;
    let (main_path, bak_path, tmp_path) = note_paths(notes_dir, doc.id);

    {
        let mut f =
            fs::File::create(&tmp_path).map_err(|e| format!("create tmp rnote failed: {e}"))?;
        f.write_all(&bytes)
            .map_err(|e| format!("write tmp rnote failed: {e}"))?;
        f.sync_all()
            .map_err(|e| format!("sync tmp rnote failed: {e}"))?;
    }

    if main_path.exists() {
        let _ = fs::copy(&main_path, &bak_path);
    }

    fs::rename(&tmp_path, &main_path).map_err(|e| format!("rename rnote failed: {e}"))?;
    Ok(main_path)
}

/// Loads a `.rnote` document, automatically falling back to `.rnote.bak` if primary is corrupt or missing.
pub fn load_rnote_with_recovery(notes_dir: &Path, note_id: NoteId) -> Result<NoteDocument, String> {
    let (main_path, bak_path, _) = note_paths(notes_dir, note_id);
    if let Ok(bytes) = fs::read(&main_path) {
        if let Ok(doc) = decode_rnote(&bytes) {
            return Ok(doc);
        }
    }
    if let Ok(bak_bytes) = fs::read(&bak_path) {
        return decode_rnote(&bak_bytes);
    }
    Err(format!(
        "failed to load or recover note {} from {:?}",
        note_id.0, main_path
    ))
}

pub fn delete_rnote_files(notes_dir: &Path, note_id: NoteId) {
    let (main_path, bak_path, tmp_path) = note_paths(notes_dir, note_id);
    let _ = fs::remove_file(main_path);
    let _ = fs::remove_file(bak_path);
    let _ = fs::remove_file(tmp_path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_rnote_enforces_header_crc_and_size_limit() {
        assert!(decode_rnote(b"short").is_err());

        let mut bad_magic = vec![0u8; HEADER_LEN];
        bad_magic[..8].copy_from_slice(b"BADMAGIC");
        assert!(decode_rnote(&bad_magic).is_err());

        let mut bad_crc = vec![0u8; HEADER_LEN + 1];
        bad_crc[..8].copy_from_slice(MAGIC);
        bad_crc[8..12].copy_from_slice(&0xDEADBEEFu32.to_le_bytes());
        assert!(decode_rnote(&bad_crc).is_err());

        let oversized = vec![0u8; 64];
        let err = decode_rnote_with_limit(&oversized, 32).unwrap_err();
        assert!(err.contains("exceeds maximum allowed size"));
    }
}
