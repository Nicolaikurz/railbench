use std::collections::{HashMap, HashSet, VecDeque};

use railbench_core::types::{Catalog, Layout, SignalAspect, TrackPiece, Vec2};

use crate::catalog::{find_entry, is_road_id};
use crate::export::sample_track_branches_world;
use crate::model_tools::scale_factor_from_h0;

pub use super::level_crossings_render::{
    draw_level_crossings_2d, push_level_crossing_lights_3d, push_level_crossings_static_3d,
};
use super::signals::{signal_position_mm, signal_protects_direction};
use super::track_graph::{branch_endpoint_connectors, find_connected_next, polyline_length, TrackWalkCache};
use super::{VehicleDomain, VehicleInstance, RAIL_TOP_Y_MM, ROAD_TOP_Y_MM};

/// One railway track crossed by a `LevelCrossing` (a multi-track crossing holds 2+ entries).
#[derive(Debug, Clone)]
pub struct CrossingRailTrack {
    pub rail_piece_id: String,
    pub rail_branch_idx: usize,
    pub rail_dist_mm: f64,
    pub rail_angle_rad: f64,
    pub x: f64,
    pub y: f64,
    pub gauge_mm: f64,
}

/// Auto-detected same-height intersection between a street and one or more adjacent railway tracks.
#[derive(Debug, Clone)]
pub struct LevelCrossing {
    pub rail_piece_id: String,
    pub road_piece_id: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rail_angle_rad: f64,
    pub road_angle_rad: f64,
    pub gauge_mm: f64,
    pub road_width_mm: f64,
    pub road_branch_idx: usize,
    pub road_dist_mm: f64,
    pub rail_branch_idx: usize,
    pub rail_dist_mm: f64,
    /// Half-span of the continuous crossing deck along the road centerline (mm).
    pub deck_half_span_mm: f64,
    /// All railway tracks crossed by this unified level crossing (1 for single-track, 2+ for multi-track).
    pub tracks: Vec<CrossingRailTrack>,
    /// All road piece segments (`piece_id`, `branch_idx`, `dist_mm`) spanned by this crossing.
    pub road_hits: Vec<(String, usize, f64)>,
}

struct SampledBranch {
    piece_idx: usize,
    branch_idx: usize,
    pts: Vec<Vec2>,
    cum_dists: Vec<f64>,
    total_len: f64,
    e0: f64,
    e1: f64,
    width_mm: f64,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

fn seg_intersect_2d(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> Option<(f64, f64, Vec2)> {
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
    let eps = 1e-4;
    if (-eps..=1.0 + eps).contains(&t) && (-eps..=1.0 + eps).contains(&u) {
        let tc = t.clamp(0.0, 1.0);
        Some((
            tc,
            u.clamp(0.0, 1.0),
            Vec2 {
                x: a0.x + tc * rx,
                y: a0.y + tc * ry,
            },
        ))
    } else {
        None
    }
}

fn build_cum_dists(pts: &[Vec2]) -> (Vec<f64>, f64) {
    let mut cum = Vec::with_capacity(pts.len());
    let mut acc = 0.0_f64;
    cum.push(0.0);
    for w in pts.windows(2) {
        acc += (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
        cum.push(acc);
    }
    (cum, acc.max(1e-6))
}

fn sample_visible_branches(
    layout: &Layout,
    catalogs: &[Catalog],
) -> (Vec<SampledBranch>, Vec<SampledBranch>) {
    let mut layer_info: HashMap<&str, (f64, bool)> = HashMap::new();
    if let Some(layers) = &layout.layers {
        for l in layers {
            layer_info.insert(l.id.as_str(), (l.height_mm.unwrap_or(0.0), l.visible));
        }
    }

    let mut rails = Vec::new();
    let mut roads = Vec::new();

    for (pi, p) in layout.pieces.iter().enumerate() {
        let lid = p.layer_id.as_deref().unwrap_or("layer-1");
        let (lh, vis) = layer_info.get(lid).copied().unwrap_or((0.0, true));
        if !vis {
            continue;
        }
        let entry = find_entry(catalogs, &p.catalog_id);
        let is_road = is_road_id(catalogs, &p.catalog_id);
        let kind = entry.map(|e| e.kind.as_str()).unwrap_or("");
        if !is_road && matches!(kind, "turntable" | "transfer-table") {
            continue;
        }
        let e0 = lh + p.elevation.map_or(0.0, |e| e.start);
        let e1 = lh + p.elevation.map_or(0.0, |e| e.end);
        let width_mm = if is_road {
            entry.and_then(|e| e.road_width).unwrap_or(60.0)
        } else {
            entry.and_then(|e| e.gauge).unwrap_or(16.5)
        };

        for (bi, pts) in sample_track_branches_world(p, entry).into_iter().enumerate() {
            if pts.len() < 2 {
                continue;
            }
            let (mut min_x, mut max_x, mut min_y, mut max_y) =
                (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            for pt in &pts {
                min_x = min_x.min(pt.x);
                max_x = max_x.max(pt.x);
                min_y = min_y.min(pt.y);
                max_y = max_y.max(pt.y);
            }
            let (cum_dists, total_len) = build_cum_dists(&pts);
            let sb = SampledBranch {
                piece_idx: pi,
                branch_idx: bi,
                pts,
                cum_dists,
                total_len,
                e0,
                e1,
                width_mm,
                min_x,
                max_x,
                min_y,
                max_y,
            };
            if is_road {
                roads.push(sb);
            } else {
                rails.push(sb);
            }
        }
    }
    (rails, roads)
}

struct RawCrossingHit {
    rail_piece_id: String,
    road_piece_id: String,
    x: f64,
    y: f64,
    z: f64,
    rail_angle_rad: f64,
    road_angle_rad: f64,
    gauge_mm: f64,
    road_width_mm: f64,
    road_branch_idx: usize,
    road_dist_mm: f64,
    rail_branch_idx: usize,
    rail_dist_mm: f64,
}

fn hits_share_crossing_corridor(a: &RawCrossingHit, b: &RawCrossingHit) -> bool {
    if (a.z - b.z).abs() > 12.0 {
        return false;
    }
    if (a.road_angle_rad - b.road_angle_rad).sin().abs() > 0.35 {
        return false;
    }
    let (rc, rs) = (a.road_angle_rad.cos(), a.road_angle_rad.sin());
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let along = (dx * rc + dy * rs).abs();
    let lat = (-dx * rs + dy * rc).abs();
    let max_lat = a.road_width_mm.max(b.road_width_mm) * 0.75;
    let max_along = (a.gauge_mm.max(b.gauge_mm) * 8.5).clamp(65.0, 260.0);
    lat <= max_lat && along <= max_along
}

/// Detects all same-height intersections between visible railway tracks and streets,
/// grouping multiple adjacent tracks crossed by the same street into one unified `LevelCrossing`.
pub fn detect_level_crossings(layout: &Layout, catalogs: &[Catalog]) -> Vec<LevelCrossing> {
    let (rails, roads) = sample_visible_branches(layout, catalogs);
    if rails.is_empty() || roads.is_empty() {
        return Vec::new();
    }

    let mut raw: Vec<RawCrossingHit> = Vec::new();
    for rail in &rails {
        let rp = &layout.pieces[rail.piece_idx];
        for road in &roads {
            if rail.max_x < road.min_x - 2.0
                || rail.min_x > road.max_x + 2.0
                || rail.max_y < road.min_y - 2.0
                || rail.min_y > road.max_y + 2.0
            {
                continue;
            }
            let sp = &layout.pieces[road.piece_idx];
            for (ri, rw) in rail.pts.windows(2).enumerate() {
                for (si, sw) in road.pts.windows(2).enumerate() {
                    let Some((t, u, pt)) = seg_intersect_2d(rw[0], rw[1], sw[0], sw[1]) else {
                        continue;
                    };
                    let rail_seg_len = (rw[1].x - rw[0].x).hypot(rw[1].y - rw[0].y);
                    let road_seg_len = (sw[1].x - sw[0].x).hypot(sw[1].y - sw[0].y);
                    let rail_dist = rail.cum_dists[ri] + t * rail_seg_len;
                    let road_dist = road.cum_dists[si] + u * road_seg_len;
                    let z_rail = rail.e0 + (rail.e1 - rail.e0) * (rail_dist / rail.total_len).clamp(0.0, 1.0);
                    let z_road = road.e0 + (road.e1 - road.e0) * (road_dist / road.total_len).clamp(0.0, 1.0);
                    if (z_rail - z_road).abs() > 6.0 {
                        continue;
                    }
                    let dup = raw.iter().any(|c| {
                        c.rail_piece_id == rp.id
                            && c.road_piece_id == sp.id
                            && (c.x - pt.x).hypot(c.y - pt.y) < 12.0
                    });
                    if dup {
                        continue;
                    }
                    raw.push(RawCrossingHit {
                        rail_piece_id: rp.id.clone(),
                        road_piece_id: sp.id.clone(),
                        x: pt.x,
                        y: pt.y,
                        z: (z_rail + z_road) * 0.5,
                        rail_angle_rad: (rw[1].y - rw[0].y).atan2(rw[1].x - rw[0].x),
                        road_angle_rad: (sw[1].y - sw[0].y).atan2(sw[1].x - sw[0].x),
                        gauge_mm: rail.width_mm,
                        road_width_mm: road.width_mm,
                        road_branch_idx: road.branch_idx,
                        road_dist_mm: road_dist,
                        rail_branch_idx: rail.branch_idx,
                        rail_dist_mm: rail_dist,
                    });
                }
            }
        }
    }

    // Group adjacent hits along the same road corridor into unified multi-track crossings
    let n = raw.len();
    let mut visited = vec![false; n];
    let mut crossings = Vec::new();

    for i in 0..n {
        if visited[i] {
            continue;
        }
        visited[i] = true;
        let mut cluster = vec![i];
        let mut head = 0;
        while head < cluster.len() {
            let cur = cluster[head];
            head += 1;
            for j in 0..n {
                if !visited[j] && hits_share_crossing_corridor(&raw[cur], &raw[j]) {
                    visited[j] = true;
                    cluster.push(j);
                }
            }
        }

        let r0 = &raw[cluster[0]];
        let road_angle_rad = r0.road_angle_rad;
        let (rc, rs) = (road_angle_rad.cos(), road_angle_rad.sin());

        let mut min_proj = f64::INFINITY;
        let mut max_proj = f64::NEG_INFINITY;
        let mut sum_lat = 0.0;
        let mut sum_z = 0.0;
        let mut max_gauge = 0.0_f64;
        let mut max_road_w = 0.0_f64;
        let mut projs = Vec::with_capacity(cluster.len());

        for &idx in &cluster {
            let h = &raw[idx];
            let dx = h.x - r0.x;
            let dy = h.y - r0.y;
            let proj = dx * rc + dy * rs;
            let lat = -dx * rs + dy * rc;
            min_proj = min_proj.min(proj);
            max_proj = max_proj.max(proj);
            sum_lat += lat;
            sum_z += h.z;
            max_gauge = max_gauge.max(h.gauge_mm);
            max_road_w = max_road_w.max(h.road_width_mm);
            projs.push((idx, proj));
        }

        let mid_proj = 0.5 * (min_proj + max_proj);
        let avg_lat = sum_lat / cluster.len() as f64;
        let cx = r0.x + mid_proj * rc - avg_lat * rs;
        let cy = r0.y + mid_proj * rs + avg_lat * rc;
        let cz = sum_z / cluster.len() as f64;
        let deck_half_span_mm = 0.5 * (max_proj - min_proj) + max_gauge * 0.92;

        let primary_idx = projs
            .iter()
            .min_by(|a, b| {
                (a.1 - mid_proj)
                    .abs()
                    .partial_cmp(&(b.1 - mid_proj).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|&(idx, _)| idx)
            .unwrap_or(cluster[0]);
        let primary = &raw[primary_idx];

        let mut tracks: Vec<CrossingRailTrack> = Vec::new();
        let mut road_hits: Vec<(String, usize, f64)> = Vec::new();
        for &idx in &cluster {
            let h = &raw[idx];
            if !tracks
                .iter()
                .any(|t| t.rail_piece_id == h.rail_piece_id && (t.x - h.x).hypot(t.y - h.y) < 4.0)
            {
                tracks.push(CrossingRailTrack {
                    rail_piece_id: h.rail_piece_id.clone(),
                    rail_branch_idx: h.rail_branch_idx,
                    rail_dist_mm: h.rail_dist_mm,
                    rail_angle_rad: h.rail_angle_rad,
                    x: h.x,
                    y: h.y,
                    gauge_mm: h.gauge_mm,
                });
            }
            if !road_hits.iter().any(|(pid, br, d)| {
                pid == &h.road_piece_id && *br == h.road_branch_idx && (d - h.road_dist_mm).abs() < 4.0
            }) {
                road_hits.push((h.road_piece_id.clone(), h.road_branch_idx, h.road_dist_mm));
            }
        }

        crossings.push(LevelCrossing {
            rail_piece_id: primary.rail_piece_id.clone(),
            road_piece_id: primary.road_piece_id.clone(),
            x: cx,
            y: cy,
            z: cz,
            rail_angle_rad: primary.rail_angle_rad,
            road_angle_rad,
            gauge_mm: max_gauge,
            road_width_mm: max_road_w,
            road_branch_idx: primary.road_branch_idx,
            road_dist_mm: primary.road_dist_mm,
            rail_branch_idx: primary.rail_branch_idx,
            rail_dist_mm: primary.rail_dist_mm,
            deck_half_span_mm,
            tracks,
            road_hits,
        });
    }
    crossings
}

fn piece_world_center_z(layout: &Layout, piece: &TrackPiece) -> f64 {
    let lid = piece.layer_id.as_deref().unwrap_or("layer-1");
    let lh = layout
        .layers
        .as_ref()
        .and_then(|ls| ls.iter().find(|l| l.id == lid))
        .and_then(|l| l.height_mm)
        .unwrap_or(0.0);
    lh + piece
        .elevation
        .map_or(0.0, |e| (e.start + e.end) * 0.5)
}

fn any_rail_pose_on_piece(
    piece: &TrackPiece,
    entry: Option<&railbench_core::types::CatalogEntry>,
    vehicles: &[VehicleInstance],
) -> bool {
    if vehicles
        .iter()
        .any(|v| v.domain == VehicleDomain::Rail && v.piece_id == piece.id)
    {
        return true;
    }
    let branches = sample_track_branches_world(piece, entry);
    for v in vehicles.iter().filter(|v| v.domain == VehicleDomain::Rail) {
        for pose in &v.cached_poses {
            let near_branch = branches.iter().flatten().any(|pt| {
                (pose.x - pt.x).hypot(pose.y - pt.y) <= pose.length_mm * 0.45 + 16.0
            });
            if near_branch {
                return true;
            }
        }
    }
    false
}

/// Evaluates whether a level crossing must close to road traffic:
/// open only when both (a) no train physically occupies the crossing, and (b) every connected
/// approach track within protective range is free or guarded by a red (`Hp0`) rail signal.
pub fn evaluate_crossing_closed(
    crossing: &LevelCrossing,
    layout: &Layout,
    catalogs: &[Catalog],
    vehicles: &[VehicleInstance],
    signal_states: &HashMap<String, SignalAspect>,
) -> bool {
    let has_rail_veh = vehicles.iter().any(|v| v.domain == VehicleDomain::Rail);
    if !has_rail_veh {
        return false;
    }
    let sf = scale_factor_from_h0(&layout.scale).max(0.1);

    // 1. Direct physical presence on/near any crossed track always closes the crossing
    for v in vehicles.iter().filter(|v| v.domain == VehicleDomain::Rail) {
        if v.cached_poses.is_empty() {
            if (v.world_z - crossing.z).abs() <= 20.0 * sf {
                let reach =
                    v.kind.def().length_h0_mm * sf * 0.5 + crossing.road_width_mm * 0.5 + 18.0 * sf;
                if crossing
                    .tracks
                    .iter()
                    .any(|trk| (v.world_x - trk.x).hypot(v.world_y - trk.y) <= reach)
                {
                    return true;
                }
            }
        } else {
            for pose in &v.cached_poses {
                if (pose.z - crossing.z).abs() > 20.0 * sf {
                    continue;
                }
                let reach = pose.length_mm * 0.5 + crossing.road_width_mm * 0.5 + 18.0 * sf;
                if crossing
                    .tracks
                    .iter()
                    .any(|trk| (pose.x - trk.x).hypot(pose.y - trk.y) <= reach)
                {
                    return true;
                }
            }
        }
    }

    let piece_by_id: HashMap<&str, &TrackPiece> =
        layout.pieces.iter().map(|p| (p.id.as_str(), p)).collect();

    // 2. Check trains on every crossed rail piece itself (unless stopped behind a red signal)
    let mut visited: HashSet<(String, Option<usize>)> = HashSet::new();
    let mut queue: VecDeque<(String, Option<usize>, usize, f64)> = VecDeque::new();
    for trk in &crossing.tracks {
        let Some(&cross_piece) = piece_by_id.get(trk.rail_piece_id.as_str()) else {
            continue;
        };
        let cross_aspect = signal_states
            .get(&cross_piece.id)
            .copied()
            .unwrap_or(SignalAspect::Hp1);
        for v in vehicles
            .iter()
            .filter(|v| v.domain == VehicleDomain::Rail && v.piece_id == cross_piece.id)
        {
            let held_by_red = cross_piece.has_signal == Some(true)
                && cross_aspect == SignalAspect::Hp0
                && v.stopped_at_signal;
            if !held_by_red {
                return true;
            }
        }
        visited.insert((cross_piece.id.clone(), None));
    }

    // 3. BFS outward along connected rail approaches of all crossed tracks up to 3 hops / 480*sf mm
    let max_hops = 3usize;
    let max_dist = 480.0 * sf;
    for trk in &crossing.tracks {
        let Some(&cross_piece) = piece_by_id.get(trk.rail_piece_id.as_str()) else {
            continue;
        };
        for ci in 0..cross_piece.connectors.len() {
            if let Some((nid, nconn)) =
                find_connected_next(layout, catalogs, cross_piece, ci, VehicleDomain::Rail)
            {
                if visited.insert((nid.clone(), Some(nconn))) {
                    queue.push_back((nid, Some(nconn), 1, 0.0));
                }
            }
        }
    }

    while let Some((pid, entry_conn_opt, hop, dist_so_far)) = queue.pop_front() {
        let Some(&piece) = piece_by_id.get(pid.as_str()) else {
            continue;
        };
        let entry = find_entry(catalogs, &piece.catalog_id);
        let seg_len = sample_track_branches_world(piece, entry)
            .into_iter()
            .next()
            .map(|pts| polyline_length(&pts))
            .unwrap_or(180.0);

        // An approaching train heading toward the crossing leaves `piece` via `entry_conn`:
        // entry_conn == 0 => approaching train moves towards connector 0 (move_pos_dist = false)
        // entry_conn >= 1 => approaching train moves towards connector >=1 (move_pos_dist = true)
        let approach_pos_dist = entry_conn_opt.is_none_or(|ec| ec >= 1);
        let aspect = signal_states
            .get(&piece.id)
            .copied()
            .unwrap_or(SignalAspect::Hp1);
        let red_protects_approach = piece.has_signal == Some(true)
            && aspect == SignalAspect::Hp0
            && signal_protects_direction(piece, approach_pos_dist);

        if red_protects_approach {
            let sig_pos = signal_position_mm(piece, seg_len, approach_pos_dist);
            for v in vehicles
                .iter()
                .filter(|v| v.domain == VehicleDomain::Rail && v.piece_id == piece.id)
            {
                if v.stopped_at_signal {
                    continue;
                }
                let past_signal_toward_crossing = if approach_pos_dist {
                    v.dist_mm > sig_pos + 8.0 * sf
                } else {
                    v.dist_mm < sig_pos - 8.0 * sf
                };
                if past_signal_toward_crossing {
                    return true;
                }
            }
            // Red signal shields everything further back on this branch
            continue;
        }

        if any_rail_pose_on_piece(piece, entry, vehicles)
            && (piece_world_center_z(layout, piece) - crossing.z).abs() <= 45.0 * sf
        {
            return true;
        }

        let next_dist = dist_so_far + seg_len;
        if hop >= max_hops || next_dist >= max_dist {
            continue;
        }
        for ci in 0..piece.connectors.len() {
            if Some(ci) == entry_conn_opt {
                continue;
            }
            if let Some((nid, nconn)) =
                find_connected_next(layout, catalogs, piece, ci, VehicleDomain::Rail)
            {
                if visited.insert((nid.clone(), Some(nconn))) {
                    queue.push_back((nid, Some(nconn), hop + 1, next_dist));
                }
            }
        }
    }
    false
}

/// Returns `true` if `v` (a road vehicle) approaches a currently closed level crossing ahead
/// and has not already passed past its stop line onto the railbed.
pub(super) fn check_road_crossing_ahead(
    walk_cache: &mut TrackWalkCache<'_>,
    turnout_states: &HashMap<String, usize>,
    crossings: &[LevelCrossing],
    crossing_closed: &[bool],
    v: &VehicleInstance,
    sf: f64,
) -> bool {
    if v.domain != VehicleDomain::Road || crossings.is_empty() {
        return false;
    }
    if !crossing_closed.iter().any(|&c| c) {
        return false;
    }
    let moving_back = v.velocity_mm_s < -0.5 || (v.velocity_mm_s.abs() <= 0.5 && v.reverse);
    if v.velocity_mm_s.abs() <= 0.5 && v.throttle < 0.01 && !v.stopped_at_signal {
        return false;
    }
    let hyst = if v.stopped_at_signal { 18.0 * sf } else { 0.0 };
    let lookahead =
        (38.0 * sf + v.current_speed_mm_s * 0.48 + hyst).clamp(38.0 * sf, 145.0 * sf);
    let bumper_offset = v.kind.def().length_h0_mm * sf * 0.48;

    let mut cur_id = v.piece_id.clone();
    let mut cur_br = v.branch_idx;
    let mut cur_dist = v.dist_mm;
    let mut move_pos_dist = v.forward ^ moving_back;
    let mut history = v.path_history.clone();

    let advance_one = |wc: &mut TrackWalkCache<'_>,
                       hist: &mut Vec<(String, usize)>,
                       c_idx: usize,
                       c_br: usize,
                       m_pos: &mut bool|
     -> Option<(String, usize, f64)> {
        let (is_special, entry, first_pt, last_pt) = {
            let cached = wc.get_or_sample(c_idx);
            let bi = c_br.min(cached.branches.len().saturating_sub(1));
            (
                cached.is_special,
                cached.entry,
                cached.branches.get(bi).and_then(|b| b.first().copied()),
                cached.branches.get(bi).and_then(|b| b.last().copied()),
            )
        };
        let piece = wc.piece(c_idx);
        let exit_conn = if *m_pos {
            if is_special {
                let _ = (first_pt, last_pt);
                None
            } else {
                Some(branch_endpoint_connectors(piece, entry, c_br).1)
            }
        } else if is_special {
            None
        } else {
            Some(branch_endpoint_connectors(piece, entry, c_br).0)
        }?;
        let (next_idx, entry_conn) = wc.find_connected_next(c_idx, exit_conn, VehicleDomain::Road)?;
        let Ok((_, nbr, _raw_dist, at_start, _)) =
            wc.resolve_transition(turnout_states, hist, next_idx, entry_conn, true)
        else {
            return None;
        };
        let nid = wc.piece(next_idx).id.clone();
        let next_dist = if at_start {
            *m_pos = true;
            0.0
        } else {
            *m_pos = false;
            wc.get_or_sample(next_idx)
                .lengths
                .get(nbr)
                .copied()
                .unwrap_or(0.0)
        };
        hist.push((nid.clone(), nbr));
        Some((nid, nbr, next_dist))
    };

    // Advance from vehicle center to front bumper
    let mut init_step = bumper_offset;
    for _ in 0..4 {
        if init_step <= 0.0 {
            break;
        }
        let Some(cur_idx) = walk_cache.piece_idx(&cur_id) else {
            return false;
        };
        let seg_len = {
            let cached = walk_cache.get_or_sample(cur_idx);
            if cached.branches.is_empty() {
                return false;
            }
            let bi = cur_br.min(cached.branches.len() - 1);
            cached.lengths[bi].max(1.0)
        };
        let dist_to_end = if move_pos_dist {
            (seg_len - cur_dist).max(0.0)
        } else {
            cur_dist.max(0.0)
        };
        if init_step <= dist_to_end {
            cur_dist = if move_pos_dist {
                cur_dist + init_step
            } else {
                cur_dist - init_step
            };
            break;
        }
        init_step -= dist_to_end;
        let Some((nid, nbr, ndist)) = advance_one(
            walk_cache,
            &mut history,
            cur_idx,
            cur_br,
            &mut move_pos_dist,
        ) else {
            return false;
        };
        cur_id = nid;
        cur_br = nbr;
        cur_dist = ndist;
    }

    let mut scanned = 0.0_f64;
    for hop in 0..8 {
        let Some(cur_idx) = walk_cache.piece_idx(&cur_id) else {
            break;
        };
        let seg_len = {
            let cached = walk_cache.get_or_sample(cur_idx);
            if cached.branches.is_empty() {
                break;
            }
            let bi = cur_br.min(cached.branches.len() - 1);
            cached.lengths[bi].max(1.0)
        };
        for (ci, cr) in crossings.iter().enumerate() {
            if !crossing_closed.get(ci).copied().unwrap_or(false) {
                continue;
            }
            let clear_half = cr.gauge_mm * 0.95 + 14.0 * sf;
            for (rpid, rbr, rdist) in &cr.road_hits {
                if rpid != &cur_id || *rbr != cur_br {
                    continue;
                }
                let d_center = if hop == 0 {
                    if move_pos_dist {
                        rdist - cur_dist
                    } else {
                        cur_dist - rdist
                    }
                } else if move_pos_dist {
                    scanned + rdist
                } else {
                    scanned + (seg_len - rdist)
                };
                let dist_to_stop = d_center - clear_half;
                if dist_to_stop >= -clear_half * 0.65 && dist_to_stop <= lookahead {
                    return true;
                }
            }
        }
        let rem_here = if move_pos_dist {
            (seg_len - cur_dist).max(0.0)
        } else {
            cur_dist.max(0.0)
        };
        scanned += rem_here;
        if scanned >= lookahead {
            break;
        }
        let Some((nid, nbr, ndist)) = advance_one(
            walk_cache,
            &mut history,
            cur_idx,
            cur_br,
            &mut move_pos_dist,
        ) else {
            break;
        };
        cur_id = nid;
        cur_br = nbr;
        cur_dist = ndist;
    }
    false
}

/// Shared ramp span geometry along the road axis for a level crossing:
/// `(x_inner, ramp_len, x_outer, stop_x)` in world mm.
pub(super) fn crossing_ramp_spans(c: &LevelCrossing) -> (f64, f64, f64, f64) {
    let x_inner = c.deck_half_span_mm.max(c.gauge_mm * 0.92);
    let ramp_len = (c.gauge_mm * 2.15).clamp(24.0, 50.0);
    let x_outer = x_inner + ramp_len;
    let stop_x = x_outer + 3.0;
    (x_inner, ramp_len, x_outer, stop_x)
}

/// Evaluates the smooth S-curve `(extra_y_mm, extra_pitch_rad)` for a road vehicle driving
/// up the level-crossing approach ramp, across the rail-height deck, and back down.
pub fn level_crossing_road_surface_offset(
    x: f64,
    y: f64,
    z: f64,
    heading_rad: f64,
    crossings: &[LevelCrossing],
) -> (f64, f64) {
    let h_max = (RAIL_TOP_Y_MM - 0.3) - ROAD_TOP_Y_MM;
    let mut best_y = 0.0_f64;
    let mut best_pitch = 0.0_f64;
    for c in crossings {
        if (z - c.z).abs() > 12.0 {
            continue;
        }
        let (x_inner, ramp_len, x_outer, _) = crossing_ramp_spans(c);
        let (rc, rs) = (c.road_angle_rad.cos(), c.road_angle_rad.sin());
        let dx = x - c.x;
        let dy = y - c.y;
        let along = dx * rc + dy * rs;
        let lat = -dx * rs + dy * rc;
        if lat.abs() > c.road_width_mm * 0.75 || along.abs() >= x_outer {
            continue;
        }
        let (ey, dy_dalong) = if along.abs() <= x_inner {
            (h_max, 0.0)
        } else {
            let u = ((along.abs() - x_inner) / ramp_len).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            let ds_du = 6.0 * u * (1.0 - u);
            let ey = h_max * (1.0 - s);
            let dy_dalong = -along.signum() * h_max * ds_du / ramp_len;
            (ey, dy_dalong)
        };
        if ey > best_y {
            best_y = ey;
            let dir_dot = heading_rad.cos() * rc + heading_rad.sin() * rs;
            best_pitch = (dy_dalong * dir_dot).atan();
        }
    }
    (best_y, best_pitch)
}

