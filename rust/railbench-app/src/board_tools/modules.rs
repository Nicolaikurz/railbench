//! Modular railway planning: standard module presets (FREMO, Mini-Max, T-TRAK, N-TRAK, Custom),
//! end-profile world interface points, seam/joint validation, reusable `.railmodule.json`
//! export/import with edge-to-edge snapping, and per-module layout filtering for BOM/PDF export.

use std::collections::HashSet;
use std::path::Path;

use railbench_core::geometry::{norm_angle_deg, rotate};
use railbench_core::snapping::update_layout_connections;
use railbench_core::types::{
    BaseboardConfig, Catalog, Layout, Model3D, ModuleProfile, RailModuleFile, TrackPiece, Vec2,
};

use crate::catalog::find_entry;
use crate::export::sample_track_branches_world;

use super::{
    create_default_baseboard, ensure_baseboards, get_baseboard_bounds, get_baseboard_polygon,
    get_baseboards_slice, is_point_inside_baseboard, snap_baseboard,
};

/// Built-in standardized modular railway template.
#[derive(Debug, Clone, Copy)]
pub struct ModulePreset {
    pub id: &'static str,
    pub name_de: &'static str,
    pub name_en: &'static str,
    pub width_mm: f64,
    pub depth_mm: f64,
    pub track_offsets_mm: &'static [f64],
    pub active_edges: &'static [&'static str],
}

pub const MODULE_PRESETS: &[ModulePreset] = &[
    ModulePreset {
        id: "fremo-h0-1g",
        name_de: "FREMO H0 1-gleisig (1000×500)",
        name_en: "FREMO H0 Single-Track (1000×500)",
        width_mm: 1000.0,
        depth_mm: 500.0,
        track_offsets_mm: &[0.0],
        active_edges: &["left", "right"],
    },
    ModulePreset {
        id: "fremo-h0-2g",
        name_de: "FREMO H0 2-gleisig 2G (1000×500)",
        name_en: "FREMO H0 Double-Track 2G (1000×500)",
        width_mm: 1000.0,
        depth_mm: 500.0,
        track_offsets_mm: &[-23.0, 23.0],
        active_edges: &["left", "right"],
    },
    ModulePreset {
        id: "fremo-h0-corner90",
        name_de: "FREMO H0 Eckmodul 90° (700×700)",
        name_en: "FREMO H0 90° Corner (700×700)",
        width_mm: 700.0,
        depth_mm: 700.0,
        track_offsets_mm: &[0.0],
        active_edges: &["left", "bottom"],
    },
    ModulePreset {
        id: "minimax-h0",
        name_de: "Mini-Max H0 (1000×300)",
        name_en: "Mini-Max H0 (1000×300)",
        width_mm: 1000.0,
        depth_mm: 300.0,
        track_offsets_mm: &[0.0],
        active_edges: &["left", "right"],
    },
    ModulePreset {
        id: "t-trak-n",
        name_de: "T-TRAK Spur N (308×210)",
        name_en: "T-TRAK N-Scale (308×210)",
        width_mm: 308.0,
        depth_mm: 210.0,
        track_offsets_mm: &[-16.5, 16.5],
        active_edges: &["left", "right"],
    },
    ModulePreset {
        id: "n-trak",
        name_de: "N-TRAK 3-gleisig (1220×610)",
        name_en: "N-TRAK 3-Track (1220×610)",
        width_mm: 1220.0,
        depth_mm: 610.0,
        track_offsets_mm: &[-38.1, 0.0, 38.1],
        active_edges: &["left", "right"],
    },
];

/// Creates a new `BaseboardConfig` configured from a `ModulePreset`, positioned cleanly next
/// to existing boards if `place_next_to` is provided.
pub fn create_module_baseboard(
    id: String,
    name: String,
    preset: &ModulePreset,
    existing: &[BaseboardConfig],
) -> BaseboardConfig {
    let mut bb = create_default_baseboard(id, name);
    bb.width = preset.width_mm;
    bb.depth = preset.depth_mm;
    bb.shape = Some("rect".into());
    bb.corner_radius = Some(2.0);
    bb.position_mode = "custom".into();
    bb.module_profile = Some(ModuleProfile {
        standard: preset.id.to_string(),
        track_offsets_mm: preset.track_offsets_mm.to_vec(),
        active_edges: preset.active_edges.iter().map(|s| (*s).to_string()).collect(),
    });
    if let Some(last) = existing.last() {
        let lb = get_baseboard_bounds(last);
        bb.custom_x = Some(lb.x + lb.width);
        bb.custom_y = Some(lb.y);
    } else {
        bb.custom_x = Some(-preset.width_mm * 0.5);
        bb.custom_y = Some(-preset.depth_mm * 0.5);
    }
    bb
}

/// Applies a `ModulePreset` directly to an existing baseboard.
pub fn apply_module_preset(bb: &mut BaseboardConfig, preset: &ModulePreset) {
    bb.shape = Some("rect".into());
    bb.width = preset.width_mm;
    bb.depth = preset.depth_mm;
    bb.corner_radius = Some(2.0);
    bb.module_profile = Some(ModuleProfile {
        standard: preset.id.to_string(),
        track_offsets_mm: preset.track_offsets_mm.to_vec(),
        active_edges: preset.active_edges.iter().map(|s| (*s).to_string()).collect(),
    });
}

/// World-space standardized track interface point on a module's endplate.
#[derive(Debug, Clone)]
pub struct ModuleInterfacePoint {
    pub x: f64,
    pub y: f64,
    /// Outward normal angle of the module endplate in degrees.
    pub outward_deg: f64,
}

/// Computes all standardized world-space track interface points on a module's active endplates.
pub fn module_interface_points(bb: &BaseboardConfig) -> Vec<ModuleInterfacePoint> {
    let Some(ref prof) = bb.module_profile else {
        return Vec::new();
    };
    if !bb.enabled {
        return Vec::new();
    }
    let bounds = get_baseboard_bounds(bb);
    let cx = bounds.x + bounds.width * 0.5;
    let cy = bounds.y + bounds.depth * 0.5;
    let hw = bounds.width * 0.5;
    let hd = bounds.depth * 0.5;
    let rot = bb.rotation.unwrap_or(0.0);

    let mut out = Vec::new();
    for edge in &prof.active_edges {
        for &off in &prof.track_offsets_mm {
            let (local_pt, local_out_deg) = match edge.as_str() {
                "left" => (Vec2 { x: -hw, y: off }, 180.0),
                "right" => (Vec2 { x: hw, y: off }, 0.0),
                "top" => (Vec2 { x: off, y: -hd }, 270.0),
                "bottom" => (Vec2 { x: off, y: hd }, 90.0),
                _ => continue,
            };
            let rp = rotate(local_pt, rot);
            out.push(ModuleInterfacePoint {
                x: cx + rp.x,
                y: cy + rp.y,
                outward_deg: norm_angle_deg(local_out_deg + rot),
            });
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleWarningKind {
    /// A turnout, crossing, uncoupler, or turntable straddles a module seam.
    TurnoutOnSeam,
    /// A track crosses a module edge at an angle > 8° off perpendicular (90°).
    ObliqueCrossing,
    /// A track crosses a standardized module endplate > 4 mm off any profile centerline.
    MisalignedInterface,
}

#[derive(Debug, Clone)]
pub struct ModuleJointWarning {
    pub kind: ModuleWarningKind,
    pub x: f64,
    pub y: f64,
    pub detail_de: String,
    pub detail_en: String,
}

fn seg_intersect(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> Option<(f64, Vec2)> {
    let rx = a1.x - a0.x;
    let ry = a1.y - a0.y;
    let sx = b1.x - b0.x;
    let sy = b1.y - b0.y;
    let denom = rx * sy - ry * sx;
    if denom.abs() < 1e-8 {
        return None;
    }
    let dx = b0.x - a0.x;
    let dy = b0.y - a0.y;
    let t = (dx * sy - dy * sx) / denom;
    let u = (dx * ry - dy * rx) / denom;
    if (-1e-4..=1.0 + 1e-4).contains(&t) && (-1e-4..=1.0 + 1e-4).contains(&u) {
        let tc = t.clamp(0.0, 1.0);
        Some((
            tc,
            Vec2 {
                x: a0.x + tc * rx,
                y: a0.y + tc * ry,
            },
        ))
    } else {
        None
    }
}

/// Validates all module joints & seams in the layout:
/// detects turnouts/specials straddling seams, non-perpendicular crossings, and misaligned end-profiles.
pub fn validate_module_joints(layout: &Layout, catalogs: &[Catalog]) -> Vec<ModuleJointWarning> {
    let boards = get_baseboards_slice(layout);
    let active_boards: Vec<&BaseboardConfig> = boards.iter().filter(|b| b.enabled).collect();
    let has_modules = active_boards.len() >= 2
        || active_boards.iter().any(|b| b.module_profile.is_some());
    if !has_modules {
        return Vec::new();
    }

    let mut warnings = Vec::new();
    let mut seen: HashSet<(String, i64, i64)> = HashSet::new();

    for bb in &active_boards {
        let poly = get_baseboard_polygon(bb);
        if poly.len() < 3 {
            continue;
        }
        let bname = bb.name.clone().unwrap_or_else(|| "Modul".into());
        let ifaces = module_interface_points(bb);

        for piece in &layout.pieces {
            let entry = find_entry(catalogs, &piece.catalog_id);
            let kind_str = entry.map(|e| e.kind.as_str()).unwrap_or("straight");
            let is_special = crate::is_turnout_kind(kind_str)
                || matches!(kind_str, "crossing" | "double-slip" | "turntable" | "transfer-table")
                || entry.is_some_and(crate::catalog::is_uncoupler_entry);

            let branches = sample_track_branches_world(piece, entry);
            for br in &branches {
                for tw in br.windows(2) {
                    let t_ang = (tw[1].y - tw[0].y).atan2(tw[1].x - tw[0].x);
                    for ei in 0..poly.len() {
                        let e0 = poly[ei];
                        let e1 = poly[(ei + 1) % poly.len()];
                        let Some((_, pt)) = seg_intersect(tw[0], tw[1], e0, e1) else {
                            continue;
                        };
                        let key = (piece.id.clone(), (pt.x / 6.0).round() as i64, (pt.y / 6.0).round() as i64);
                        if !seen.insert(key) {
                            continue;
                        }
                        if is_special {
                            warnings.push(ModuleJointWarning {
                                kind: ModuleWarningKind::TurnoutOnSeam,
                                x: pt.x,
                                y: pt.y,
                                detail_de: format!("Weiche/Sondergleis {} liegt auf Modulkante ({bname})", piece.catalog_id),
                                detail_en: format!("Turnout/special {} straddles module seam ({bname})", piece.catalog_id),
                            });
                            continue;
                        }
                        let e_ang = (e1.y - e0.y).atan2(e1.x - e0.x);
                        let dot = (t_ang.cos() * e_ang.cos() + t_ang.sin() * e_ang.sin()).abs();
                        // Perpendicular crossing has dot == 0; > sin(8°) ≈ 0.14 means oblique
                        if dot > 0.14 {
                            let off_deg = dot.asin().to_degrees();
                            warnings.push(ModuleJointWarning {
                                kind: ModuleWarningKind::ObliqueCrossing,
                                x: pt.x,
                                y: pt.y,
                                detail_de: format!("Gleis {} kreuzt Kante schraeg ({:.0}° von 90°)", piece.catalog_id, off_deg),
                                detail_en: format!("Track {} crosses seam obliquely ({:.0}° off 90°)", piece.catalog_id, off_deg),
                            });
                        } else if !ifaces.is_empty() {
                            let min_d = ifaces
                                .iter()
                                .map(|ip| (ip.x - pt.x).hypot(ip.y - pt.y))
                                .fold(f64::INFINITY, f64::min);
                            if min_d > 4.0 && min_d < 120.0 {
                                warnings.push(ModuleJointWarning {
                                    kind: ModuleWarningKind::MisalignedInterface,
                                    x: pt.x,
                                    y: pt.y,
                                    detail_de: format!("Gleis {} liegt {:.1} mm neben dem Normprofil ({bname})", piece.catalog_id, min_d),
                                    detail_en: format!("Track {} is {:.1} mm off end-profile centerline ({bname})", piece.catalog_id, min_d),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    warnings
}

fn piece_center_world(piece: &TrackPiece) -> Vec2 {
    if piece.connectors.is_empty() {
        Vec2 {
            x: piece.transform.x,
            y: piece.transform.y,
        }
    } else {
        let n = piece.connectors.len() as f64;
        let sx: f64 = piece.connectors.iter().map(|c| c.x).sum();
        let sy: f64 = piece.connectors.iter().map(|c| c.y).sum();
        Vec2 { x: sx / n, y: sy / n }
    }
}

/// Packages a single baseboard and all tracks/roads/3D models inside it into a reusable,
/// origin-normalized `RailModuleFile`.
pub fn export_board_as_module(layout: &Layout, board_id: &str) -> Option<RailModuleFile> {
    let boards = get_baseboards_slice(layout);
    let bb = boards
        .into_iter()
        .find(|b| b.id.as_deref() == Some(board_id))?;
    let bounds = get_baseboard_bounds(&bb);
    let cx = bounds.x + bounds.width * 0.5;
    let cy = bounds.y + bounds.depth * 0.5;
    let rot = bb.rotation.unwrap_or(0.0);

    let to_local = |wx: f64, wy: f64| -> Vec2 {
        rotate(Vec2 { x: wx - cx, y: wy - cy }, -rot)
    };

    let mut local_bb = bb.clone();
    local_bb.position_mode = "custom".into();
    local_bb.custom_x = Some(-bb.width * 0.5);
    local_bb.custom_y = Some(-bb.depth * 0.5);
    local_bb.rotation = Some(0.0);

    let mut pieces = Vec::new();
    for p in &layout.pieces {
        let ctr = piece_center_world(p);
        if !is_point_inside_baseboard(ctr, &bb) {
            continue;
        }
        let mut lp = p.clone();
        let tp = to_local(p.transform.x, p.transform.y);
        lp.transform.x = tp.x;
        lp.transform.y = tp.y;
        lp.transform.rotation = norm_angle_deg(p.transform.rotation - rot);
        for c in &mut lp.connectors {
            let cp = to_local(c.x, c.y);
            c.x = cp.x;
            c.y = cp.y;
            c.angle = norm_angle_deg(c.angle - rot);
            c.connected_to = None;
        }
        pieces.push(lp);
    }

    let mut models3d: Vec<Model3D> = Vec::new();
    if let Some(ref ms) = layout.models {
        for m in ms {
            let pt = Vec2 { x: m.transform.x, y: m.transform.y };
            if !is_point_inside_baseboard(pt, &bb) {
                continue;
            }
            let mut lm = m.clone();
            let mp = to_local(m.transform.x, m.transform.y);
            lm.transform.x = mp.x;
            lm.transform.y = mp.y;
            lm.transform.rotation = norm_angle_deg(m.transform.rotation - rot);
            models3d.push(lm);
        }
    }

    Some(RailModuleFile {
        version: "1.0".into(),
        name: bb.name.clone().unwrap_or_else(|| "Modul".into()),
        scale: layout.scale.clone(),
        baseboard: local_bb,
        pieces,
        models3d,
    })
}

pub fn save_module_file(module: &RailModuleFile, path: &Path) -> Result<(), String> {
    let json = serde_json::to_string_pretty(module).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

pub fn load_module_file(path: &Path) -> Result<RailModuleFile, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}

/// Inserts a saved `RailModuleFile` into `layout`, snapping its baseboard edge-to-edge to
/// existing boards, transforming all tracks & 3D models with fresh unique IDs, and
/// automatically connecting boundary tracks across the seam.
/// Returns the newly inserted baseboard's ID.
pub fn insert_module_into_layout(
    layout: &mut Layout,
    module: &RailModuleFile,
    rotation_deg: f64,
    snap_to_existing: bool,
) -> String {
    let existing = get_baseboards_slice(layout);
    let new_board_num = existing.len() + 1;
    let mut new_board_id = format!("mod-{new_board_num}");
    while existing.iter().any(|b| b.id.as_deref() == Some(new_board_id.as_str())) {
        new_board_id.push('x');
    }

    let mut cand = module.baseboard.clone();
    cand.id = Some(new_board_id.clone());
    cand.name = Some(module.name.clone());
    cand.enabled = true;
    cand.position_mode = "custom".into();
    cand.rotation = Some(norm_angle_deg(rotation_deg));
    if let Some(last) = existing.last() {
        let lb = get_baseboard_bounds(last);
        cand.custom_x = Some(lb.x + lb.width);
        cand.custom_y = Some(lb.y);
    } else {
        cand.custom_x = Some(-cand.width * 0.5);
        cand.custom_y = Some(-cand.depth * 0.5);
    }

    if snap_to_existing && !existing.is_empty() {
        let snap = snap_baseboard(
            &cand,
            cand.custom_x.unwrap_or(0.0),
            cand.custom_y.unwrap_or(0.0),
            &existing,
            40.0,
        );
        cand.custom_x = Some(snap.x);
        cand.custom_y = Some(snap.y);
    }

    let final_bounds = get_baseboard_bounds(&cand);
    let cx = final_bounds.x + final_bounds.width * 0.5;
    let cy = final_bounds.y + final_bounds.depth * 0.5;
    let rot = cand.rotation.unwrap_or(0.0);

    let to_world = |lx: f64, ly: f64| -> Vec2 {
        let rp = rotate(Vec2 { x: lx, y: ly }, rot);
        Vec2 { x: cx + rp.x, y: cy + rp.y }
    };

    ensure_baseboards(layout).push(cand);

    let mut used_ids: HashSet<String> = layout.pieces.iter().map(|p| p.id.clone()).collect();
    let mut seq = layout.pieces.len() + 1;
    for p in &module.pieces {
        let mut wp = p.clone();
        let mut pid = format!("{new_board_id}-p{seq}");
        while !used_ids.insert(pid.clone()) {
            seq += 1;
            pid = format!("{new_board_id}-p{seq}");
        }
        seq += 1;
        wp.id = pid;
        let tp = to_world(p.transform.x, p.transform.y);
        wp.transform.x = tp.x;
        wp.transform.y = tp.y;
        wp.transform.rotation = norm_angle_deg(p.transform.rotation + rot);
        for c in &mut wp.connectors {
            let cp = to_world(c.x, c.y);
            c.x = cp.x;
            c.y = cp.y;
            c.angle = norm_angle_deg(c.angle + rot);
            c.connected_to = None;
        }
        layout.pieces.push(wp);
    }

    if !module.models3d.is_empty() {
        let ms = layout.models.get_or_insert_with(Vec::new);
        let mut mseq = ms.len() + 1;
        for m in &module.models3d {
            let mut wm = m.clone();
            wm.id = format!("{new_board_id}-m{mseq}");
            mseq += 1;
            let mp = to_world(m.transform.x, m.transform.y);
            wm.transform.x = mp.x;
            wm.transform.y = mp.y;
            wm.transform.rotation = norm_angle_deg(m.transform.rotation + rot);
            ms.push(wm);
        }
    }

    update_layout_connections(layout, 5.0, 35.0, 2.0);
    new_board_id
}

/// Returns a filtered copy of `layout` containing only the baseboard `board_id` and
/// all tracks/roads/3D models located inside it (for per-module BOM and Blueprint/PDF export).
pub fn filter_layout_to_board(layout: &Layout, board_id: &str) -> Layout {
    let boards = get_baseboards_slice(layout);
    let Some(bb) = boards.into_iter().find(|b| b.id.as_deref() == Some(board_id)) else {
        return layout.clone();
    };
    let mut out = layout.clone();
    out.name = format!("{} — {}", layout.name, bb.name.as_deref().unwrap_or(board_id));
    out.pieces = layout
        .pieces
        .iter()
        .filter(|p| is_point_inside_baseboard(piece_center_world(p), &bb))
        .cloned()
        .collect();
    out.models = layout.models.as_ref().map(|ms| {
        ms.iter()
            .filter(|m| is_point_inside_baseboard(Vec2 { x: m.transform.x, y: m.transform.y }, &bb))
            .cloned()
            .collect()
    });
    out.baseboards = Some(vec![bb.clone()]);
    out.baseboard = Some(bb);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{builtin_catalogs, create_piece, find_entry};
    use railbench_core::types::Transform;

    fn make_empty_layout(boards: Vec<BaseboardConfig>, pieces: Vec<TrackPiece>) -> Layout {
        let mut l = crate::RailbenchApp::default().layout;
        l.name = "ModTest".into();
        l.scale = "H0".into();
        l.pieces = pieces;
        l.baseboard = boards.first().cloned();
        l.baseboards = Some(boards);
        l.models = None;
        l
    }

    #[test]
    fn module_presets_generate_accurate_end_profile_interfaces_and_seam_validation() {
        let cats = builtin_catalogs();
        let straight = find_entry(&cats, "24188").unwrap();
        let turnout = find_entry(&cats, "24611").unwrap();

        let fremo_2g = MODULE_PRESETS.iter().find(|p| p.id == "fremo-h0-2g").unwrap();
        let bb = create_module_baseboard("mod-1".into(), "FREMO 2G #1".into(), fremo_2g, &[]);
        let ifaces = module_interface_points(&bb);
        assert_eq!(ifaces.len(), 4, "FREMO 2G must have 2 track interfaces on left + 2 on right");
        assert!(ifaces.iter().any(|ip| (ip.x + 500.0).abs() < 1e-3 && (ip.y - 23.0).abs() < 1e-3));

        // 1. Clean 90° crossing on FREMO 2G centerline (+23 mm) produces 0 warnings
        let clean_t = create_piece(
            "t-clean".into(),
            straight,
            Transform { x: 405.0, y: 23.0, rotation: 0.0 },
            Some("layer-1".into()),
        );
        let l_clean = make_empty_layout(vec![bb.clone()], vec![clean_t]);
        assert!(
            validate_module_joints(&l_clean, &cats).is_empty(),
            "perpendicular track on FREMO interface must produce zero warnings"
        );

        // 2. Turnout straddling the right seam (+500 mm) must emit TurnoutOnSeam
        let bad_sw = create_piece(
            "sw-seam".into(),
            turnout,
            Transform { x: 420.0, y: 23.0, rotation: 0.0 },
            Some("layer-1".into()),
        );
        let l_sw = make_empty_layout(vec![bb.clone()], vec![bad_sw]);
        let w_sw = validate_module_joints(&l_sw, &cats);
        assert!(
            w_sw.iter().any(|w| w.kind == ModuleWarningKind::TurnoutOnSeam),
            "turnout straddling module edge must trigger TurnoutOnSeam warning"
        );

        // 3. Oblique track crossing seam at 25° must emit ObliqueCrossing
        let bad_ang = create_piece(
            "t-oblique".into(),
            straight,
            Transform { x: 420.0, y: 0.0, rotation: 25.0 },
            Some("layer-1".into()),
        );
        let l_ang = make_empty_layout(vec![bb], vec![bad_ang]);
        let w_ang = validate_module_joints(&l_ang, &cats);
        assert!(
            w_ang.iter().any(|w| w.kind == ModuleWarningKind::ObliqueCrossing),
            "oblique track crossing module seam must trigger ObliqueCrossing warning"
        );
    }

    #[test]
    fn reusable_module_export_insert_snap_connect_and_filter_work() {
        let cats = builtin_catalogs();
        let straight = find_entry(&cats, "24188").unwrap();
        let fremo_1g = MODULE_PRESETS.iter().find(|p| p.id == "fremo-h0-1g").unwrap();
        let mut bb = create_module_baseboard("mod-1".into(), "Streckenmodul".into(), fremo_1g, &[]);
        bb.width = 188.3;
        bb.custom_x = Some(-188.3 * 0.5);

        // Single track spanning exact module length from left edge (-94.15) to right edge (+94.15)
        let t0 = create_piece(
            "t0".into(),
            straight,
            Transform { x: -188.3 * 0.5, y: 0.0, rotation: 0.0 },
            Some("layer-1".into()),
        );
        let mut layout = make_empty_layout(vec![bb], vec![t0]);

        let module = export_board_as_module(&layout, "mod-1").expect("export module");
        assert_eq!(module.pieces.len(), 1);

        // Insert a second copy of the module snapped right next to mod-1
        let mod2_id = insert_module_into_layout(&mut layout, &module, 0.0, true);
        assert_eq!(get_baseboards_slice(&layout).len(), 2);
        assert_eq!(layout.pieces.len(), 2);
        assert!(
            layout.pieces[0].connectors.iter().any(|c| c.connected_to.is_some()),
            "inserted module boundary track must automatically connect to neighbor module"
        );

        // Per-module filter isolates each module's own pieces
        let only_m1 = filter_layout_to_board(&layout, "mod-1");
        let only_m2 = filter_layout_to_board(&layout, &mod2_id);
        assert_eq!(only_m1.pieces.len(), 1);
        assert_eq!(only_m2.pieces.len(), 1);
        assert_ne!(only_m1.pieces[0].id, only_m2.pieces[0].id);
    }
}
