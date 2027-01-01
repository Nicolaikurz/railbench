use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, Vec2 as EguiVec2};
use railbench_core::geometry::{norm_angle_deg, rotate};
use railbench_core::snapping::{piece_connector_height, update_layout_connections};
use railbench_core::types::{Catalog, CatalogEntry, Elevation, Layout, TrackPiece, Transform, Vec2};

use crate::board_tools::{get_baseboard_polygon, get_baseboards_slice};
use crate::catalog::{
    create_piece, disconnect_cross_type_connections, find_entry, is_road_id, local_connectors,
    snap_flex_endpoint,
};
use crate::export::sample_track_branches_world;

use crate::canvas2d::Camera2D;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearanceKind {
    VerticalHeadroom,
    HorizontalCurve,
    /// A 3D object (box of the model) reaches into the NEM 102 clearance profile of a track.
    /// `piece_a` is the track, `piece_b` the model id.
    ObjectClearance,
}

#[derive(Debug, Clone)]
pub struct ClearanceViolation {
    pub kind: ClearanceKind,
    pub pos: Vec2,
    pub piece_a: String,
    pub piece_b: String,
    pub actual_mm: f64,
    pub required_mm: f64,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct CadToolsState {
    pub parallel_spacing_mm: f64,
    pub parallel_side: f64,
    pub nem_check_enabled: bool,
    pub nem_cache_version: u64,
    pub nem_violations: Vec<ClearanceViolation>,
    pub nem_focus_idx: usize,
    pub reachability_enabled: bool,
    pub max_reach_mm: f64,
    pub last_unreachable_pct: f32,
}

impl Default for CadToolsState {
    fn default() -> Self {
        Self {
            parallel_spacing_mm: 64.3,
            parallel_side: 1.0,
            nem_check_enabled: false,
            nem_cache_version: 0,
            nem_violations: Vec::new(),
            nem_focus_idx: 0,
            reachability_enabled: false,
            max_reach_mm: 800.0,
            last_unreachable_pct: 0.0,
        }
    }
}

impl CadToolsState {
    pub fn default_spacing_for_catalog(scale: &str, catalog_id: &str) -> f64 {
        let lower = catalog_id.to_ascii_lowercase();
        if lower.contains("maerklin-c") || lower.contains("trix-c") {
            return 64.3;
        }
        if lower.contains("maerklin-k") {
            return 64.6;
        }
        if lower.contains("piko-a") {
            return 61.88;
        }
        if lower.contains("roco-line") {
            return 61.6;
        }
        match scale.to_ascii_uppercase().as_str() {
            "TT" => 43.0,
            "N" => 33.6,
            "Z" => 25.0,
            "0" => 105.0,
            "1" => 145.0,
            "G" => 160.0,
            _ => 64.3,
        }
    }
}

pub(super) fn signed_angle_diff(a: f64, b: f64) -> f64 {
    let mut d = (b - a) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    d
}

pub(super) fn layer_height_map(layout: &Layout) -> HashMap<&str, (f64, bool)> {
    let mut map = HashMap::new();
    if let Some(layers) = &layout.layers {
        for l in layers {
            map.insert(l.id.as_str(), (l.height_mm.unwrap_or(0.0), l.visible));
        }
    }
    map
}

pub(super) fn connector_world_elev(piece: &TrackPiece, conn_idx: usize, layers: &HashMap<&str, (f64, bool)>) -> f64 {
    let lid = piece.layer_id.as_deref().unwrap_or("layer-1");
    let lh = layers.get(lid).map(|v| v.0).unwrap_or(0.0);
    piece_connector_height(piece, conn_idx, lh)
}

fn find_preferred_rail_catalog<'a>(
    catalogs: &'a [Catalog],
    piece_cat_id: &str,
    active_catalog_idx: usize,
) -> Option<&'a Catalog> {
    if let Some(cat) = catalogs.iter().find(|c| {
        c.is_road != Some(true) && c.entries.iter().any(|e| e.id == piece_cat_id)
    }) {
        return Some(cat);
    }
    if let Some(cat) = catalogs.get(active_catalog_idx) {
        if cat.is_road != Some(true) {
            return Some(cat);
        }
    }
    catalogs.iter().find(|c| c.is_road != Some(true))
}

fn snap_transform_for_entry(entry: &CatalogEntry, target_pos: Vec2, target_angle: f64, conn_idx: usize) -> Option<Transform> {
    let locals = local_connectors(entry);
    let lc = locals.get(conn_idx)?;
    let rot = norm_angle_deg(target_angle + 180.0 - lc.angle);
    let ro = rotate(Vec2 { x: lc.x, y: lc.y }, rot);
    Some(Transform {
        x: target_pos.x - ro.x,
        y: target_pos.y - ro.y,
        rotation: rot,
    })
}

fn connector_world_pose(entry: &CatalogEntry, tr: Transform, conn_idx: usize) -> Option<(Vec2, f64)> {
    let locals = local_connectors(entry);
    let lc = locals.get(conn_idx)?;
    let ro = rotate(Vec2 { x: lc.x, y: lc.y }, tr.rotation);
    Some((
        Vec2 {
            x: tr.x + ro.x,
            y: tr.y + ro.y,
        },
        norm_angle_deg(tr.rotation + lc.angle),
    ))
}

// ============================================================================
//  1. GAP CLOSER ("Gleisluecke schliessen")
// ============================================================================

/// Bridges an open gap between two selected tracks (or between a single selected track's open
/// connector and the closest opposing open connector, or closest global pair if nothing is selected).
/// Uses a 3-tier solver: exact 1-piece catalog match -> 2-piece combo -> smooth flex-track spline.
pub fn close_gap_between_selected(
    layout: &mut Layout,
    catalogs: &[Catalog],
    selected: &HashSet<String>,
    next_seq: &mut u64,
    active_catalog_idx: usize,
) -> Result<(Vec<String>, String), String> {
    let layers = layer_height_map(layout);

    // Collect open non-road connectors
    let mut open_conns: Vec<(usize, usize, Vec2, f64, f64, bool)> = Vec::new();
    for (pi, p) in layout.pieces.iter().enumerate() {
        if is_road_id(catalogs, &p.catalog_id) {
            continue;
        }
        let is_sel = selected.contains(&p.id);
        for (ci, c) in p.connectors.iter().enumerate() {
            if c.connected_to.is_none() {
                let elev = connector_world_elev(p, ci, &layers);
                open_conns.push((pi, ci, Vec2 { x: c.x, y: c.y }, c.angle, elev, is_sel));
            }
        }
    }

    if open_conns.len() < 2 {
        return Err("Need at least two open track connectors to close a gap.".into());
    }

    let selected_count = selected
        .iter()
        .filter(|sid| layout.pieces.iter().any(|p| &p.id == *sid && !is_road_id(catalogs, &p.catalog_id)))
        .count();

    let mut best_pair: Option<(f64, usize, usize)> = None;
    for i in 0..open_conns.len() {
        for j in (i + 1)..open_conns.len() {
            let a = &open_conns[i];
            let b = &open_conns[j];
            if a.0 == b.0 {
                continue;
            }
            if selected_count >= 2 && !(a.5 && b.5) {
                continue;
            }
            if selected_count == 1 && !(a.5 || b.5) {
                continue;
            }
            let dist = (a.2.x - b.2.x).hypot(a.2.y - b.2.y);
            if !(18.0..=950.0).contains(&dist) {
                continue;
            }
            if (a.4 - b.4).abs() > 250.0 {
                continue;
            }
            if best_pair.is_none_or(|(bd, _, _)| dist < bd) {
                best_pair = Some((dist, i, j));
            }
        }
    }

    let Some((gap_dist, idx_a, idx_b)) = best_pair else {
        return Err("No compatible open track connector pair found within 18..950 mm.".into());
    };

    let (pi_a, _, pa, ang_a, elev_a, _) = open_conns[idx_a];
    let (_, _, pb, ang_b, elev_b, _) = open_conns[idx_b];
    let target_layer_id = layout.pieces[pi_a].layer_id.clone();
    let target_lh = layers
        .get(target_layer_id.as_deref().unwrap_or("layer-1"))
        .map(|v| v.0)
        .unwrap_or(0.0);

    let pref_cat = find_preferred_rail_catalog(
        catalogs,
        &layout.pieces[pi_a].catalog_id,
        active_catalog_idx,
    )
    .ok_or_else(|| "No rail catalog available for gap closing.".to_string())?;

    let mut candidates: Vec<&CatalogEntry> = pref_cat
        .entries
        .iter()
        .filter(|e| {
            e.is_road != Some(true)
                && matches!(e.kind.as_str(), "straight" | "curve")
                && local_connectors(e).len() == 2
        })
        .collect();
    // Deduplicate geometry signatures for fast 2-piece search
    candidates.truncate(36);

    let desired_end_ang = norm_angle_deg(ang_b + 180.0);

    // Tier 1: Exact 1-piece match from catalog
    let mut best_1: Option<(f64, &CatalogEntry, Transform, usize)> = None;
    for &e in &candidates {
        for start_ci in [0usize, 1usize] {
            let end_ci = 1 - start_ci;
            if let Some(tr) = snap_transform_for_entry(e, pa, ang_a, start_ci) {
                if let Some((ep, eang)) = connector_world_pose(e, tr, end_ci) {
                    let pos_err = ep.x.sub(pb.x).hypot(ep.y - pb.y);
                    let ang_err = signed_angle_diff(eang, desired_end_ang).abs();
                    if pos_err <= 3.2 && ang_err <= 4.5 {
                        let score = pos_err + ang_err * 0.6;
                        if best_1.is_none_or(|(bs, _, _, _)| score < bs) {
                            best_1 = Some((score, e, tr, start_ci));
                        }
                    }
                }
            }
        }
    }

    if let Some((_, entry, tr, start_ci)) = best_1 {
        let id = format!("piece-{}", *next_seq);
        *next_seq += 1;
        let piece = create_piece(id.clone(), entry, tr, target_layer_id);
        layout.pieces.push(piece);
        let chain = vec![(id, start_ci == 1)];
        return Ok(finalize_gap_bridge(
            layout,
            catalogs,
            &chain,
            elev_a,
            elev_b,
            target_lh,
            format!("Gap closed with 1x {} ({:.1} mm)", entry.id, gap_dist),
        ));
    }

    // Tier 2: Exact 2-piece match from catalog (straight+curve, curve+curve, or 2 straights)
    let mut best_2: Option<(f64, &CatalogEntry, Transform, usize, &CatalogEntry, Transform, usize)> = None;
    for &e1 in &candidates {
        for c1_start in [0usize, 1usize] {
            let c1_end = 1 - c1_start;
            let Some(tr1) = snap_transform_for_entry(e1, pa, ang_a, c1_start) else {
                continue;
            };
            let Some((mid_pos, mid_ang)) = connector_world_pose(e1, tr1, c1_end) else {
                continue;
            };
            for &e2 in &candidates {
                for c2_start in [0usize, 1usize] {
                    let c2_end = 1 - c2_start;
                    let Some(tr2) = snap_transform_for_entry(e2, mid_pos, mid_ang, c2_start) else {
                        continue;
                    };
                    if let Some((ep, eang)) = connector_world_pose(e2, tr2, c2_end) {
                        let pos_err = ep.x.sub(pb.x).hypot(ep.y - pb.y);
                        let ang_err = signed_angle_diff(eang, desired_end_ang).abs();
                        if pos_err <= 3.5 && ang_err <= 5.5 {
                            let score = pos_err + ang_err * 0.6;
                            if best_2.is_none_or(|(bs, _, _, _, _, _, _)| score < bs) {
                                best_2 = Some((score, e1, tr1, c1_start, e2, tr2, c2_start));
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some((_, e1, tr1, c1_start, e2, tr2, c2_start)) = best_2 {
        let id1 = format!("piece-{}", *next_seq);
        *next_seq += 1;
        let id2 = format!("piece-{}", *next_seq);
        *next_seq += 1;
        let p1 = create_piece(id1.clone(), e1, tr1, target_layer_id.clone());
        let p2 = create_piece(id2.clone(), e2, tr2, target_layer_id);
        layout.pieces.push(p1);
        layout.pieces.push(p2);
        let chain = vec![(id1, c1_start == 1), (id2, c2_start == 1)];
        return Ok(finalize_gap_bridge(
            layout,
            catalogs,
            &chain,
            elev_a,
            elev_b,
            target_lh,
            format!("Gap closed with {} + {}", e1.id, e2.id),
        ));
    }

    // Tier 3: Smooth flex-track bridge
    let flex_entry = pref_cat
        .entries
        .iter()
        .find(|e| e.kind == "flex" && e.is_road != Some(true))
        .or_else(|| {
            catalogs
                .iter()
                .filter(|c| c.is_road != Some(true))
                .flat_map(|c| c.entries.iter())
                .find(|e| e.kind == "flex")
        });

    let Some(flex_e) = flex_entry else {
        return Err("No matching 1- or 2-piece geometry found and catalog has no Flex Track.".into());
    };

    let tr0 = snap_transform_for_entry(flex_e, pa, ang_a, 0)
        .ok_or_else(|| "Flex track entry has invalid connectors.".to_string())?;
    let id = format!("piece-{}", *next_seq);
    *next_seq += 1;
    let mut flex_piece = create_piece(id.clone(), flex_e, tr0, target_layer_id);
    if !snap_flex_endpoint(&mut flex_piece, catalogs, 1, pb, ang_b) {
        return Err(format!(
            "Gap ({:.0} mm) exceeds flex track bounds or curvature limit.",
            gap_dist
        ));
    }
    let len_str = flex_piece
        .custom_length
        .map(|l| format!("{l:.0} mm"))
        .unwrap_or_else(|| format!("{gap_dist:.0} mm"));
    layout.pieces.push(flex_piece);
    let chain = vec![(id, false)];
    Ok(finalize_gap_bridge(
        layout,
        catalogs,
        &chain,
        elev_a,
        elev_b,
        target_lh,
        format!("Gap bridged with Flex Track {} ({len_str})", flex_e.id),
    ))
}

fn finalize_gap_bridge(
    layout: &mut Layout,
    catalogs: &[Catalog],
    chain: &[(String, bool)],
    elev_a: f64,
    elev_b: f64,
    target_lh: f64,
    base_msg: String,
) -> (Vec<String>, String) {
    let ids: Vec<String> = chain.iter().map(|(id, _)| id.clone()).collect();
    if (elev_a - elev_b).abs() > 0.2 {
        match crate::ramp_tools::apply_auto_ramp_for_chain(
            layout,
            catalogs,
            chain,
            elev_a,
            elev_b,
            crate::ramp_tools::RampProfile::Linear,
        ) {
            Ok(summary) => {
                let steep = if summary.effective_max_pct > 4.0 {
                    " (steep!)"
                } else {
                    ""
                };
                let msg = format!(
                    "{base_msg} — Auto-Ramp Δ{:+.1} mm ({:.1}%){steep}",
                    summary.total_rise_mm, summary.max_gradient_pct
                );
                return (ids, msg);
            }
            Err(_) => {
                update_layout_connections(layout, 4.0, 35.0, 1.0);
                disconnect_cross_type_connections(layout, catalogs);
                return (ids, base_msg);
            }
        }
    }

    let rel_a = elev_a - target_lh;
    if rel_a.abs() > 0.2 {
        for (pid, _) in chain {
            if let Some(pc) = layout.pieces.iter_mut().find(|p| &p.id == pid) {
                pc.elevation = Some(Elevation {
                    start: rel_a,
                    end: rel_a,
                });
            }
        }
    }
    update_layout_connections(layout, 4.0, 35.0, 1.0);
    disconnect_cross_type_connections(layout, catalogs);
    (ids, base_msg)
}

pub(super) trait SubExt {
    fn sub(self, rhs: f64) -> f64;
}
impl SubExt for f64 {
    fn sub(self, rhs: f64) -> f64 {
        self - rhs
    }
}

// ============================================================================
//  2. PARALLEL TRACK GENERATOR ("Parallelgleis")
// ============================================================================

/// Generates parallel tracks at `spacing_mm` on `side` (`+1.0` right / `-1.0` left of heading)
/// for all currently selected non-road pieces, matching catalog radii automatically for curves.
pub fn generate_parallel_tracks(
    layout: &mut Layout,
    catalogs: &[Catalog],
    selected: &HashSet<String>,
    spacing_mm: f64,
    side: f64,
    next_seq: &mut u64,
) -> Result<Vec<String>, String> {
    if spacing_mm.abs() < 15.0 {
        return Err("Parallel track spacing must be at least 15 mm.".into());
    }
    let side_sign = if side < 0.0 { -1.0 } else { 1.0 };
    let selected_pieces: Vec<TrackPiece> = layout
        .pieces
        .iter()
        .filter(|p| selected.contains(&p.id) && !is_road_id(catalogs, &p.catalog_id))
        .cloned()
        .collect();

    if selected_pieces.is_empty() {
        return Err("Select one or more track pieces first.".into());
    }

    let mut created_ids = Vec::new();

    for src in selected_pieces {
        let Some(orig_entry) = find_entry(catalogs, &src.catalog_id) else {
            continue;
        };
        let owner_cat = find_preferred_rail_catalog(catalogs, &src.catalog_id, 0);

        match orig_entry.kind.as_str() {
            "curve" => {
                let r = src.custom_radius.or(orig_entry.radius).unwrap_or(360.0);
                let ang = src.custom_angle.or(orig_entry.angle).unwrap_or(30.0);
                let dir = if ang < 0.0 { -1.0 } else { 1.0 };
                let r_target = r - dir * side_sign * spacing_mm;
                if r_target < 85.0 {
                    continue;
                }

                // World center of original curve circle
                let c_off = rotate(Vec2 { x: 0.0, y: dir * r }, src.transform.rotation);
                let center_w = Vec2 {
                    x: src.transform.x + c_off.x,
                    y: src.transform.y + c_off.y,
                };

                // Look for a matching catalog curve in the same system within 18 mm of r_target
                let matched_entry = owner_cat.and_then(|cat| {
                    cat.entries
                        .iter()
                        .filter(|e| e.kind == "curve" && e.is_road != Some(true))
                        .filter_map(|e| {
                            let er = e.radius?;
                            let ea = e.angle?;
                            if ea.signum() != ang.signum() && (ea + ang).abs() > 1e-3 {
                                return None;
                            }
                            if (ea.abs() - ang.abs()).abs() > 2.5 {
                                return None;
                            }
                            let diff = (er - r_target).abs();
                            if diff <= 18.0 {
                                Some((diff, e, er))
                            } else {
                                None
                            }
                        })
                        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
                });

                let (use_entry, r_use, custom_rad) = if let Some((_, me, er)) = matched_entry {
                    (me.clone(), er, None)
                } else {
                    let mut clone_e = orig_entry.clone();
                    clone_e.radius = Some(r_target);
                    (clone_e, r_target, Some(r_target))
                };

                let new_c_off = rotate(Vec2 { x: 0.0, y: dir * r_use }, src.transform.rotation);
                let new_tr = Transform {
                    x: center_w.x - new_c_off.x,
                    y: center_w.y - new_c_off.y,
                    rotation: src.transform.rotation,
                };
                let new_id = format!("piece-{}", *next_seq);
                *next_seq += 1;
                let mut np = create_piece(new_id.clone(), &use_entry, new_tr, src.layer_id.clone());
                if custom_rad.is_some() {
                    np.custom_radius = custom_rad;
                    np.custom_angle = Some(ang);
                }
                np.elevation = src.elevation;
                np.has_catenary = src.has_catenary;
                layout.pieces.push(np);
                created_ids.push(new_id);
            }
            "flex" if src.connectors.len() >= 2 => {
                let c0 = &src.connectors[0];
                let c1 = &src.connectors[1];
                let h0 = norm_angle_deg(c0.angle + 180.0);
                let h1 = c1.angle;
                let n0 = rotate(Vec2 { x: 0.0, y: side_sign * spacing_mm }, h0);
                let n1 = rotate(Vec2 { x: 0.0, y: side_sign * spacing_mm }, h1);
                let tr_new = Transform {
                    x: c0.x + n0.x,
                    y: c0.y + n0.y,
                    rotation: h0,
                };
                let target1 = Vec2 {
                    x: c1.x + n1.x,
                    y: c1.y + n1.y,
                };
                let target1_conn_ang = norm_angle_deg(h1 + 180.0);
                let new_id = format!("piece-{}", *next_seq);
                *next_seq += 1;
                let mut np = create_piece(new_id.clone(), orig_entry, tr_new, src.layer_id.clone());
                if snap_flex_endpoint(&mut np, catalogs, 1, target1, target1_conn_ang) {
                    np.elevation = src.elevation;
                    np.has_catenary = src.has_catenary;
                    layout.pieces.push(np);
                    created_ids.push(new_id);
                }
            }
            _ => {
                // Straight, turnout, or crossing: offset perpendicularly to piece rotation
                let n = rotate(Vec2 { x: 0.0, y: side_sign * spacing_mm }, src.transform.rotation);
                let new_tr = Transform {
                    x: src.transform.x + n.x,
                    y: src.transform.y + n.y,
                    rotation: src.transform.rotation,
                };
                let new_id = format!("piece-{}", *next_seq);
                *next_seq += 1;
                let mut np = create_piece(new_id.clone(), orig_entry, new_tr, src.layer_id.clone());
                np.elevation = src.elevation;
                np.has_catenary = src.has_catenary;
                layout.pieces.push(np);
                created_ids.push(new_id);
            }
        }
    }

    if created_ids.is_empty() {
        return Err("No valid parallel tracks could be generated at this spacing.".into());
    }
    update_layout_connections(layout, 4.0, 35.0, 1.0);
    disconnect_cross_type_connections(layout, catalogs);
    Ok(created_ids)
}


mod analysis;
mod fan_zone;
pub use analysis::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{builtin_catalogs, find_entry};

    fn h0_layout_with_board(width: f64, depth: f64) -> Layout {
        let mut l = crate::make_empty_layout();
        l.name = "CadTest".into();
        if let Some(bb) = l.baseboards.as_mut().and_then(|bs| bs.first_mut()) {
            bb.width = width;
            bb.depth = depth;
        }
        l
    }

    #[test]
    fn gap_closer_bridges_straight_gap_with_exact_catalog_piece() {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        // Leave exact 188.3 mm gap between p0 [0..188.3] and p1 [376.6..564.9]
        let p0 = create_piece("p0".into(), e24188, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        let p1 = create_piece("p1".into(), e24188, Transform { x: 376.6, y: 0.0, rotation: 0.0 }, None);
        layout.pieces = vec![p0, p1];
        let mut sel = HashSet::from(["p0".into(), "p1".into()]);
        let mut seq = 10u64;

        let (added, msg) = close_gap_between_selected(&mut layout, &catalogs, &sel, &mut seq, 0).unwrap();
        assert_eq!(added.len(), 1);
        assert!(msg.contains("24188"), "expected exact 24188 match, got: {msg}");
        assert_eq!(layout.pieces.len(), 3);
        let bridge = layout.pieces.iter().find(|p| p.id == added[0]).unwrap();
        assert!(bridge.connectors.iter().all(|c| c.connected_to.is_some()));
        sel.clear();
    }

    #[test]
    fn gap_closer_bridges_offset_gap_with_flex_track() {
        let catalogs = builtin_catalogs();
        // Piko A-Gleis has flex track 55209 + 55200 straights
        let e_str = find_entry(&catalogs, "55200").unwrap();
        let cat_idx = catalogs.iter().position(|c| c.entries.iter().any(|e| e.id == "55200")).unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let p0 = create_piece("p0".into(), e_str, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        // Lateral + axial offset that no standard single straight/curve bridges
        let p1 = create_piece("p1".into(), e_str, Transform { x: 520.0, y: 28.0, rotation: 0.0 }, None);
        layout.pieces = vec![p0, p1];
        let sel = HashSet::from(["p0".into(), "p1".into()]);
        let mut seq = 10u64;

        let (added, _msg) = close_gap_between_selected(&mut layout, &catalogs, &sel, &mut seq, cat_idx).unwrap();
        assert_eq!(added.len(), 1);
        let bridge = layout.pieces.iter().find(|p| p.id == added[0]).unwrap();
        assert!(bridge.connectors.iter().all(|c| c.connected_to.is_some()));
    }

    #[test]
    fn gap_closer_applies_auto_ramp_when_heights_differ() {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        // Add a second layer at +90 mm (> old 80 mm cap) to test cross-layer auto-ramp gap closing
        layout.layers = Some(vec![
            railbench_core::types::Layer {
                id: "layer-1".into(),
                name: "Ground".into(),
                height_mm: Some(0.0),
                visible: true,
                locked: false,
                color: None,
                wood_plate_mode: None,
                wood_plate_thickness_mm: None,
                wood_plate_style: None,
                plates: None,
                terrain_field: None,
            },
            railbench_core::types::Layer {
                id: "layer-2".into(),
                name: "Upper".into(),
                height_mm: Some(90.0),
                visible: true,
                locked: false,
                color: None,
                wood_plate_mode: None,
                wood_plate_thickness_mm: None,
                wood_plate_style: None,
                plates: None,
                terrain_field: None,
            },
        ]);
        // Leave exact 24188 (188.3) + 24077 (77.5) = 265.8 mm gap between p0 (0 mm) and p1 (90 mm)
        let p0 = create_piece(
            "p0".into(),
            e24188,
            Transform { x: 0.0, y: 0.0, rotation: 0.0 },
            Some("layer-1".into()),
        );
        let p1 = create_piece(
            "p1".into(),
            e24188,
            Transform { x: 188.3 + 265.8, y: 0.0, rotation: 0.0 },
            Some("layer-2".into()),
        );
        layout.pieces = vec![p0, p1];
        let sel = HashSet::from(["p0".into(), "p1".into()]);
        let mut seq = 10u64;

        let (added, msg) = close_gap_between_selected(&mut layout, &catalogs, &sel, &mut seq, 0).unwrap();
        assert_eq!(added.len(), 2, "expected 2-piece unequal gap bridge, got {added:?}");
        assert!(msg.contains("Auto-Ramp"), "expected Auto-Ramp summary in message, got: {msg}");

        let b1 = layout.pieces.iter().find(|p| p.id == added[0]).unwrap();
        let b2 = layout.pieces.iter().find(|p| p.id == added[1]).unwrap();
        // Both bridge pieces must be fully connected at both ends in 3D
        assert!(b1.connectors.iter().all(|c| c.connected_to.is_some()), "b1 unconnected: {:?}", b1.connectors);
        assert!(b2.connectors.iter().all(|c| c.connected_to.is_some()), "b2 unconnected: {:?}", b2.connectors);

        // Elevations must be distributed proportionally to piece lengths (not naive 50/50 split)
        let e1 = b1.elevation.as_ref().expect("b1 has ramp elevation");
        let e2 = b2.elevation.as_ref().expect("b2 has ramp elevation");
        let mid_h = if (e1.start - 0.0).abs() < 0.1 { e1.end } else { e1.start };
        assert!((mid_h - 45.0).abs() > 10.0, "expected length-weighted mid height (not 50/50 45mm), got {mid_h}");
        let end_h = if (e2.start - mid_h).abs() < 0.1 { e2.end } else { e2.start };
        assert!((end_h - 90.0).abs() < 0.1, "expected end height 90.0 mm, got {end_h}");
    }

    #[test]
    fn parallel_track_generator_creates_parallel_straight_and_concentric_curve() {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let e24130 = find_entry(&catalogs, "24130").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let p0 = create_piece("p0".into(), e24188, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        let p1 = create_piece("p1".into(), e24130, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, None);
        layout.pieces = vec![p0, p1];
        let sel = HashSet::from(["p0".into(), "p1".into()]);
        let mut seq = 20u64;

        let created = generate_parallel_tracks(&mut layout, &catalogs, &sel, 64.3, -1.0, &mut seq).unwrap();
        assert_eq!(created.len(), 2);
        let par_str = layout.pieces.iter().find(|p| p.id == created[0]).unwrap();
        let par_crv = layout.pieces.iter().find(|p| p.id == created[1]).unwrap();
        assert!((par_str.transform.y - (-64.3)).abs() < 0.01);
        // R1 (360mm) offset outward (-1) snaps to Maerklin R2 (437.5mm -> wait: +64.3 = 424.3 matches R2 437.5 within 18mm!)
        assert_eq!(par_crv.catalog_id, "24230");
    }

    #[test]
    fn nem_clearance_detects_low_bridge_crossing_and_tight_parallel_tracks() {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let mut p_low = create_piece("low".into(), e24188, Transform { x: 0.0, y: 100.0, rotation: 0.0 }, None);
        p_low.elevation = Some(Elevation { start: 0.0, end: 0.0 });
        let mut p_high = create_piece("high".into(), e24188, Transform { x: 94.0, y: 0.0, rotation: 90.0 }, None);
        // Only 42 mm vertical separation -> violates NEM 102 (needs 75 mm)
        p_high.elevation = Some(Elevation { start: 42.0, end: 42.0 });
        // Parallel track only 32 mm away -> violates NEM 103 (needs 44 mm)
        let p_close = create_piece("close".into(), e24188, Transform { x: 0.0, y: 132.0, rotation: 0.0 }, None);
        layout.pieces = vec![p_low, p_high, p_close];

        let violations = check_nem_clearances(&layout, &catalogs);
        assert!(
            violations.iter().any(|v| v.kind == ClearanceKind::VerticalHeadroom),
            "expected NEM 102 vertical headroom violation, got {violations:?}"
        );
        assert!(
            violations.iter().any(|v| v.kind == ClearanceKind::HorizontalCurve),
            "expected NEM 103 horizontal clearance violation, got {violations:?}"
        );
    }

    fn clearance_model(id: &str, builtin: &str, x: f64, y: f64, rot: f64, w: f64, d: f64, h: f64, elev: f64) -> railbench_core::types::Model3D {
        railbench_core::types::Model3D {
            id: id.into(), name: id.into(), category: "buildings".into(),
            transform: Transform { x, y, rotation: rot }, elevation: Some(elev), scale: None, layer_id: None,
            width: w, depth: d, height: h, model_type: "builtin".into(), builtin_id: Some(builtin.into()),
            mountain_style: None, mountain_path: None, ground_terrain_type: None, file_data: None, file_name: None,
        }
    }

    /// One straight H0 track along x (0..188.3, y = 0) at `elev`, plus the given models.
    fn object_check(elev: f64, catenary: bool, models: Vec<railbench_core::types::Model3D>) -> Vec<ClearanceViolation> {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let mut t = create_piece("track".into(), e24188, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        t.elevation = Some(Elevation { start: elev, end: elev });
        t.has_catenary = Some(catenary);
        layout.pieces = vec![t];
        layout.models = Some(models);
        check_nem_clearances(&layout, &catalogs)
            .into_iter()
            .filter(|v| v.kind == ClearanceKind::ObjectClearance)
            .collect()
    }

    #[test]
    fn segment_rect_distance_basics() {
        use super::analysis::segment_rect_distance;
        let v = |x: f64, y: f64| Vec2 { x, y };
        assert_eq!(segment_rect_distance(v(-50.0, 0.0), v(50.0, 0.0), 10.0, 5.0).0, 0.0); // crosses
        assert_eq!(segment_rect_distance(v(0.0, 0.0), v(50.0, 0.0), 10.0, 5.0).0, 0.0); // starts inside
        assert!((segment_rect_distance(v(-50.0, 20.0), v(50.0, 20.0), 10.0, 5.0).0 - 15.0).abs() < 1e-9); // parallel
        let (d, _) = segment_rect_distance(v(13.0, 9.0), v(30.0, 30.0), 10.0, 5.0); // nearest = corner
        assert!((d - 5.0).abs() < 1e-9, "{d}");
    }

    #[test]
    fn nem102_table_and_profile_shape_h0() {
        use super::analysis::{nem102_half_width_at, nem102_max_half_width, nem102_profile_for_gauge};
        let p = nem102_profile_for_gauge(16.5);
        assert_eq!(p.name, "H0");
        assert_eq!((p.bl1, p.bl2, p.bl3, p.hl1, p.hl3, p.hl4, p.bl4, p.hl5), (48.0, 32.0, 42.0, 11.0, 45.0, 59.0, 38.0, 65.0));
        assert_eq!(nem102_profile_for_gauge(9.0).name, "N");
        assert_eq!(nem102_profile_for_gauge(45.0).name, "I");
        // stepped profile: BL3/2 below HL1, BL1/2 up to HL3, taper to BL2/2 at HL4, none above
        assert_eq!(nem102_half_width_at(&p, false, 0.0, 5.0), Some(21.0));
        assert_eq!(nem102_half_width_at(&p, false, 0.0, 20.0), Some(24.0));
        assert_eq!(nem102_half_width_at(&p, false, 0.0, 52.0), Some(20.0));
        assert_eq!(nem102_half_width_at(&p, false, 0.0, 59.0), Some(16.0));
        assert_eq!(nem102_half_width_at(&p, false, 0.0, 60.0), None);
        // with catenary: at least BL4/2 up to HL5
        assert_eq!(nem102_half_width_at(&p, true, 0.0, 62.0), Some(19.0));
        assert_eq!(nem102_half_width_at(&p, true, 0.0, 66.0), None);
        // a box spanning several zones is judged by the widest part it reaches
        assert_eq!(nem102_max_half_width(&p, false, 0.0, 2.0, 8.0), Some(21.0));
        assert_eq!(nem102_max_half_width(&p, false, 0.0, 2.0, 30.0), Some(24.0));
        assert_eq!(nem102_max_half_width(&p, false, 0.0, 52.0, 80.0), Some(20.0));
        // curve widening applies below HL4, not in the pantograph area
        assert_eq!(nem102_half_width_at(&p, false, 8.0, 20.0), Some(32.0));
        assert_eq!(nem102_half_width_at(&p, true, 8.0, 62.0), Some(19.0));
    }

    #[test]
    fn nem103_widening_per_car_group() {
        use super::analysis::nem103_widening;
        use CarGroup::*;
        assert!((nem103_widening(16.5, 360.0, A) - 7.8).abs() < 1e-9); // between 350 (8) and 400 (7)
        assert!((nem103_widening(16.5, 437.5, A) - 6.25).abs() < 1e-9); // R2 C-Gleis
        assert_eq!((nem103_widening(16.5, 600.0, A), nem103_widening(16.5, 600.0, B), nem103_widening(16.5, 600.0, C)), (4.0, 6.0, 9.0));
        assert_eq!(nem103_widening(16.5, 2000.0, C), 1.0);
        // below the table the trend of the first two values continues
        assert!((nem103_widening(16.5, 300.0, A) - 9.0).abs() < 1e-9); // 350: 8, 400: 7
        assert!((nem103_widening(16.5, 360.0, C) - 13.8).abs() < 1e-9); // 450: 12, 500: 11
        assert_eq!(nem103_widening(9.0, 175.0, A), 4.0); // N, first table value
        assert_eq!(nem103_widening(64.0, 5000.0, C), 18.0); // II, above 4000: last value
    }

    #[test]
    fn car_group_default_and_storage() {
        let catalogs = builtin_catalogs();
        let mut p = create_piece("t".into(), find_entry(&catalogs, "24188").unwrap(), Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        assert_eq!(CarGroup::of_piece(&p), CarGroup::A, "default is A");
        assert_eq!(CarGroup::C.to_piece_value(), Some("C".to_string()));
        assert_eq!(CarGroup::A.to_piece_value(), None, "default is not stored");
        p.car_group = Some("B".into());
        assert_eq!(CarGroup::of_piece(&p), CarGroup::B);
        // survives the JSON file format
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"carGroup\":\"B\""), "{json}");
        let back: TrackPiece = serde_json::from_str(&json).unwrap();
        assert_eq!(back.car_group.as_deref(), Some("B"));
    }

    #[test]
    fn object_on_or_too_close_to_track_is_reported() {
        // House right on the track
        let v = object_check(0.0, false, vec![clearance_model("house", "town-house", 94.0, 0.0, 0.0, 100.0, 80.0, 120.0, 0.0)]);
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!(v[0].piece_a, "track");
        assert_eq!(v[0].piece_b, "house");
        assert!(v[0].actual_mm < 1e-6);
        assert!(v[0].label.starts_with("NEM 102: house"), "{}", v[0].label);

        // Wall 22 mm from the track centre (needs BL1/2 = 24) -> conflict; 26 mm -> fine
        let v = object_check(0.0, false, vec![clearance_model("near", "town-house", 94.0, 22.0 + 40.0, 0.0, 100.0, 80.0, 120.0, 0.0)]);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!((v[0].actual_mm - 22.0).abs() < 0.5 && (v[0].required_mm - 24.0).abs() < 1e-6, "{v:?}");
        assert!(object_check(0.0, false, vec![clearance_model("ok", "town-house", 94.0, 26.0 + 40.0, 0.0, 100.0, 80.0, 120.0, 0.0)]).is_empty());

        // Far away -> nothing
        assert!(object_check(0.0, false, vec![clearance_model("far", "town-house", 94.0, 300.0, 0.0, 100.0, 80.0, 120.0, 0.0)]).is_empty());
    }

    #[test]
    fn rotated_box_is_measured_in_its_own_orientation() {
        // 200 x 20 box, centre 60 mm off the track; rotated 90 deg its long side points at the track
        let flat = clearance_model("wall", "town-house", 94.0, 60.0, 0.0, 200.0, 20.0, 80.0, 0.0);
        assert!(object_check(0.0, false, vec![flat]).is_empty(), "edge 50 mm away");
        let turned = clearance_model("wall", "town-house", 94.0, 60.0, 90.0, 200.0, 20.0, 80.0, 0.0);
        assert_eq!(object_check(0.0, false, vec![turned]).len(), 1, "reaches over the track");
    }

    #[test]
    fn low_platform_may_come_closer_than_buildings() {
        // Rail top (SO) is 9.6 mm above the track base. Platform 15 mm high -> 5.4 mm above SO,
        // i.e. inside the lower part (< HL1 = 11): BL3/2 = 21 mm suffices.
        let ok = clearance_model("bahnsteig", "platform", 94.0, 22.0 + 30.0, 0.0, 180.0, 60.0, 15.0, 0.0);
        assert!(object_check(0.0, false, vec![ok]).is_empty());
        let bad = clearance_model("bahnsteig", "platform", 94.0, 19.0 + 30.0, 0.0, 180.0, 60.0, 15.0, 0.0);
        let v = object_check(0.0, false, vec![bad]);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!((v[0].required_mm - 21.0).abs() < 1e-6, "{v:?}");
        // A tall building at 22 mm is not in the lower part -> conflict 22 < 24
        let tall = clearance_model("kiosk", "town-house", 94.0, 22.0 + 30.0, 0.0, 180.0, 60.0, 40.0, 0.0);
        assert_eq!(object_check(0.0, false, vec![tall]).len(), 1);
        // Anything not reaching above the rail top never touches the profile
        let flat = clearance_model("flat", "platform", 94.0, 5.0 + 30.0, 0.0, 180.0, 60.0, 8.0, 0.0);
        assert!(object_check(0.0, false, vec![flat]).is_empty());
    }

    #[test]
    fn heights_bridge_taper_and_catenary() {
        // Track on a bridge at 100 mm, 40 mm high house below it -> fine
        assert!(object_check(100.0, false, vec![clearance_model("under", "town-house", 94.0, 0.0, 0.0, 80.0, 60.0, 40.0, 0.0)]).is_empty());
        // Overhead structure starting 70 mm above the track base = 60.4 above SO:
        // fine without catenary (HL4 59), a conflict with catenary (HL5 65)
        let over = || clearance_model("over", "industry-building", 94.0, 0.0, 0.0, 80.0, 80.0, 30.0, 70.0);
        assert!(object_check(0.0, false, vec![over()]).is_empty());
        assert_eq!(object_check(0.0, true, vec![over()]).len(), 1);
        // Overhanging sign from 50 mm above SO upwards: profile there is only ~21.1 mm wide
        // (taper BL1 -> BL2), so 20 mm is a conflict and 22 mm is fine
        let sign = |off: f64| clearance_model("sign", "industry-building", 94.0, off + 10.0, 0.0, 80.0, 20.0, 30.0, 50.0 + 9.6);
        let v = object_check(0.0, false, vec![sign(20.0)]);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!((v[0].required_mm - (24.0 - 8.0 * 5.0 / 14.0)).abs() < 1e-6, "{v:?}");
        assert!(object_check(0.0, false, vec![sign(22.0)]).is_empty());
    }

    #[test]
    fn exempt_models_are_not_checked() {
        for id in ["engine-shed", "turntable-trainhall", "buffer-stop", "loco-br243", "mountain"] {
            let v = object_check(0.0, false, vec![clearance_model(id, id, 94.0, 0.0, 0.0, 150.0, 80.0, 80.0, 0.0)]);
            assert!(v.is_empty(), "{id}: {v:?}");
        }
        // A signal beside the track is checked like any other object
        let sig = clearance_model("signal", "light-signal", 94.0, 20.0, 0.0, 10.0, 10.0, 60.0, 0.0);
        assert_eq!(object_check(0.0, false, vec![sig]).len(), 1);
    }

    #[test]
    fn one_conflict_per_object_even_beside_several_tracks() {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        // Two consecutive straights, a long building 15 mm beside both
        layout.pieces = vec![
            create_piece("t1".into(), e24188, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None),
            create_piece("t2".into(), e24188, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, None),
        ];
        let mut long = clearance_model("hall", "industry-building", 188.3, 15.0 + 30.0, 0.0, 300.0, 60.0, 80.0, 0.0);
        long.name = "Bekohlungsanlage (Dampflok)".into();
        layout.models = Some(vec![long]);
        let v: Vec<_> = check_nem_clearances(&layout, &catalogs)
            .into_iter()
            .filter(|v| v.kind == ClearanceKind::ObjectClearance)
            .collect();
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!(v[0].label, "NEM 102: Bekohlungsanlage 15<24mm");
    }

    /// R1 curve (24130, R = 360 mm) with a 10 x 10 pillar whose edge is `edge` mm outside the
    /// curve's mid point; `group` = car group set on the track (None = default A).
    fn curve_with_pillar(edge: f64, group: Option<&str>) -> Vec<ClearanceViolation> {
        let catalogs = builtin_catalogs();
        let e = find_entry(&catalogs, "24130").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let mut t = create_piece("curve".into(), e, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        t.car_group = group.map(str::to_string);
        let branches = crate::export::sample_track_branches_world(&t, Some(e));
        let pts = &branches[0];
        let (m0, m1) = (pts[pts.len() / 2 - 1], pts[pts.len() / 2]);
        let (dx, dy) = (m1.x - m0.x, m1.y - m0.y);
        let len = dx.hypot(dy);
        let (nx, ny) = (-dy / len, dx / len);
        let off = edge + 5.0;
        layout.pieces = vec![t];
        layout.models = Some(vec![clearance_model("pillar", "industry-building", m1.x + nx * off, m1.y + ny * off, 0.0, 10.0, 10.0, 60.0, 0.0)]);
        check_nem_clearances(&layout, &catalogs)
            .into_iter()
            .filter(|v| v.kind == ClearanceKind::ObjectClearance)
            .collect()
    }

    #[test]
    fn curved_track_uses_nem103_widening_of_its_car_group() {
        // Group C: E = 13.8 (extrapolated) -> 24 + 13.8 = 37.8 mm
        let v = curve_with_pillar(34.0, Some("C"));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!((v[0].required_mm - 37.8).abs() < 1e-6, "{v:?}");
        assert!(v[0].label.starts_with("NEM 102/103 (C): pillar"), "{}", v[0].label);
        // Default A: the same pillar is fine (24 + 7.8 = 31.8), a closer one is not
        assert!(curve_with_pillar(34.0, None).is_empty());
        let v = curve_with_pillar(28.0, None);
        assert!((v[0].required_mm - 31.8).abs() < 1e-6 && v[0].label.starts_with("NEM 102/103 (A)"), "{v:?}");
    }

    #[test]
    fn nem112_track_distances_per_car_group() {
        use super::analysis::{nem112_curve, nem112_straight};
        use CarGroup::*;
        assert_eq!(nem112_straight(16.5), 46.0);
        assert_eq!(nem112_straight(9.0), 25.0);
        assert!((nem112_curve(16.5, 360.0, A) - 54.6).abs() < 1e-9); // 350: 55, 400: 53
        assert!((nem112_curve(16.5, 437.5, A) - 51.5).abs() < 1e-9); // 400: 53, 450: 51
        assert_eq!((nem112_curve(16.5, 600.0, A), nem112_curve(16.5, 600.0, B), nem112_curve(16.5, 600.0, C)), (48.0, 52.0, 55.0));
        assert_eq!(nem112_curve(16.5, 1200.0, C), 46.0);
        assert!((nem112_curve(16.5, 360.0, C) - 64.6).abs() < 1e-9); // extrapolated: 450: 61, 500: 59
        assert_eq!(nem112_curve(32.0, 700.0, A), 110.0); // 0
    }

    /// Two parallel H0 straights along x; `dy` apart (0 = crossing at right angles), the second
    /// `dz` higher (track base).
    fn two_tracks(dy: f64, dz: f64, upper_bridge: bool, lower_catenary: bool) -> Vec<ClearanceViolation> {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let mut lower = create_piece("lower".into(), e24188, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        lower.elevation = Some(Elevation { start: 0.0, end: 0.0 });
        lower.has_catenary = Some(lower_catenary);
        let mut upper = if dy == 0.0 {
            create_piece("upper".into(), e24188, Transform { x: 94.0, y: -94.0, rotation: 90.0 }, None)
        } else {
            create_piece("upper".into(), e24188, Transform { x: 0.0, y: dy, rotation: 0.0 }, None)
        };
        upper.elevation = Some(Elevation { start: dz, end: dz });
        upper.has_bridge = Some(upper_bridge);
        layout.pieces = vec![lower, upper];
        check_nem_clearances(&layout, &catalogs)
    }

    #[test]
    fn track_over_track_uses_nem102_clear_height() {
        // Bridge 80 mm above: clear = 80 - 9.6 (rail top) - 15 (girder) = 55.4 < HL4 59
        let v = two_tracks(0.0, 80.0, true, false);
        assert!(v.iter().any(|x| x.kind == ClearanceKind::VerticalHeadroom && (x.required_mm - 59.0).abs() < 1e-9 && (x.actual_mm - 55.4).abs() < 0.01), "{v:?}");
        assert!(v.iter().any(|x| x.label == "NEM 102: Höhe 55<59mm"), "{v:?}");
        assert!(two_tracks(0.0, 85.0, true, false).iter().all(|x| x.kind != ClearanceKind::VerticalHeadroom));
        // With catenary below: HL5 65 + 13 catenary construction height = 78
        assert!(two_tracks(0.0, 85.0, true, true).iter().any(|x| x.kind == ClearanceKind::VerticalHeadroom && (x.required_mm - 78.0).abs() < 1e-9));
        assert!(two_tracks(0.0, 105.0, true, true).iter().all(|x| x.kind != ClearanceKind::VerticalHeadroom));
        // Raised track without bridge: nothing below it -> 70 mm gives clear 60.4 >= 59
        assert!(two_tracks(0.0, 70.0, false, false).iter().all(|x| x.kind != ClearanceKind::VerticalHeadroom));
    }

    #[test]
    fn upper_track_on_layer_plate_counts_plate_thickness() {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let mut l2 = crate::ui_panels::default_layer();
        l2.id = "upper-layer".into();
        l2.height_mm = Some(80.0);
        l2.wood_plate_mode = Some("table".into());
        l2.wood_plate_thickness_mm = Some(12.0);
        let mut layers = layout.layers.clone().unwrap_or_default();
        layers.push(l2);
        layout.layers = Some(layers);
        let lower = create_piece("lower".into(), e24188, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        let upper = create_piece("upper".into(), e24188, Transform { x: 94.0, y: -94.0, rotation: 90.0 }, Some("upper-layer".into()));
        layout.pieces = vec![lower, upper];
        let v = check_nem_clearances(&layout, &catalogs);
        assert!(v.iter().any(|x| x.kind == ClearanceKind::VerticalHeadroom && (x.actual_mm - 58.4).abs() < 0.01), "{v:?}");
    }

    #[test]
    fn parallel_tracks_use_nem112_distance() {
        let v = two_tracks(45.0, 0.0, false, false);
        assert!(v.iter().any(|x| x.kind == ClearanceKind::HorizontalCurve && x.label == "NEM 112: 45<46mm"), "{v:?}");
        assert!(two_tracks(47.0, 0.0, false, false).is_empty());
    }

    #[test]
    fn track_pair_in_curve_uses_the_longer_car_group_of_both() {
        let catalogs = builtin_catalogs();
        let r1 = find_entry(&catalogs, "24130").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let mut inner = create_piece("inner".into(), r1, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        inner.car_group = Some("A".into());
        // the same R1 curve shifted 70 mm (closest ~62 mm): fine for A (54.6), not for C (64.6)
        let mut outer = create_piece("outer".into(), r1, Transform { x: 0.0, y: -70.0, rotation: 0.0 }, None);
        outer.car_group = Some("C".into());
        layout.pieces = vec![inner.clone(), outer.clone()];
        let v = check_nem_clearances(&layout, &catalogs);
        assert!(v.iter().any(|x| x.kind == ClearanceKind::HorizontalCurve && x.label.starts_with("NEM 112 (C)")), "{v:?}");
        outer.car_group = Some("A".into());
        inner.car_group = Some("A".into());
        layout.pieces = vec![inner, outer];
        let v = check_nem_clearances(&layout, &catalogs);
        assert!(v.iter().all(|x| x.kind != ClearanceKind::HorizontalCurve), "{v:?}");
    }

    /// Lower track on the base layer, upper layer at `upper_h` with a 12 mm table plate and an
    /// underfloor point motor (50 mm high) hanging below that plate right above the lower track.
    fn motor_above_lower_track(upper_h: f64) -> (Layout, Vec<ClearanceViolation>) {
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let mut upper = crate::ui_panels::default_layer();
        upper.id = "upper".into();
        upper.height_mm = Some(upper_h);
        upper.wood_plate_mode = Some("table".into());
        upper.wood_plate_thickness_mm = Some(12.0);
        let mut layers = layout.layers.clone().unwrap_or_default();
        layers.push(upper);
        layout.layers = Some(layers);
        layout.pieces = vec![create_piece("lower".into(), e24188, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None)];
        let mut motor = clearance_model("motor", "underfloor-motor", 94.0, 0.0, 0.0, 70.0, 40.0, 50.0, 0.0);
        motor.layer_id = Some("upper".into());
        motor.elevation = Some(crate::model_tools::underfloor_elevation(&layout, &motor, 0.0));
        layout.models = Some(vec![motor]);
        let v = check_nem_clearances(&layout, &catalogs)
            .into_iter()
            .filter(|v| v.kind == ClearanceKind::ObjectClearance)
            .collect();
        (layout, v)
    }

    #[test]
    fn underfloor_motor_reaching_into_lower_track_profile_is_reported() {
        // upper layer 100 mm: motor spans 38..88 mm, lower profile reaches 9.6 + 59 = 68.6 mm
        let (_, v) = motor_above_lower_track(100.0);
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!(v[0].piece_a, "lower");
        assert_eq!(v[0].piece_b, "motor");
        // upper layer 140 mm: motor bottom at 78 mm is above the profile -> fine
        let (_, v) = motor_above_lower_track(140.0);
        assert!(v.is_empty(), "{v:?}");
    }

    #[test]
    fn underfloor_motor_below_its_own_turnout_is_no_conflict() {
        // track on the upper layer right above the motor: the motor is below that rail top
        let (mut layout, _) = motor_above_lower_track(140.0);
        let catalogs = builtin_catalogs();
        let e24188 = find_entry(&catalogs, "24188").unwrap();
        layout.pieces = vec![create_piece("upper-track".into(), e24188, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("upper".into()))];
        let v: Vec<_> = check_nem_clearances(&layout, &catalogs)
            .into_iter()
            .filter(|v| v.kind == ClearanceKind::ObjectClearance)
            .collect();
        assert!(v.is_empty(), "{v:?}");
    }

    /// Straight piece of any length from (x, y) in direction `angle`.
    fn straight_piece(id: String, catalog: &CatalogEntry, x: f64, y: f64, angle: f64, len: f64) -> TrackPiece {
        let mut p = create_piece(id, catalog, Transform { x, y, rotation: angle }, None);
        let (s, c) = angle.to_radians().sin_cos();
        p.connectors.truncate(2);
        for (i, (d, a)) in [(0.0, angle + 180.0), (len, angle)].into_iter().enumerate() {
            p.connectors[i].x = x + c * d;
            p.connectors[i].y = y + s * d;
            p.connectors[i].angle = norm_angle_deg(a);
        }
        p
    }

    fn track_conflicts(layout: &mut Layout, catalogs: &[Catalog]) -> Vec<ClearanceViolation> {
        update_layout_connections(layout, 0.5, 1.0, 1.0);
        check_nem_clearances(layout, catalogs)
    }

    /// `entry` with `n` straights of `len` mm at every connector.
    fn fan_layout(straight: &CatalogEntry, entry: &CatalogEntry, len: f64, n: usize) -> Layout {
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        let hub = create_piece("hub".into(), entry, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        let conns = hub.connectors.clone();
        layout.pieces = vec![hub];
        for (i, c) in conns.iter().enumerate() {
            let (s, co) = c.angle.to_radians().sin_cos();
            for k in 0..n {
                let d = k as f64 * len;
                layout.pieces.push(straight_piece(format!("c{i}-{k}"), straight, c.x + co * d, c.y + s * d, c.angle, len));
            }
        }
        layout
    }

    #[test]
    fn fan_zone_does_not_depend_on_piece_lengths() {
        // The same turnout followed by 1 x 83102 (83 mm) or by 2 x 83103 (41.5 mm)
        let catalogs = builtin_catalogs();
        let turnout = find_entry(&catalogs, "83322").unwrap();
        for (cat, len, n) in [("83102", 83.0, 1), ("83103", 41.5, 2)] {
            let straight = find_entry(&catalogs, cat).unwrap();
            let v = track_conflicts(&mut fan_layout(straight, turnout, len, n), &catalogs);
            assert!(v.is_empty(), "{n} x {cat}: {v:?}");
        }
    }

    #[test]
    fn diverging_tracks_of_all_turnouts_and_crossings_are_no_conflict() {
        let catalogs = builtin_catalogs();
        let mut checked = 0;
        for (cat, e) in catalogs.iter().filter(|c| c.is_road != Some(true)).flat_map(|c| c.entries.iter().map(move |e| (c, e))) {
            if !(e.kind.contains("turnout") || ["three-way", "crossing", "double-slip", "turntable"].contains(&e.kind.as_str())) {
                continue;
            }
            let locals = local_connectors(e);
            let flattest = locals
                .iter()
                .enumerate()
                .flat_map(|(i, a)| locals[i + 1..].iter().map(move |b| signed_angle_diff(a.angle, b.angle).abs()))
                .fold(90.0, f64::min);
            let Some(straight) = cat.entries.iter().find(|s| s.kind == "straight" && s.gauge == e.gauge && local_connectors(s).len() == 2) else {
                continue;
            };
            // Outlets pointing the same way (curved turnouts, crossovers) are parallel, not diverging
            if flattest < 3.0 {
                continue;
            }
            let g = e.gauge.unwrap_or(16.5);
            for len in [g * 1.3, g * 6.0] {
                // long enough to reach the NEM 112 distance (~4 gauges) at the outlet angle
                let arm = g * (4.0 / flattest.to_radians().sin()).clamp(6.0, 50.0);
                let mut layout = fan_layout(straight, e, len, (arm / len).ceil() as usize);
                let v = track_conflicts(&mut layout, &catalogs);
                assert!(v.is_empty(), "{} {} ({len:.0} mm): {:?}", e.id, e.name, v.iter().map(|x| (&x.piece_a, &x.piece_b, &x.label)).collect::<Vec<_>>());
            }
            checked += 1;
        }
        assert!(checked > 100, "{checked}");
    }

    #[test]
    fn parallel_tracks_behind_a_turnout_are_still_checked() {
        let catalogs = builtin_catalogs();
        let turnout = find_entry(&catalogs, "83322").unwrap();
        let straight = find_entry(&catalogs, "83103").unwrap();
        for len in [20.0, 41.5, 83.0] {
            // The branch turns parallel right behind the turnout, about 25 mm beside the main
            // track (NEM 112 needs 34 mm in TT)
            let mut layout = h0_layout_with_board(2000.0, 1000.0);
            let hub = create_piece("hub".into(), turnout, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
            let (main, branch) = (hub.connectors[1].clone(), hub.connectors[2].clone());
            let mut back = straight_piece("back".into(), straight, branch.x, branch.y, branch.angle, 26.0);
            back.connectors[1].x = branch.x + 100.0 * 15f64.to_radians().sin();
            back.connectors[1].y = branch.y - 100.0 * (1.0 - 15f64.to_radians().cos());
            back.connectors[1].angle = 0.0;
            let (bx, by) = (back.connectors[1].x, back.connectors[1].y);
            layout.pieces = vec![hub, back];
            for k in 0..(400.0 / len) as usize {
                let d = k as f64 * len;
                layout.pieces.push(straight_piece(format!("m{k}"), straight, main.x + d, main.y, 0.0, len));
                layout.pieces.push(straight_piece(format!("b{k}"), straight, bx + d, by, 0.0, len));
            }
            let v = track_conflicts(&mut layout, &catalogs);
            assert!(v.iter().any(|x| x.kind == ClearanceKind::HorizontalCurve && (x.actual_mm - 24.9).abs() < 0.2), "{len}: {v:?}");
        }
    }

    #[test]
    fn short_pieces_of_one_track_are_no_conflict() {
        let catalogs = builtin_catalogs();
        let straight = find_entry(&catalogs, "24188").unwrap();
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        layout.pieces = (0..12).map(|k| straight_piece(format!("s{k}"), straight, k as f64 * 8.0, 0.0, 0.0, 8.0)).collect();
        let v = track_conflicts(&mut layout, &catalogs);
        assert!(v.is_empty(), "{v:?}");
    }

    /// Turnout 83322 with a straight and a flex track (83500) directly at its outlets; the flex
    /// track bends back and then runs parallel to the straight, `spacing` mm beside it.
    fn turnout_with_flex(spacing: f64) -> Vec<ClearanceViolation> {
        let catalogs = builtin_catalogs();
        let piece = |id: &str, cat: &str, x: f64, y: f64, rotation: f64| {
            create_piece(id.into(), find_entry(&catalogs, cat).unwrap(), Transform { x, y, rotation }, None)
        };
        let hub = piece("hub", "83322", 0.0, 0.0, 0.0);
        let (main, branch) = (hub.connectors[1].clone(), hub.connectors[2].clone());
        let straight = straight_piece("straight".into(), find_entry(&catalogs, "83101").unwrap(), main.x, main.y, 0.0, 400.0);
        let (dx, dy) = (380.0, -spacing - branch.y);
        let mut flex = piece("flex", "83500", branch.x, branch.y, dy.atan2(dx).to_degrees());
        flex.custom_chord_dist = Some(dx.hypot(dy));
        flex.custom_offsets = Some(vec![dy * 0.75, dy * 0.5, dy * 0.25]);
        flex.connectors[0] = railbench_core::types::Connector { x: branch.x, y: branch.y, angle: 165.0, connected_to: None };
        flex.connectors[1] = railbench_core::types::Connector { x: branch.x + dx, y: -spacing, angle: 0.0, connected_to: None };
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        layout.pieces = vec![hub, straight, flex];
        let v = track_conflicts(&mut layout, &catalogs);
        assert!(layout.pieces[0].connectors[1..].iter().all(|c| c.connected_to.is_some()), "both tracks at the turnout");
        v
    }

    #[test]
    fn flex_track_running_too_close_right_at_the_turnout_is_reported() {
        let v = turnout_with_flex(31.0);
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!((v[0].piece_a.as_str(), v[0].piece_b.as_str()), ("straight", "flex"));
        assert!(v[0].label.starts_with("NEM 112: 3") && (v[0].actual_mm - 31.0).abs() < 1.0, "{v:?}");
        assert!(turnout_with_flex(43.0).is_empty(), "normal track spacing");
    }

    /// Curved turnout 24671 with one `cat` piece at each outlet.
    fn curved_turnout_with(cat: &str) -> Vec<ClearanceViolation> {
        let catalogs = builtin_catalogs();
        let e = find_entry(&catalogs, cat).unwrap();
        let hub = create_piece("hub".into(), find_entry(&catalogs, "24671").unwrap(), Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
        let mut layout = h0_layout_with_board(2000.0, 1000.0);
        layout.pieces = vec![hub.clone()];
        for (n, c) in hub.connectors[1..].iter().enumerate() {
            // of the two ways to attach a curve, take the one that continues to the left
            let piece = (0..2)
                .map(|i| (i, create_piece(format!("t{n}"), e, snap_transform_for_entry(e, Vec2 { x: c.x, y: c.y }, c.angle, i).unwrap(), None)))
                .min_by(|a, b| {
                    let turn = |p: &(usize, TrackPiece)| signed_angle_diff(c.angle, p.1.connectors[1 - p.0].angle);
                    turn(a).total_cmp(&turn(b))
                })
                .unwrap();
            layout.pieces.push(piece.1);
        }
        track_conflicts(&mut layout, &catalogs)
    }

    #[test]
    fn curved_turnout_may_continue_with_curves_but_not_with_close_parallel_straights() {
        assert!(curved_turnout_with("24130").is_empty(), "both tracks continue as R1");
        // Outlets point the same way, about 39 mm apart
        let v = curved_turnout_with("24188");
        assert_eq!(v.len(), 1, "{v:?}");
        assert!((v[0].actual_mm - 38.75).abs() < 0.5, "{v:?}");
    }

    #[test]
    fn every_branch_of_a_turnout_uses_its_own_radius() {
        // 10 x 10 mm pillar whose edge is `gap` mm from branch `branch` of the turnout at `along`
        // (0..1), on side `side` (+1 = right of the running direction)
        let pillar = |cat: &str, branch: usize, along: f64, side: f64, gap: f64| {
            let catalogs = builtin_catalogs();
            let e = find_entry(&catalogs, cat).unwrap();
            let t = create_piece("t".into(), e, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, None);
            let pts = sample_track_branches_world(&t, Some(e)).swap_remove(branch);
            let k = (((pts.len() - 1) as f64 * along) as usize).clamp(1, pts.len() - 2);
            let dir = (pts[k + 1].y - pts[k - 1].y).atan2(pts[k + 1].x - pts[k - 1].x);
            let off = side * (gap + 5.0);
            let mut layout = h0_layout_with_board(2000.0, 1000.0);
            let (x, y) = (pts[k].x - dir.sin() * off, pts[k].y + dir.cos() * off);
            layout.models = Some(vec![clearance_model("pillar", "industry-building", x, y, dir.to_degrees(), 10.0, 10.0, 40.0, 0.0)]);
            layout.pieces = vec![t];
            check_nem_clearances(&layout, &catalogs)
        };
        let required = |v: Vec<ClearanceViolation>| {
            assert_eq!(v.len(), 1, "exactly one message: {v:?}");
            v[0].required_mm
        };
        // 83363 (curves to the right): main R 631 -> 18 + 1, branch R 310 -> 18 + 4.6
        assert!((required(pillar("83363", 0, 0.8, -1.0, 17.0)) - 19.0).abs() < 1e-6);
        assert!(pillar("83363", 0, 0.8, -1.0, 20.0).is_empty(), "outside the main curve R 631 is enough");
        assert!((required(pillar("83363", 1, 0.8, 1.0, 20.0)) - 22.6).abs() < 1e-6);
        // left part: both branches share the track, the wider one decides, reported once
        assert!((required(pillar("83363", 0, 0.1, -1.0, 17.0)) - 22.6).abs() < 1e-6);
        assert!((required(pillar("83363", 0, 0.1, -1.0, 20.0)) - 22.6).abs() < 1e-6);
        // 83322: the straight branch needs no curve widening
        assert!(pillar("83322", 0, 0.8, 1.0, 19.0).is_empty());
        assert!((required(pillar("83322", 0, 0.8, 1.0, 17.0)) - 18.0).abs() < 1e-6);
    }

    #[test]
    fn one_message_per_conflict_not_per_piece() {
        let catalogs = builtin_catalogs();
        let straight = find_entry(&catalogs, "24188").unwrap();
        let track = |name: &str, y: f64, lens: &[f64]| {
            let mut x = 0.0;
            let mut out = Vec::new();
            for (k, len) in lens.iter().enumerate() {
                out.push(straight_piece(format!("{name}{k}"), straight, x, y, 0.0, *len));
                x += len;
            }
            out
        };
        let check = |tracks: Vec<Vec<TrackPiece>>| {
            let mut layout = h0_layout_with_board(2000.0, 1000.0);
            layout.pieces = tracks.into_iter().flatten().collect();
            track_conflicts(&mut layout, &catalogs)
        };
        // two parallel tracks 40 mm apart, built from different pieces
        let v = check(vec![track("a", 0.0, &[188.0; 3]), track("b", 40.0, &[94.0; 6])]);
        assert_eq!(v.len(), 1, "{v:?}");
        // three tracks = two conflicts
        let v = check(vec![track("a", 0.0, &[188.0; 3]), track("b", 40.0, &[94.0; 6]), track("c", 80.0, &[188.0; 3])]);
        assert_eq!(v.len(), 2, "{v:?}");
        // low bridge: only the height, although the tracks are also close side by side
        let v: Vec<_> = two_tracks(0.0, 30.0, true, false);
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!(v[0].kind, ClearanceKind::VerticalHeadroom);
    }

    #[test]
    fn shortfall_below_half_a_millimetre_counts_as_passed() {
        // side by side: 46 mm required
        assert!(two_tracks(45.6, 0.0, false, false).is_empty(), "0.4 mm short");
        assert_eq!(two_tracks(45.5, 0.0, false, false).len(), 1, "0.5 mm short");
        assert_eq!(two_tracks(45.4, 0.0, false, false).len(), 1, "0.6 mm short");
        // bridge: clear height = dz - 9.6 - 15, 59 mm required
        assert!(two_tracks(0.0, 83.2, true, false).is_empty(), "0.4 mm short");
        assert_eq!(two_tracks(0.0, 83.0, true, false).len(), 1, "0.6 mm short");
        // wall beside the track: 24 mm required
        let wall = |gap: f64| object_check(0.0, false, vec![clearance_model("wall", "town-house", 94.0, gap + 40.0, 0.0, 100.0, 80.0, 120.0, 0.0)]);
        assert!(wall(23.6).is_empty(), "0.4 mm short");
        assert_eq!(wall(23.4).len(), 1, "0.6 mm short");
    }

    #[test]
    fn reachability_heatmap_detects_unreachable_center_on_deep_table() {
        // Shallow table (1000 mm deep, max dist from edge 500 mm) -> 0% out of reach at 800 mm
        let shallow = h0_layout_with_board(2000.0, 1000.0);
        assert!(compute_unreachable_area_pct(&shallow, 800.0) < 0.01);

        // Very deep island table (2400 x 2400 mm, center is 1200 mm from edge) -> > 10% unreachable at 800 mm
        let deep = h0_layout_with_board(2400.0, 2400.0);
        let pct = compute_unreachable_area_pct(&deep, 800.0);
        assert!(pct > 10.0 && pct < 30.0, "unexpected unreachable pct {pct}");
    }
}
