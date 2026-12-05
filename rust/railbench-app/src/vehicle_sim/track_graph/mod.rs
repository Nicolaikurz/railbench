use std::collections::HashMap;

use railbench_core::types::{Catalog, CatalogEntry, Layout, TrackPiece, Vec2};

use crate::catalog::{find_entry, is_road_id};
use crate::export::sample_track_branches_world;
use crate::model_tools::scale_factor_from_h0;

mod cache;
mod walk;

pub(super) use cache::{recompute_vehicle_poses_cached, walk_track_graph_cached, TrackWalkCache};
pub(super) use walk::{recompute_vehicle_poses, walk_track_graph_location};

use super::{VehicleDomain, VehicleInstance, VehicleKind, VehicleRenderPose};

const MAX_LINK_DIST_MM: f64 = 6.0;
const MAX_LINK_DZ_MM: f64 = 2.5;
const FALLBACK_DIST_MM: f64 = 5.0;
const FALLBACK_DZ_MM: f64 = 2.0;

#[inline]
fn connector_world_z(piece: &TrackPiece, conn_idx: usize, layer_h: f64) -> f64 {
    layer_h
        + piece
            .elevation
            .map_or(0.0, |el| if conn_idx == 0 { el.start } else { el.end })
}

pub(super) fn norm_deg_360(a: f64) -> f64 {
    ((a % 360.0) + 360.0) % 360.0
}

pub(super) fn shortest_angle_diff_deg(from: f64, to: f64) -> f64 {
    let mut d = norm_deg_360(to) - norm_deg_360(from);
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    d
}

pub fn turntable_slot_angles(entry: Option<&CatalogEntry>) -> Vec<f64> {
    entry
        .and_then(|e| e.local_connectors.as_ref())
        .filter(|lc| !lc.is_empty())
        .map(|lc| lc.iter().map(|c| norm_deg_360(c.angle)).collect())
        .unwrap_or_else(|| (0..30).map(|i| i as f64 * 12.0).collect())
}

pub(super) fn default_transfer_z(entry: Option<&CatalogEntry>) -> f64 {
    let zs = crate::turntables_3d::extract_transfer_track_zs(entry);
    zs[zs.len() / 2] as f64
}

/// Returns active traversable track branches in world space.
/// For turntables and transfer tables, returns the single live animated bridge polyline.
pub(super) fn sample_active_piece_branches(
    piece: &TrackPiece,
    entry: Option<&CatalogEntry>,
    tt_angles: &HashMap<String, f64>,
    tr_offsets: &HashMap<String, f64>,
) -> Vec<Vec<Vec2>> {
    if let Some(e) = entry {
        let to_w = |lx: f64, ly: f64| -> Vec2 {
            let rp = railbench_core::geometry::rotate(Vec2 { x: lx, y: ly }, piece.transform.rotation);
            Vec2 {
                x: piece.transform.x + rp.x,
                y: piece.transform.y + rp.y,
            }
        };
        if e.kind == "turntable" {
            let outer_r = crate::turntables_3d::turntable_outer_radius(piece, entry);
            let ang = tt_angles.get(&piece.id).copied().unwrap_or(0.0).to_radians();
            let (ca, sa) = (ang.cos(), ang.sin());
            return vec![vec![
                to_w(-outer_r * ca, -outer_r * sa),
                to_w(outer_r * ca, outer_r * sa),
            ]];
        }
        if e.kind == "transfer-table" {
            let l = e.length.unwrap_or(360.0);
            let bz = tr_offsets
                .get(&piece.id)
                .copied()
                .unwrap_or_else(|| default_transfer_z(entry));
            return vec![vec![to_w(0.0, bz), to_w(l, bz)]];
        }
        if crate::catalog::is_road_turnaround(e) && piece.connectors.len() == 1 {
            let c0 = &piece.connectors[0];
            let rw = e.road_width.unwrap_or(60.0);
            let stub_len = piece
                .custom_length
                .or(e.length)
                .unwrap_or(90.0)
                .max(rw);
            let r_asphalt = (stub_len * 0.5).max(rw * 0.65);
            let r_c = r_asphalt * 0.36;
            let rad = (c0.angle + 180.0).to_radians();
            let (fx, fy) = (rad.cos(), rad.sin());
            let (nx, ny) = (-fy, fx);
            let pt = |along: f64, side: f64| -> Vec2 {
                Vec2 {
                    x: c0.x + fx * along + nx * side,
                    y: c0.y + fy * along + ny * side,
                }
            };
            let mut loop_pts = Vec::with_capacity(38);
            // Smooth S-entry from c[0] to bottom of turning circle (r_asphalt, +r_c)
            for i in 0..=10 {
                let u = i as f64 / 10.0;
                let s = u * u * (3.0 - 2.0 * u);
                loop_pts.push(pt(u * r_asphalt, r_c * s));
            }
            // 180° circular arc around the turning circle center
            for i in 1..=16 {
                let theta = std::f64::consts::FRAC_PI_2 - (i as f64 / 16.0) * std::f64::consts::PI;
                loop_pts.push(pt(r_asphalt + r_c * theta.cos(), r_c * theta.sin()));
            }
            // Smooth S-exit from top of turning circle (r_asphalt, -r_c) back to c[0]
            for i in 1..=10 {
                let u = i as f64 / 10.0;
                let s = u * u * (3.0 - 2.0 * u);
                loop_pts.push(pt((1.0 - u) * r_asphalt, -r_c * (1.0 - s)));
            }
            return vec![loop_pts];
        }
        if e.is_road == Some(true) {
            let c = &piece.connectors;
            if c.len() == 4 && !is_three_way_piece(piece, entry) {
                if crate::catalog::is_road_roundabout(e) {
                    // Roundabout: all 6 connector pairs curve smoothly around the central island on the asphalt ring
                    let center = Vec2 {
                        x: (c[0].x + c[1].x) * 0.5,
                        y: (c[0].y + c[1].y) * 0.5,
                    };
                    let rw = e.road_width.unwrap_or(60.0);
                    let span = (c[1].x - c[0].x).hypot(c[1].y - c[0].y).max(rw * 2.5);
                    let r_out = span * 0.365;
                    let r_in = (r_out - rw * 0.85).max(rw * 0.42);
                    let r_ring = (r_out + r_in) * 0.5;
                    let sample_rnd = |ca: usize, cb: usize| -> Vec<Vec2> {
                        let a_ang = (c[ca].y - center.y).atan2(c[ca].x - center.x);
                        let b_ang = (c[cb].y - center.y).atan2(c[cb].x - center.x);
                        // Shortest angular sweep (for 180° opposite pairs, sweep -PI via South/East ring)
                        let mut delta = b_ang - a_ang;
                        while delta > std::f64::consts::PI {
                            delta -= std::f64::consts::TAU;
                        }
                        while delta < -std::f64::consts::PI {
                            delta += std::f64::consts::TAU;
                        }
                        if (delta.abs() - std::f64::consts::PI).abs() < 0.05 {
                            delta = -std::f64::consts::PI;
                        }
                        let entry_ring = Vec2 {
                            x: center.x + a_ang.cos() * r_ring,
                            y: center.y + a_ang.sin() * r_ring,
                        };
                        let exit_ring = Vec2 {
                            x: center.x + b_ang.cos() * r_ring,
                            y: center.y + b_ang.sin() * r_ring,
                        };
                        let mut pts = Vec::with_capacity(28);
                        // Approach from c[ca] onto ring
                        for i in 0..4 {
                            let u = i as f64 / 4.0;
                            pts.push(Vec2 {
                                x: c[ca].x + (entry_ring.x - c[ca].x) * u,
                                y: c[ca].y + (entry_ring.y - c[ca].y) * u,
                            });
                        }
                        // Circular arc around the central island
                        let arc_steps = 16usize;
                        for i in 0..=arc_steps {
                            let u = i as f64 / arc_steps as f64;
                            let ang = a_ang + delta * u;
                            pts.push(Vec2 {
                                x: center.x + ang.cos() * r_ring,
                                y: center.y + ang.sin() * r_ring,
                            });
                        }
                        // Exit from ring to c[cb]
                        for i in 1..=4 {
                            let u = i as f64 / 4.0;
                            pts.push(Vec2 {
                                x: exit_ring.x + (c[cb].x - exit_ring.x) * u,
                                y: exit_ring.y + (c[cb].y - exit_ring.y) * u,
                            });
                        }
                        pts
                    };
                    return vec![
                        sample_rnd(0, 1),
                        sample_rnd(2, 3),
                        sample_rnd(0, 2),
                        sample_rnd(0, 3),
                        sample_rnd(1, 2),
                        sample_rnd(1, 3),
                    ];
                }
                // 4-way road crossing: 2 straight paths + 4 smooth curved left/right turns
                use railbench_core::geometry::sample_arc_between_connectors as arc;
                return vec![
                    arc(c[0].x, c[0].y, c[0].angle, c[1].x, c[1].y, c[1].angle, 24),
                    arc(c[2].x, c[2].y, c[2].angle, c[3].x, c[3].y, c[3].angle, 24),
                    arc(c[0].x, c[0].y, c[0].angle, c[2].x, c[2].y, c[2].angle, 24),
                    arc(c[0].x, c[0].y, c[0].angle, c[3].x, c[3].y, c[3].angle, 24),
                    arc(c[1].x, c[1].y, c[1].angle, c[2].x, c[2].y, c[2].angle, 24),
                    arc(c[1].x, c[1].y, c[1].angle, c[3].x, c[3].y, c[3].angle, 24),
                ];
            }
            if c.len() == 3 {
                // 3-way road T/Y-junction: all 3 connector pairs (0-1, 0-2, 1-2) are drivable
                use railbench_core::geometry::sample_arc_between_connectors as arc;
                return vec![
                    arc(c[0].x, c[0].y, c[0].angle, c[1].x, c[1].y, c[1].angle, 24),
                    arc(c[0].x, c[0].y, c[0].angle, c[2].x, c[2].y, c[2].angle, 24),
                    arc(c[1].x, c[1].y, c[1].angle, c[2].x, c[2].y, c[2].angle, 24),
                ];
            }
        }
    }
    sample_track_branches_world(piece, entry)
}

/// Checks if a train can enter a turntable or transfer table via `entry_conn`.
/// Returns `Some((enter_at_start_of_bridge, bridge_len))` if aligned, or `None` if pit is open.
pub(super) fn check_special_entry(
    piece: &TrackPiece,
    entry: Option<&CatalogEntry>,
    entry_conn: usize,
    tt_angles: &HashMap<String, f64>,
    tr_offsets: &HashMap<String, f64>,
) -> Option<(bool, f64)> {
    let e = entry?;
    let c = piece.connectors.get(entry_conn)?;
    let local_c = railbench_core::geometry::rotate(
        Vec2 {
            x: c.x - piece.transform.x,
            y: c.y - piece.transform.y,
        },
        -piece.transform.rotation,
    );

    if e.kind == "turntable" {
        let outer_r = crate::turntables_3d::turntable_outer_radius(piece, entry);
        let bridge_ang = norm_deg_360(tt_angles.get(&piece.id).copied().unwrap_or(0.0));
        let conn_ang = norm_deg_360(local_c.y.atan2(local_c.x).to_degrees());
        if shortest_angle_diff_deg(conn_ang, bridge_ang + 180.0).abs() <= 5.5 {
            return Some((true, outer_r * 2.0));
        }
        if shortest_angle_diff_deg(conn_ang, bridge_ang).abs() <= 5.5 {
            return Some((false, outer_r * 2.0));
        }
        return None;
    }
    if e.kind == "transfer-table" {
        let l = e.length.unwrap_or(360.0);
        let bz = tr_offsets
            .get(&piece.id)
            .copied()
            .unwrap_or_else(|| default_transfer_z(entry));
        if (local_c.y - bz).abs() <= 6.0 {
            return Some((local_c.x < l * 0.5, l));
        }
        return None;
    }
    None
}

/// Finds the rim connector index on a turntable or transfer table matching the bridge exit endpoint.
pub(super) fn find_special_exit_connector(piece: &TrackPiece, exit_pt: Vec2) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (ci, c) in piece.connectors.iter().enumerate() {
        let d = (c.x - exit_pt.x).hypot(c.y - exit_pt.y);
        if d <= 8.0 && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, ci));
        }
    }
    best.map(|(_, ci)| ci)
}

fn layer_height_of(layout: &Layout, piece: &TrackPiece) -> f64 {
    let lid = piece.layer_id.as_deref().unwrap_or("layer-1");
    layout
        .layers
        .as_ref()
        .and_then(|ls| ls.iter().find(|l| l.id == lid))
        .and_then(|l| l.height_mm)
        .unwrap_or(0.0)
}

pub(super) fn polyline_length(pts: &[Vec2]) -> f64 {
    pts.windows(2)
        .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
        .sum()
}

fn sample_polyline_pose(pts: &[Vec2], dist: f64, e0: f64, e1: f64) -> (f64, f64, f64, f64, f64) {
    let total = polyline_length(pts).max(1e-6);
    if pts.is_empty() {
        return (0.0, 0.0, e0, 0.0, total);
    }
    if pts.len() == 1 {
        return (pts[0].x, pts[0].y, e0, 0.0, total);
    }
    let clamped = dist.clamp(0.0, total);
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let dx = w[1].x - w[0].x;
        let dy = w[1].y - w[0].y;
        let seg = dx.hypot(dy);
        if acc + seg >= clamped || seg < 1e-9 {
            let t = if seg > 1e-9 {
                ((clamped - acc) / seg).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let wx = w[0].x + dx * t;
            let wy = w[0].y + dy * t;
            let wz = e0 + (e1 - e0) * (clamped / total);
            let ang = dy.atan2(dx).to_degrees();
            return (wx, wy, wz, ang, total);
        }
        acc += seg;
    }
    let last = pts[pts.len() - 1];
    let prev = pts[pts.len() - 2];
    (
        last.x,
        last.y,
        e1,
        (last.y - prev.y).atan2(last.x - prev.x).to_degrees(),
        total,
    )
}

pub(super) fn find_connected_next(
    layout: &Layout,
    catalogs: &[Catalog],
    piece: &TrackPiece,
    exit_conn: usize,
    domain: VehicleDomain,
) -> Option<(String, usize)> {
    let want_road = domain == VehicleDomain::Road;
    let c = piece.connectors.get(exit_conn)?;
    let cur_lh = layer_height_of(layout, piece);
    let cur_z = connector_world_z(piece, exit_conn, cur_lh);

    let piece_allowed = |p: &TrackPiece| -> bool {
        if is_road_id(catalogs, &p.catalog_id) != want_road {
            return false;
        }
        if want_road
            && find_entry(catalogs, &p.catalog_id)
                .is_some_and(|e| matches!(e.kind.as_str(), "turntable" | "transfer-table"))
        {
            return false;
        }
        true
    };

    if let Some(ref link) = c.connected_to {
        if let Some(next_p) = layout.pieces.iter().find(|p| p.id == link.piece_id) {
            if piece_allowed(next_p) {
                if let Some(oc) = next_p.connectors.get(link.connector_index) {
                    let d = (oc.x - c.x).hypot(oc.y - c.y);
                    let olh = layer_height_of(layout, next_p);
                    let oz = connector_world_z(next_p, link.connector_index, olh);
                    if d <= MAX_LINK_DIST_MM && (oz - cur_z).abs() <= MAX_LINK_DZ_MM {
                        return Some((link.piece_id.clone(), link.connector_index));
                    }
                }
            }
        }
    }
    let mut best: Option<(f64, String, usize)> = None;
    for other in &layout.pieces {
        if other.id == piece.id || !piece_allowed(other) {
            continue;
        }
        let olh = layer_height_of(layout, other);
        for (ci, oc) in other.connectors.iter().enumerate() {
            if oc.connected_to.as_ref().is_some_and(|r| r.piece_id != piece.id) {
                continue;
            }
            let d = (oc.x - c.x).hypot(oc.y - c.y);
            if d >= FALLBACK_DIST_MM {
                continue;
            }
            let dz = (connector_world_z(other, ci, olh) - cur_z).abs();
            if dz > FALLBACK_DZ_MM {
                continue;
            }
            let diff_a = (railbench_core::geometry::norm_angle_deg(oc.angle - c.angle) - 180.0).abs();
            if diff_a > 45.0 {
                continue;
            }
            let score = d + dz * 4.0;
            if best.as_ref().is_none_or(|(bs, _, _)| score < *bs) {
                best = Some((score, other.id.clone(), ci));
            }
        }
    }
    best.map(|(_, pid, ci)| (pid, ci))
}

fn is_three_way_piece(piece: &TrackPiece, entry: Option<&CatalogEntry>) -> bool {
    if entry.is_some_and(|e| e.kind == "three-way") {
        return true;
    }
    if piece.connectors.len() != 4 {
        return false;
    }
    let a0 = piece.connectors[0].angle.to_radians();
    let (v0x, v0y) = (a0.cos(), a0.sin());
    piece.connectors[1..4]
        .iter()
        .filter(|ci| {
            let ai = ci.angle.to_radians();
            v0x * ai.cos() + v0y * ai.sin() < -0.15
        })
        .count()
        == 3
}

pub(super) fn branch_endpoint_connectors(
    piece: &TrackPiece,
    entry: Option<&CatalogEntry>,
    br_idx: usize,
) -> (usize, usize) {
    let is_road = entry.is_some_and(|e| e.is_road == Some(true));
    if is_road && piece.connectors.len() == 4 && !is_three_way_piece(piece, entry) {
        return match br_idx {
            0 => (0, 1),
            1 => (2, 3),
            2 => (0, 2),
            3 => (0, 3),
            4 => (1, 2),
            5 => (1, 3),
            _ => (0, 1),
        };
    }
    if is_road && piece.connectors.len() == 3 {
        return match br_idx {
            0 => (0, 1),
            1 => (0, 2),
            2 => (1, 2),
            _ => (0, 1),
        };
    }
    if entry.is_some_and(|e| e.kind == "double-slip") && piece.connectors.len() >= 4 {
        match br_idx {
            0 => (0, 1),
            1 => (2, 3),
            2 => (0, 3),
            3 => (2, 1),
            _ => (0, 1),
        }
    } else if piece.connectors.len() == 4 && !is_three_way_piece(piece, entry) {
        if br_idx == 0 { (0, 1) } else { (2, 3) }
    } else {
        (0, (br_idx + 1).min(piece.connectors.len().saturating_sub(1)))
    }
}

pub(super) fn resolve_piece_entry(
    piece: &TrackPiece,
    entry: Option<&CatalogEntry>,
    entry_conn: usize,
    turnout_state: usize,
    branch_count: usize,
    hist_branch: Option<usize>,
) -> (usize, bool, Option<usize>) {
    let is_road = entry.is_some_and(|e| e.is_road == Some(true));
    let is_road_intersection = is_road
        && ((piece.connectors.len() == 4 && !is_three_way_piece(piece, entry) && branch_count >= 6)
            || (piece.connectors.len() == 3 && branch_count >= 3));
    if is_road_intersection {
        if let Some(hb) = hist_branch.filter(|&b| b < branch_count) {
            let (s, e) = branch_endpoint_connectors(piece, entry, hb);
            if s == entry_conn {
                return (hb, true, None);
            }
            if e == entry_conn {
                return (hb, false, None);
            }
        }
        let mut all_opts: Vec<(usize, bool, usize)> = Vec::new();
        for b in 0..branch_count {
            let (s, e) = branch_endpoint_connectors(piece, entry, b);
            if s == entry_conn && e != entry_conn {
                all_opts.push((b, true, e));
            } else if e == entry_conn && s != entry_conn {
                all_opts.push((b, false, s));
            }
        }
        let connected: Vec<(usize, bool, usize)> = all_opts
            .iter()
            .copied()
            .filter(|&(_, _, exit_c)| {
                piece
                    .connectors
                    .get(exit_c)
                    .is_some_and(|c| c.connected_to.is_some())
            })
            .collect();
        let pool = if connected.is_empty() { &all_opts } else { &connected };
        if !pool.is_empty() {
            // If `turnout_state` directly names a valid branch in `pool` (e.g. set by route/line_plan), honor it
            if let Some(&(br, at_start, _)) = pool.iter().find(|&&(b, _, _)| b == turnout_state) {
                let cur_pos = pool.iter().position(|&(b, _, _)| b == br).unwrap_or(0);
                let next_br = pool[(cur_pos + 1) % pool.len()].0;
                return (br, at_start, Some(next_br));
            }
            let idx = turnout_state % pool.len();
            let (br, at_start, _) = pool[idx];
            let next_br = pool[(idx + 1) % pool.len()].0;
            return (br, at_start, Some(next_br));
        }
    }
    if entry.is_some_and(|e| e.kind == "double-slip")
        && piece.connectors.len() >= 4
        && branch_count >= 4
    {
        if let Some(hb) = hist_branch.filter(|&b| b < branch_count) {
            let (s, e) = branch_endpoint_connectors(piece, entry, hb);
            if s == entry_conn {
                return (hb, true, None);
            }
            if e == entry_conn {
                return (hb, false, None);
            }
        }
        return match (turnout_state % 2, entry_conn) {
            (0, 0) => (0, true, None),
            (0, 1) => (0, false, None),
            (0, 2) => (1, true, None),
            (0, 3) => (1, false, None),
            (1, 0) => (2, true, None),
            (1, 3) => (2, false, None),
            (1, 2) => (3, true, None),
            (1, 1) => (3, false, None),
            _ => (0, true, None),
        };
    }

    if piece.connectors.len() == 4 && !is_three_way_piece(piece, entry) {
        return match entry_conn {
            0 => (0, true, None),
            1 => (0, false, None),
            2 => (1, true, None),
            3 => (1, false, None),
            _ => (0, true, None),
        };
    }

    if entry_conn == 0 {
        let sw = hist_branch.unwrap_or(turnout_state);
        let br = sw.min(branch_count.saturating_sub(1));
        (br, true, None)
    } else {
        let br = (entry_conn - 1).min(branch_count.saturating_sub(1));
        let auto_st = if branch_count >= 2 { Some(br) } else { None };
        (br, false, auto_st)
    }
}

#[allow(clippy::too_many_arguments)]
fn transition_walk_to_next(
    layout: &Layout,
    catalogs: &[Catalog],
    turnout_states: &HashMap<String, usize>,
    tt_angles: &HashMap<String, f64>,
    tr_offsets: &HashMap<String, f64>,
    path_history: &[(String, usize)],
    next_pid: String,
    entry_conn: usize,
) -> Result<(String, usize, f64, bool), ()> {
    let next_piece = layout.pieces.iter().find(|p| p.id == next_pid);
    let next_entry = next_piece.and_then(|np| find_entry(catalogs, &np.catalog_id));
    let next_special = next_entry
        .is_some_and(|e| matches!(e.kind.as_str(), "turntable" | "transfer-table"));
    if next_special {
        if let Some(np) = next_piece {
            if let Some((at_start, blen)) =
                check_special_entry(np, next_entry, entry_conn, tt_angles, tr_offsets)
            {
                return Ok((
                    next_pid,
                    0,
                    if at_start { 0.0 } else { blen },
                    at_start,
                ));
            }
        }
        return Err(());
    }
    let next_branches = next_piece
        .map(|np| sample_active_piece_branches(np, next_entry, tt_angles, tr_offsets))
        .unwrap_or_default();
    let hist_br = path_history
        .iter()
        .rev()
        .find(|(pid, _)| *pid == next_pid)
        .map(|(_, b)| *b);
    let sw = turnout_states.get(&next_pid).copied().unwrap_or(0);
    let (br, at_start, _) = next_piece
        .map(|np| {
            resolve_piece_entry(
                np,
                next_entry,
                entry_conn,
                sw,
                next_branches.len(),
                hist_br,
            )
        })
        .unwrap_or((0, entry_conn == 0, None));
    let dist = if at_start {
        0.0
    } else {
        next_branches.get(br).map(|b| polyline_length(b)).unwrap_or(0.0)
    };
    Ok((next_pid, br, dist, at_start))
}


/// Returns `(scale_factor_from_h0, gauge_mm)` tailored to the exact track catalog under `piece_id`
/// (falling back to `layout.scale` for roads or untagged tracks) so train wheelsets always match the rails.
pub(super) fn track_scale_and_gauge(
    layout: &Layout,
    catalogs: &[Catalog],
    piece_id: &str,
    domain: VehicleDomain,
) -> (f64, f64) {
    if domain == VehicleDomain::Rail {
        if let Some(piece) = layout.pieces.iter().find(|p| p.id == piece_id) {
            if let Some(g) = find_entry(catalogs, &piece.catalog_id).and_then(|e| e.gauge) {
                if g > 2.0 {
                    return ((g / 16.5).clamp(0.35, 3.0), g);
                }
            }
        }
    }
    let sf = scale_factor_from_h0(&layout.scale).max(0.1);
    (sf, 16.5 * sf)
}

/// Lateral offset (mm) from the street centerline to the center of the right-hand driving lane
/// for road vehicles (`0.0` for rail vehicles).
pub(super) fn road_lane_offset_mm(
    layout: &Layout,
    catalogs: &[Catalog],
    piece_id: &str,
    domain: VehicleDomain,
    sf: f64,
) -> f64 {
    if domain != VehicleDomain::Road {
        return 0.0;
    }
    let road_w = layout
        .pieces
        .iter()
        .find(|p| p.id == piece_id)
        .and_then(|p| find_entry(catalogs, &p.catalog_id))
        .and_then(|e| e.road_width)
        .unwrap_or(60.0 * sf);
    (road_w * 0.25).clamp(4.0 * sf, 32.0 * sf)
}

