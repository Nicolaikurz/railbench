use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::geometry::{deg2rad, norm_angle_deg, rotate};
use crate::types::{Catalog, Layout, TrackPiece, Vec2};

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

/// Migrates legacy Tillig TT Modellgleis article numbers to official manufacturer IDs
/// using each piece's saved connector geometry so old `.railbench` layouts remain intact
/// and newly created layouts are left untouched (idempotent).
///
/// Returns the number of pieces whose `catalog_id` was migrated.
pub fn migrate_legacy_catalog_ids(layout: &mut Layout) -> usize {
    let mut migrated = 0usize;
    for piece in &mut layout.pieces {
        if let Some(new_id) = migrate_tillig_tt_piece_id(piece) {
            piece.catalog_id = new_id.to_string();
            migrated += 1;
        }
    }
    migrated
}

fn migrate_tillig_tt_piece_id(piece: &TrackPiece) -> Option<&'static str> {
    if piece.custom_length.is_some()
        || piece.custom_radius.is_some()
        || piece.custom_angle.is_some()
        || piece.custom_offsets.is_some()
    {
        return None;
    }

    let c = &piece.connectors;
    match piece.catalog_id.as_str() {
        // Removed entry (always legacy): R02 / 15° R=267
        "83108" => Some("83108-legacy"),

        // 2-connector straights & curves with swapped official Tillig IDs
        "83103" | "83104" | "83105" | "83106" | "83107" | "83110" | "83112" | "83113"
        | "83114" | "83140" | "83143" | "83158"
            if c.len() == 2 =>
        {
            let chord = (c[1].x - c[0].x).hypot(c[1].y - c[0].y);
            let mut turn = norm_angle_deg(c[1].angle - (c[0].angle + 180.0));
            if turn > 180.0 {
                turn -= 360.0;
            }
            let turn_abs = turn.abs();

            match piece.catalog_id.as_str() {
                // Old 83103 = G3 (43.0 mm); New 83103 = G4 (41.5 mm)
                "83103" if turn_abs < 1.5 && (chord - 43.0).abs() < 0.7 => Some("83105"),
                // Old 83104 = G4 (41.5 mm); New 83104 = G5 (36.5 mm)
                "83104" if turn_abs < 1.5 && (chord - 41.5).abs() < 1.5 => Some("83103"),
                // Old 83105 = G5 (36.5 mm); New 83105 = G3 (43.0 mm)
                "83105" if turn_abs < 1.5 && (chord - 36.5).abs() < 2.0 => Some("83104"),
                // Old 83106 = G6 straight (31.5 mm); New 83106 = R21 / 30° curve (chord ~182.7 mm)
                "83106" if turn_abs < 2.0 && (chord - 31.5).abs() < 3.0 => Some("83106-legacy"),
                // Old 83107 = R01 / 30° (R=267); New 83107 = R22 / 15° (R=353)
                "83107" if (turn_abs - 30.0).abs() < 3.0 => Some("83116"),
                // Old 83110 = R21 / 30° (R=353); New 83110 = R12 / 15° (R=310)
                "83110" if (turn_abs - 30.0).abs() < 3.0 => Some("83106"),
                // Old 83112 = R12 / 15° (R=310, chord ~80.93); New 83112 = R32 / 15° (R=396, chord ~103.38)
                "83112" if (turn_abs - 15.0).abs() < 2.5 && (chord - 80.93).abs() < 5.0 => {
                    Some("83110")
                }
                // Old 83113 = R22 / 15° (R=353); New 83113 = R14 / 7.5° (R=310)
                "83113" if (turn_abs - 15.0).abs() < 2.5 => Some("83107"),
                // Old 83114 = R32 / 15° (R=396); New 83114 = R24 / 7.5° (R=353)
                "83114" if (turn_abs - 15.0).abs() < 2.5 => Some("83112"),
                // Old 83140 = Schaltgleis (41.5 mm); New 83140 = Anschlussgleis (166 mm)
                "83140" if turn_abs < 2.0 && (chord - 41.5).abs() < 5.0 => Some("83158"),
                // Old 83143 = Entkupplungsgleis (41.5 mm); New 83143 = Anschlussgleis analog (166 mm)
                "83143" if turn_abs < 2.0 && (chord - 41.5).abs() < 5.0 => Some("83143-legacy"),
                // Old 83158 = Aufgleisgerät (166 mm); New 83158 = Schaltgleis (41.5 mm)
                "83158" if turn_abs < 2.0 && (chord - 166.0).abs() < 5.0 => Some("83158-legacy"),
                _ => None,
            }
        }

        // Crossings: Old 83160 = K2 (30°, 166 mm) / Old 83170 = K1 (15°, 166 mm)
        // Official: 83160 = K1 (15°, 166 mm) / 83170 = K2 (30°, 86 mm)
        "83160" | "83170" if c.len() == 4 => {
            let mut cross_deg = norm_angle_deg(c[3].angle - c[1].angle);
            if cross_deg > 180.0 {
                cross_deg -= 360.0;
            }
            let cross_abs = cross_deg.abs();
            match piece.catalog_id.as_str() {
                "83160" if (cross_abs - 30.0).abs() < 4.0 => Some("83170-legacy"),
                "83170" if (cross_abs - 15.0).abs() < 4.0 => Some("83160"),
                _ => None,
            }
        }

        // Curved turnouts IBW: Old 83361 = left, Old 83362 = right; Official: 83361 = right, 83362 = left
        "83361" | "83362" if c.len() == 3 => {
            let local_c1 = rotate(
                Vec2 {
                    x: c[1].x - piece.transform.x,
                    y: c[1].y - piece.transform.y,
                },
                -piece.transform.rotation,
            );
            match piece.catalog_id.as_str() {
                "83361" if local_c1.y < -1.0 => Some("83362"),
                "83362" if local_c1.y > 1.0 => Some("83361"),
                _ => None,
            }
        }

        // Old 83380 = Baeseler DKW (4 connectors); New 83380 = ABW 15° (3 connectors)
        "83380" if c.len() == 4 => Some("83391"),

        // Old 83391 = DWW three-way (all 3 exits opposite to c[0]); New 83391 = Baeseler DKW (2 opposite)
        "83391" if c.len() == 4 => {
            let a0 = deg2rad(c[0].angle);
            let (v0x, v0y) = (a0.cos(), a0.sin());
            let facing_opposite = c[1..4]
                .iter()
                .filter(|ci| {
                    let ai = deg2rad(ci.angle);
                    v0x * ai.cos() + v0y * ai.sin() < -0.15
                })
                .count();
            if facing_opposite == 3 {
                Some("83230")
            } else {
                None
            }
        }

        _ => None,
    }
}

/// Parses a RAILbench `.railbench` / `.gleisplan` JSON string into a `Layout`.
pub fn load_layout_json(json: &str) -> Result<Layout, serde_json::Error> {
    let mut layout: Layout = serde_json::from_str(json)?;
    migrate_legacy_catalog_ids(&mut layout);
    Ok(layout)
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

    fn mk_piece(id: &str, catalog_id: &str, rot: f64, conns: Vec<(f64, f64, f64)>) -> TrackPiece {
        use crate::types::{Connector, Transform};
        let connectors = conns
            .into_iter()
            .map(|(lx, ly, la)| {
                let rp = rotate(Vec2 { x: lx, y: ly }, rot);
                Connector {
                    x: rp.x,
                    y: rp.y,
                    angle: norm_angle_deg(la + rot),
                    connected_to: None,
                }
            })
            .collect();
        TrackPiece {
            id: id.into(),
            catalog_id: catalog_id.into(),
            transform: Transform { x: 0.0, y: 0.0, rotation: rot },
            connectors,
            elevation: None,
            power_feed: None,
            is_isolator: None,
            isolated_connector_index: None,
            has_catenary: None,
            catenary_power_feed: None,
            catenary_isolator: None,
            catenary_isolated_connector_index: None,
            has_lantern: None,
            has_decoder: None,
            turnout_current_ma: None,
            has_signal: None,
            signal_side: None,
            signal_direction: None,
            has_bridge: None,
            has_tunnel: None,
            has_sidewalk: None,
            custom_name: None,
            custom_length: None,
            custom_radius: None,
            custom_angle: None,
            custom_offsets: None,
            custom_chord_dist: None,
            group_id: None,
            layer_id: None,
        }
    }

    fn mk_curve(id: &str, catalog_id: &str, r: f64, a: f64, rot: f64) -> TrackPiece {
        let rad = deg2rad(a);
        mk_piece(
            id,
            catalog_id,
            rot,
            vec![(0.0, 0.0, 180.0), (r * rad.sin(), r * (1.0 - rad.cos()), a)],
        )
    }

    fn mk_straight(id: &str, catalog_id: &str, len: f64, rot: f64) -> TrackPiece {
        mk_piece(id, catalog_id, rot, vec![(0.0, 0.0, 180.0), (len, 0.0, 0.0)])
    }

    fn mk_crossing(id: &str, catalog_id: &str, len: f64, a: f64) -> TrackPiece {
        let h = len * 0.5;
        let rad = deg2rad(a);
        mk_piece(
            id,
            catalog_id,
            0.0,
            vec![
                (-h, 0.0, 180.0),
                (h, 0.0, 0.0),
                (-h * rad.cos(), -h * rad.sin(), norm_angle_deg(180.0 + a)),
                (h * rad.cos(), h * rad.sin(), a),
            ],
        )
    }

    #[test]
    fn migrate_legacy_tillig_tt_layout_preserves_geometry_and_is_idempotent() {
        let old_pieces = vec![
            mk_straight("p0", "83103", 43.0, 15.0),
            mk_straight("p1", "83104", 41.5, 0.0),
            mk_straight("p2", "83105", 36.5, 45.0),
            mk_straight("p3", "83106", 31.5, 0.0),
            mk_curve("p4", "83107", 267.0, 30.0, 20.0),
            mk_curve("p5", "83108", 267.0, 15.0, 0.0),
            mk_curve("p6", "83110", 353.0, 30.0, 90.0),
            mk_curve("p7", "83112", 310.0, 15.0, 0.0),
            mk_curve("p8", "83113", 353.0, 15.0, 0.0),
            mk_curve("p9", "83114", 396.0, 15.0, 0.0),
            mk_straight("p10", "83140", 41.5, 0.0),
            mk_straight("p11", "83143", 41.5, 0.0),
            mk_straight("p12", "83158", 166.0, 0.0),
            mk_crossing("p13", "83160", 166.0, 30.0),
            mk_crossing("p14", "83170", 166.0, 15.0),
            // Old 83361 = left (y < 0), Old 83362 = right (y > 0)
            mk_piece("p15", "83361", 30.0, vec![(0.0, 0.0, 180.0), (155.0, -41.5, 330.0), (155.0, -41.5, 330.0)]),
            mk_piece("p16", "83362", 30.0, vec![(0.0, 0.0, 180.0), (155.0, 41.5, 30.0), (155.0, 41.5, 30.0)]),
            // Old 83380 = 4-connector Baeseler DKW
            mk_crossing("p17", "83380", 166.0, 15.0),
            // Old 83391 = 4-connector three-way DWW (3 exits facing right)
            mk_piece(
                "p18",
                "83391",
                0.0,
                vec![
                    (0.0, 0.0, 180.0),
                    (166.0, 0.0, 0.0),
                    (162.05, -30.97, 345.0),
                    (162.05, 30.97, 15.0),
                ],
            ),
        ];

        let mut layout = Layout {
            name: "Legacy Tillig TT".into(),
            scale: "TT".into(),
            pieces: old_pieces,
            models: None,
            feed_voltage: None,
            catenary_feed_voltage: None,
            catenary_circuit_mode: None,
            loco_current_ma: None,
            loco_count: None,
            train_current_amps: None,
            turnout_lantern_current_ma: None,
            turnout_decoder_current_ma: None,
            layers: None,
            active_layer_id: None,
            baseboard: None,
            baseboards: None,
            terrain_field: None,
            simulation: None,
            background_image: None,
        };

        let json = save_layout_json(&layout).expect("serialize legacy layout");
        let loaded = load_layout_json(&json).expect("load and migrate legacy layout");
        let expected = [
            "83105",
            "83103",
            "83104",
            "83106-legacy",
            "83116",
            "83108-legacy",
            "83106",
            "83110",
            "83107",
            "83112",
            "83158",
            "83143-legacy",
            "83158-legacy",
            "83170-legacy",
            "83160",
            "83362",
            "83361",
            "83391",
            "83230",
        ];
        for (idx, exp) in expected.iter().enumerate() {
            assert_eq!(
                loaded.pieces[idx].catalog_id, *exp,
                "piece p{idx} migrated to unexpected id"
            );
        }

        // Second pass must be a no-op (idempotent)
        layout = loaded;
        assert_eq!(migrate_legacy_catalog_ids(&mut layout), 0);
    }

    #[test]
    fn new_tillig_tt_layout_is_untouched_by_migration() {
        let new_pieces = vec![
            mk_straight("n0", "83103", 41.5, 0.0),
            mk_straight("n1", "83104", 36.5, 0.0),
            mk_straight("n2", "83105", 43.0, 0.0),
            mk_curve("n3", "83106", 353.0, 30.0, 0.0),
            mk_curve("n4", "83107", 353.0, 15.0, 0.0),
            mk_curve("n5", "83110", 310.0, 15.0, 0.0),
            mk_curve("n6", "83112", 396.0, 15.0, 0.0),
            mk_curve("n7", "83113", 310.0, 7.5, 0.0),
            mk_curve("n8", "83114", 353.0, 7.5, 0.0),
            mk_curve("n9", "83116", 267.0, 30.0, 0.0),
            mk_straight("n10", "83140", 166.0, 0.0),
            mk_straight("n11", "83143", 166.0, 0.0),
            mk_straight("n12", "83158", 41.5, 0.0),
            mk_crossing("n13", "83160", 166.0, 15.0),
            mk_crossing("n14", "83170", 86.0, 30.0),
            mk_piece("n15", "83361", 0.0, vec![(0.0, 0.0, 180.0), (155.0, 41.5, 30.0), (155.0, 41.5, 30.0)]),
            mk_piece("n16", "83362", 0.0, vec![(0.0, 0.0, 180.0), (155.0, -41.5, 330.0), (155.0, -41.5, 330.0)]),
            mk_piece("n17", "83380", 0.0, vec![(0.0, 0.0, 180.0), (166.16, -10.89, 352.5), (166.16, 10.89, 7.5)]),
            mk_crossing("n18", "83391", 208.6, 15.0),
        ];
        let mut layout = Layout {
            name: "New Tillig TT".into(),
            scale: "TT".into(),
            pieces: new_pieces,
            models: None,
            feed_voltage: None,
            catenary_feed_voltage: None,
            catenary_circuit_mode: None,
            loco_current_ma: None,
            loco_count: None,
            train_current_amps: None,
            turnout_lantern_current_ma: None,
            turnout_decoder_current_ma: None,
            layers: None,
            active_layer_id: None,
            baseboard: None,
            baseboards: None,
            terrain_field: None,
            simulation: None,
            background_image: None,
        };
        assert_eq!(migrate_legacy_catalog_ids(&mut layout), 0);
    }
}
