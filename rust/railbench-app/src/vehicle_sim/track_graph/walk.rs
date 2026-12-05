use super::*;

/// Walks a signed distance `signed_delta_mm` along the connected track/street graph.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_track_graph(
    layout: &Layout,
    catalogs: &[Catalog],
    turnout_states: &HashMap<String, usize>,
    tt_angles: &HashMap<String, f64>,
    tr_offsets: &HashMap<String, f64>,
    path_history: &[(String, usize)],
    start_piece_id: &str,
    start_branch_idx: usize,
    start_dist_mm: f64,
    signed_delta_mm: f64,
    domain: VehicleDomain,
) -> (f64, f64, f64, f64) {
    let mut cur_pid = start_piece_id.to_string();
    let mut cur_br = start_branch_idx;
    let mut cur_dist = start_dist_mm;
    let mut dir_pos = signed_delta_mm >= 0.0;
    let mut remain = signed_delta_mm.abs();

    for _hop in 0..16 {
        let Some(piece) = layout.pieces.iter().find(|p| p.id == cur_pid) else {
            break;
        };
        if is_road_id(catalogs, &piece.catalog_id) != (domain == VehicleDomain::Road) {
            break;
        }
        let entry = find_entry(catalogs, &piece.catalog_id);
        let is_special = entry
            .is_some_and(|e| matches!(e.kind.as_str(), "turntable" | "transfer-table"));
        let branches = sample_active_piece_branches(piece, entry, tt_angles, tr_offsets);
        if branches.is_empty() {
            break;
        }
        let br_idx = cur_br.min(branches.len() - 1);
        let br = &branches[br_idx];
        let seg_len = polyline_length(br).max(1e-3);
        let lh = layer_height_of(layout, piece);
        let (e0, e1) = piece.elevation.map_or((lh, lh), |el| (lh + el.start, lh + el.end));

        if dir_pos {
            if cur_dist + remain <= seg_len {
                let (wx, wy, wz, ang, _) = sample_polyline_pose(br, cur_dist + remain, e0, e1);
                return (wx, wy, wz, ang);
            }
            remain -= (seg_len - cur_dist).max(0.0);
            let exit_conn = if is_special {
                br.last().copied().and_then(|pt| find_special_exit_connector(piece, pt))
            } else {
                Some(branch_endpoint_connectors(piece, entry, br_idx).1)
            };
            if let Some((next_pid, entry_conn)) = exit_conn
                .and_then(|ec| find_connected_next(layout, catalogs, piece, ec, domain))
            {
                if let Ok((np, nb, nd, nf)) = transition_walk_to_next(
                    layout,
                    catalogs,
                    turnout_states,
                    tt_angles,
                    tr_offsets,
                    path_history,
                    next_pid,
                    entry_conn,
                ) {
                    cur_pid = np;
                    cur_br = nb;
                    cur_dist = nd;
                    dir_pos = nf;
                    continue;
                }
            }
            let (wx, wy, wz, ang, _) = sample_polyline_pose(br, seg_len, e0, e1);
            let rad = ang.to_radians();
            let slope = (e1 - e0) / seg_len;
            return (wx + rad.cos() * remain, wy + rad.sin() * remain, wz + slope * remain, ang);
        } else {
            if cur_dist - remain >= 0.0 {
                let (wx, wy, wz, ang, _) = sample_polyline_pose(br, cur_dist - remain, e0, e1);
                return (wx, wy, wz, ang + 180.0);
            }
            remain -= cur_dist.max(0.0);
            let exit_conn = if is_special {
                br.first().copied().and_then(|pt| find_special_exit_connector(piece, pt))
            } else {
                Some(branch_endpoint_connectors(piece, entry, br_idx).0)
            };
            if let Some((next_pid, entry_conn)) = exit_conn
                .and_then(|ec| find_connected_next(layout, catalogs, piece, ec, domain))
            {
                if let Ok((np, nb, nd, nf)) = transition_walk_to_next(
                    layout,
                    catalogs,
                    turnout_states,
                    tt_angles,
                    tr_offsets,
                    path_history,
                    next_pid,
                    entry_conn,
                ) {
                    cur_pid = np;
                    cur_br = nb;
                    cur_dist = nd;
                    dir_pos = nf;
                    continue;
                }
            }
            let (wx, wy, wz, ang, _) = sample_polyline_pose(br, 0.0, e0, e1);
            let rad = (ang + 180.0).to_radians();
            let slope = (e0 - e1) / seg_len;
            return (
                wx + rad.cos() * remain,
                wy + rad.sin() * remain,
                wz + slope * remain,
                ang + 180.0,
            );
        }
    }
    (0.0, 0.0, 0.0, 0.0)
}

/// Walks `signed_delta_mm` along the connected track graph and returns `(piece_id, branch_idx, dist_mm, travel_dir_pos)`.
#[allow(clippy::too_many_arguments)]
pub(in crate::vehicle_sim) fn walk_track_graph_location(
    layout: &Layout,
    catalogs: &[Catalog],
    turnout_states: &HashMap<String, usize>,
    tt_angles: &HashMap<String, f64>,
    tr_offsets: &HashMap<String, f64>,
    path_history: &[(String, usize)],
    start_piece_id: &str,
    start_branch_idx: usize,
    start_dist_mm: f64,
    signed_delta_mm: f64,
    domain: VehicleDomain,
) -> (String, usize, f64, bool) {
    let mut cur_pid = start_piece_id.to_string();
    let mut cur_br = start_branch_idx;
    let mut cur_dist = start_dist_mm;
    let mut dir_pos = signed_delta_mm >= 0.0;
    let mut remain = signed_delta_mm.abs();

    for _hop in 0..16 {
        let Some(piece) = layout.pieces.iter().find(|p| p.id == cur_pid) else {
            break;
        };
        if is_road_id(catalogs, &piece.catalog_id) != (domain == VehicleDomain::Road) {
            break;
        }
        let entry = find_entry(catalogs, &piece.catalog_id);
        let is_special = entry
            .is_some_and(|e| matches!(e.kind.as_str(), "turntable" | "transfer-table"));
        let branches = sample_active_piece_branches(piece, entry, tt_angles, tr_offsets);
        if branches.is_empty() {
            break;
        }
        let br_idx = cur_br.min(branches.len() - 1);
        let br = &branches[br_idx];
        let seg_len = polyline_length(br).max(1e-3);

        if dir_pos {
            if cur_dist + remain <= seg_len {
                return (cur_pid, br_idx, cur_dist + remain, true);
            }
            remain -= (seg_len - cur_dist).max(0.0);
            let exit_conn = if is_special {
                br.last().copied().and_then(|pt| find_special_exit_connector(piece, pt))
            } else {
                Some(branch_endpoint_connectors(piece, entry, br_idx).1)
            };
            if let Some((next_pid, entry_conn)) = exit_conn
                .and_then(|ec| find_connected_next(layout, catalogs, piece, ec, domain))
            {
                if let Ok((np, nb, nd, nf)) = transition_walk_to_next(
                    layout,
                    catalogs,
                    turnout_states,
                    tt_angles,
                    tr_offsets,
                    path_history,
                    next_pid,
                    entry_conn,
                ) {
                    cur_pid = np;
                    cur_br = nb;
                    cur_dist = nd;
                    dir_pos = nf;
                    continue;
                }
            }
            return (cur_pid, br_idx, seg_len, true);
        } else {
            if cur_dist - remain >= 0.0 {
                return (cur_pid, br_idx, cur_dist - remain, false);
            }
            remain -= cur_dist.max(0.0);
            let exit_conn = if is_special {
                br.first().copied().and_then(|pt| find_special_exit_connector(piece, pt))
            } else {
                Some(branch_endpoint_connectors(piece, entry, br_idx).0)
            };
            if let Some((next_pid, entry_conn)) = exit_conn
                .and_then(|ec| find_connected_next(layout, catalogs, piece, ec, domain))
            {
                if let Ok((np, nb, nd, nf)) = transition_walk_to_next(
                    layout,
                    catalogs,
                    turnout_states,
                    tt_angles,
                    tr_offsets,
                    path_history,
                    next_pid,
                    entry_conn,
                ) {
                    cur_pid = np;
                    cur_br = nb;
                    cur_dist = nd;
                    dir_pos = nf;
                    continue;
                }
            }
            return (cur_pid, br_idx, 0.0, false);
        }
    }
    (cur_pid, cur_br, cur_dist, dir_pos)
}

#[allow(clippy::too_many_arguments)]
fn sample_bogie_car_pose(
    layout: &Layout,
    catalogs: &[Catalog],
    turnout_states: &HashMap<String, usize>,
    tt_angles: &HashMap<String, f64>,
    tr_offsets: &HashMap<String, f64>,
    path_history: &[(String, usize)],
    piece_id: &str,
    branch_idx: usize,
    dist_mm: f64,
    orient_sign: f64,
    center_offset_along_orient: f64,
    bogie_half_span: f64,
    domain: VehicleDomain,
    lane_offset_mm: f64,
) -> (f64, f64, f64, f64, f64) {
    let f_delta = orient_sign * (center_offset_along_orient + bogie_half_span);
    let r_delta = orient_sign * (center_offset_along_orient - bogie_half_span);
    let (fx, fy, fz, _) = walk_track_graph(
        layout,
        catalogs,
        turnout_states,
        tt_angles,
        tr_offsets,
        path_history,
        piece_id,
        branch_idx,
        dist_mm,
        f_delta,
        domain,
    );
    let (rx, ry, rz, _) = walk_track_graph(
        layout,
        catalogs,
        turnout_states,
        tt_angles,
        tr_offsets,
        path_history,
        piece_id,
        branch_idx,
        dist_mm,
        r_delta,
        domain,
    );
    let dx = fx - rx;
    let dy = fy - ry;
    let dz = fz - rz;
    let horiz = dx.hypot(dy).max(1e-6);
    let hdg_rad = dy.atan2(dx);
    let (cx, cy) = if lane_offset_mm.abs() > 1e-6 {
        // Right-hand driving lane in world (x, y) (3D: +X forward, +Y up, +Z=y right)
        (
            (fx + rx) * 0.5 - hdg_rad.sin() * lane_offset_mm,
            (fy + ry) * 0.5 + hdg_rad.cos() * lane_offset_mm,
        )
    } else {
        ((fx + rx) * 0.5, (fy + ry) * 0.5)
    };
    (cx, cy, (fz + rz) * 0.5, hdg_rad.to_degrees(), dz.atan2(horiz))
}

pub(in crate::vehicle_sim) fn recompute_vehicle_poses(
    v: &mut VehicleInstance,
    layout: &Layout,
    catalogs: &[Catalog],
    turnout_states: &HashMap<String, usize>,
    tt_angles: &HashMap<String, f64>,
    tr_offsets: &HashMap<String, f64>,
) {
    let (sf, gauge_mm) = track_scale_and_gauge(layout, catalogs, &v.piece_id, v.domain);
    let lane_offset = super::road_lane_offset_mm(layout, catalogs, &v.piece_id, v.domain, sf);
    let def = v.kind.def();
    let l = def.length_h0_mm * sf;
    let w = def.width_h0_mm * sf;
    let h = def.height_h0_mm * sf;
    let bogie = (def.bogie_half_span_h0_mm * sf).max(4.0);
    let orient_sign = if v.forward { 1.0 } else { -1.0 };

    let (cx, cy, cz, hdg, pitch) = sample_bogie_car_pose(
        layout,
        catalogs,
        turnout_states,
        tt_angles,
        tr_offsets,
        &v.path_history,
        &v.piece_id,
        v.branch_idx,
        v.dist_mm,
        orient_sign,
        0.0,
        bogie,
        v.domain,
        lane_offset,
    );
    v.world_x = cx;
    v.world_y = cy;
    v.world_z = cz;
    v.heading_deg = hdg;
    v.pitch_rad = pitch;
    let travel_sign = if v.velocity_mm_s < -0.5 || (v.velocity_mm_s.abs() <= 0.5 && v.reverse) {
        -1.0
    } else {
        1.0
    };
    v.grade_pct = (pitch.tan() * 100.0 * travel_sign).clamp(-25.0, 25.0);
    let driving_backward = v.velocity_mm_s < -1.0 || (v.velocity_mm_s.abs() <= 1.0 && v.reverse);
    v.mallet_articulation_rad = if v.kind == super::VehicleKind::Br96Mallet {
        let (_, _, _, ahead_ang) = walk_track_graph(
            layout,
            catalogs,
            turnout_states,
            tt_angles,
            tr_offsets,
            &v.path_history,
            &v.piece_id,
            v.branch_idx,
            v.dist_mm,
            orient_sign * 50.0 * sf,
            v.domain,
        );
        shortest_angle_diff_deg(hdg, ahead_ang)
            .to_radians()
            .clamp(-0.32, 0.32) as f32
    } else {
        0.0
    };
    let speed_norm = (v.current_speed_mm_s / (def.max_speed_mm_s * sf).max(1.0)).clamp(0.0, 1.0) as f32;

    let mut poses = Vec::with_capacity(1 + v.coupled_cars.len());
    poses.push(VehicleRenderPose {
        vehicle_id: v.id.clone(),
        label: v.name.clone(),
        kind: v.kind,
        x: cx,
        y: cy,
        z: cz,
        heading_deg: hdg,
        pitch_rad: pitch,
        length_mm: l,
        width_mm: w,
        height_mm: h,
        gauge_mm,
        livery_rgb: v.livery_rgb,
        headlights: v.headlights,
        driving_backward,
        throttle_pct: v.throttle * 100.0,
        wheel_angle: v.wheel_angle,
        pantograph_up: v.pantograph_up,
        steam_on: v.steam_on,
        steam_time: v.steam_time,
        speed_norm,
        mallet_articulation_rad: v.mallet_articulation_rad,
    });

    let coupler_gap = (3.5 + 1.4 * v.coupler_strain as f64).clamp(1.8, 6.5) * sf;
    let mut trail_offset = l * 0.5 + coupler_gap;
    for &wk in &v.coupled_cars {
        let wdef = wk.def();
        let wl = wdef.length_h0_mm * sf;
        let ww = wdef.width_h0_mm * sf;
        let wh = wdef.height_h0_mm * sf;
        let wbogie = (wdef.bogie_half_span_h0_mm * sf).max(4.0);
        let center_trail = trail_offset + wl * 0.5;
        let (wx, wy, wz, whdg, wpitch) = sample_bogie_car_pose(
            layout,
            catalogs,
            turnout_states,
            tt_angles,
            tr_offsets,
            &v.path_history,
            &v.piece_id,
            v.branch_idx,
            v.dist_mm,
            orient_sign,
            -center_trail,
            wbogie,
            v.domain,
            lane_offset,
        );
        poses.push(VehicleRenderPose {
            vehicle_id: v.id.clone(),
            label: String::new(),
            kind: wk,
            x: wx,
            y: wy,
            z: wz,
            heading_deg: whdg,
            pitch_rad: wpitch,
            length_mm: wl,
            width_mm: ww,
            height_mm: wh,
            gauge_mm,
            livery_rgb: wdef.default_rgb,
            headlights: v.headlights,
            driving_backward,
            throttle_pct: 0.0,
            wheel_angle: 0.0,
            pantograph_up: false,
            steam_on: false,
            steam_time: 0.0,
            speed_norm: 0.0,
            mallet_articulation_rad: 0.0,
        });
        trail_offset += wl + coupler_gap;
    }
    v.cached_poses = poses;
}

