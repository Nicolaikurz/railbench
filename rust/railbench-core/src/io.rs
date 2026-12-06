use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::types::{Catalog, Layout};

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Atomically writes `data` to `path` via a sibling temporary file and rename,
/// preventing half-written files on crash or disk-full errors.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    write_atomic_inner(path, data, false)
}

/// Atomically writes `data` to `path` using a strictly exclusive (`create_new`) temp file
/// created with owner-only (`0600` on Unix) permissions so sensitive data is never readable
/// by other local users.
pub fn write_atomic_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    write_atomic_inner(path, data, true)
}

fn write_atomic_inner(path: &Path, data: &[u8], private: bool) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let pid = std::process::id();
    let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let base = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("railbench");
    let tmp_path = path.with_file_name(format!(".{base}.tmp.{pid}.{seq}"));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = if private {
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            opts.open(&tmp_path)?
        } else {
            std::fs::File::create(&tmp_path)?
        };
        f.write_all(data)?;
        f.flush()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

/// Parses a RAILbench `.railbench` / `.gleisplan` JSON string into a `Layout`.
pub fn load_layout_json(json: &str) -> Result<Layout, serde_json::Error> {
    serde_json::from_str(json)
}

/// Serializes a `Layout` to `.railbench` JSON.
/// Uses pretty-printed JSON for small/medium layouts (<= 250 pieces) and compact JSON
/// for larger layouts to keep file sizes small and saves fast.
pub fn save_layout_json(layout: &Layout) -> Result<String, serde_json::Error> {
    if layout.pieces.len() <= 250 {
        serde_json::to_string_pretty(layout)
    } else {
        serde_json::to_string(layout)
    }
}

/// Serializes a `Layout` to compact (single-line) JSON for fast network sync and large files.
pub fn save_layout_json_compact(layout: &Layout) -> Result<String, serde_json::Error> {
    serde_json::to_string(layout)
}

/// Parses a track catalog JSON string into a `Catalog`.
pub fn load_catalog_json(json: &str) -> Result<Catalog, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_minimal_layout() {
        let json = r#"{
            "name": "Test Plan",
            "scale": "H0",
            "pieces": [
                {
                    "id": "p1",
                    "catalogId": "24188",
                    "transform": { "x": 100.0, "y": 50.0, "rotation": 0.0 },
                    "connectors": [
                        { "x": 100.0, "y": 50.0, "angle": 180.0 },
                        { "x": 288.3, "y": 50.0, "angle": 0.0 }
                    ],
                    "powerFeed": true
                }
            ]
        }"#;
        let layout = load_layout_json(json).expect("valid layout JSON");
        assert_eq!(layout.name, "Test Plan");
        assert_eq!(layout.pieces.len(), 1);
        assert_eq!(layout.pieces[0].catalog_id, "24188");
        assert_eq!(layout.pieces[0].power_feed, Some(true));

        let saved = save_layout_json(&layout).expect("serialize layout");
        let reparsed = load_layout_json(&saved).expect("reparse layout");
        assert_eq!(layout, reparsed);

        let compact = save_layout_json_compact(&layout).expect("serialize compact layout");
        assert!(!compact.contains('\n'));
        assert!(compact.len() < saved.len());
        let reparsed_compact = load_layout_json(&compact).expect("reparse compact layout");
        assert_eq!(layout, reparsed_compact);
    }

    #[test]
    fn write_atomic_creates_and_overwrites_without_leaving_temp_files() {
        let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "railbench-atomic-test-{}-{}",
            std::process::id(),
            seq
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let target = dir.join("nested").join("layout.railbench");

        write_atomic(&target, b"first-payload").expect("initial atomic write");
        assert_eq!(std::fs::read(&target).unwrap(), b"first-payload");

        write_atomic(&target, b"second-payload-longer").expect("overwrite atomic write");
        assert_eq!(std::fs::read(&target).unwrap(), b"second-payload-longer");

        let leftovers: Vec<_> = std::fs::read_dir(target.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(
            leftovers.is_empty(),
            "unexpected temp files left behind: {leftovers:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_atomic_private_writes_and_sets_owner_only_permissions() {
        let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "railbench-private-test-{}-{}",
            std::process::id(),
            seq
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let target = dir.join("settings.json");

        write_atomic_private(&target, b"secret-config").expect("private atomic write");
        assert_eq!(std::fs::read(&target).unwrap(), b"secret-config");

        write_atomic_private(&target, b"updated-config").expect("private atomic overwrite");
        assert_eq!(std::fs::read(&target).unwrap(), b"updated-config");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "expected 0600 permissions, got {:o}", mode);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
