use super::*;

pub(in crate::vehicle_sim) struct CachedPieceTrack<'a> {
    pub(in crate::vehicle_sim) entry: Option<&'a CatalogEntry>,
    pub(in crate::vehicle_sim) is_special: bool,
    pub(in crate::vehicle_sim) branches: Vec<Vec<Vec2>>,
    pub(in crate::vehicle_sim) lengths: Vec<f64>,
    pub(in crate::vehicle_sim) layer_h: f64,
    pub(in crate::vehicle_sim) is_road: bool,
}

/// Per-step spatial/polyline cache so vehicle physics, collision lookahead probes,
/// and coupled-consist bogie walks share sampled track geometry in O(1).
pub(in crate::vehicle_sim) struct TrackWalkCache<'a> {
    layout: &'a Layout,
    catalogs: &'a [Catalog],
    tt_angles: &'a HashMap<String, f64>,
    tr_offsets: &'a HashMap<String, f64>,
    piece_by_id: HashMap<&'a str, usize>,
    layer_heights: HashMap<&'a str, f64>,
    piece_cache: HashMap<usize, CachedPieceTrack<'a>>,
}

impl<'a> TrackWalkCache<'a> {
    pub(in crate::vehicle_sim) fn new(
        layout: &'a Layout,
        catalogs: &'a [Catalog],
        tt_angles: &'a HashMap<String, f64>,
        tr_offsets: &'a HashMap<String, f64>,
    ) -> Self {
        let mut piece_by_id = HashMap::with_capacity(layout.pieces.len());
        for (i, p) in layout.pieces.iter().enumerate() {
            piece_by_id.entry(p.id.as_str()).or_insert(i);
        }
        let mut layer_heights = HashMap::new();
        if let Some(layers) = &layout.layers {
            layer_heights.reserve(layers.len());
            for l in layers {
                if let Some(h) = l.height_mm {
                    layer_heights.insert(l.id.as_str(), h);
                }
            }
        }
        Self {
            layout,
            catalogs,
            tt_angles,
            tr_offsets,
            piece_by_id,
            layer_heights,
            piece_cache: HashMap::with_capacity(32),
        }
    }

    #[inline]
    pub(in crate::vehicle_sim) fn piece_idx(&self, pid: &str) -> Option<usize> {
        self.piece_by_id.get(pid).copied()
    }

    #[inline]
    pub(in crate::vehicle_sim) fn piece(&self, idx: usize) -> &'a TrackPiece {
        &self.layout.pieces[idx]
    }

    pub(in crate::vehicle_sim) fn get_or_sample(&mut self, idx: usize) -> &CachedPieceTrack<'a> {
        if !self.piece_cache.contains_key(&idx) {
            let piece = &self.layout.pieces[idx];
            let entry = find_entry(self.catalogs, &piece.catalog_id);
            let is_special = entry
                .is_some_and(|e| matches!(e.kind.as_str(), "turntable" | "transfer-table"));
            let branches =
                sample_active_piece_branches(piece, entry, self.tt_angles, self.tr_offsets);
            let lengths = branches.iter().map(|b| polyline_length(b)).collect();
            let lid = piece.layer_id.as_deref().unwrap_or("layer-1");
            let layer_h = self.layer_heights.get(lid).copied().unwrap_or(0.0);
            let is_road = is_road_id(self.catalogs, &piece.catalog_id);
            self.piece_cache.insert(
                idx,
                CachedPieceTrack {
                    entry,
                    is_special,
                    branches,
                    lengths,
                    layer_h,
                    is_road,
                },
            );
        }
        &self.piece_cache[&idx]
    }

    pub(in crate::vehicle_sim) fn find_connected_next(
        &mut self,
        piece_idx: usize,
        exit_conn: usize,
        domain: VehicleDomain,
    ) -> Option<(usize, usize)> {
        let want_road = domain == VehicleDomain::Road;
        let cur_lh = self.get_or_sample(piece_idx).layer_h;
        let cur_piece = &self.layout.pieces[piece_idx];
        let cur_pid = cur_piece.id.as_str();
        let c = cur_piece.connectors.get(exit_conn)?;
        let cur_z = connector_world_z(cur_piece, exit_conn, cur_lh);
        let cur_ang = c.angle;
        let (cx, cy) = (c.x, c.y);

        if let Some(ref link) = c.connected_to {
            if let Some(next_idx) = self.piece_idx(&link.piece_id) {
                let (valid_domain, olh) = {
                    let cached = self.get_or_sample(next_idx);
                    (
                        cached.is_road == want_road && !(want_road && cached.is_special),
                        cached.layer_h,
                    )
                };
                if valid_domain {
                    let other = &self.layout.pieces[next_idx];
                    if let Some(oc) = other.connectors.get(link.connector_index) {
                        let d = (oc.x - cx).hypot(oc.y - cy);
                        let oz = connector_world_z(other, link.connector_index, olh);
                        if d <= MAX_LINK_DIST_MM && (oz - cur_z).abs() <= MAX_LINK_DZ_MM {
                            return Some((next_idx, link.connector_index));
                        }
                    }
                }
            }
        }
        let mut best: Option<(f64, usize, usize)> = None;
        for (oi, _other) in self.layout.pieces.iter().enumerate() {
            if oi == piece_idx {
                continue;
            }
            let (valid_domain, olh) = {
                let cached = self.get_or_sample(oi);
                (
                    cached.is_road == want_road && !(want_road && cached.is_special),
                    cached.layer_h,
                )
            };
            if !valid_domain {
                continue;
            }
            let other = &self.layout.pieces[oi];
            for (ci, oc) in other.connectors.iter().enumerate() {
                if oc.connected_to.as_ref().is_some_and(|r| r.piece_id != cur_pid) {
                    continue;
                }
                let d = (oc.x - cx).hypot(oc.y - cy);
                if d >= FALLBACK_DIST_MM {
                    continue;
                }
                let dz = (connector_world_z(other, ci, olh) - cur_z).abs();
                if dz > FALLBACK_DZ_MM {
                    continue;
                }
                let diff_a = (railbench_core::geometry::norm_angle_deg(oc.angle - cur_ang) - 180.0).abs();
                if diff_a > 45.0 {
                    continue;
                }
                let score = d + dz * 4.0;
                if best.as_ref().is_none_or(|(bs, _, _)| score < *bs) {
                    best = Some((score, oi, ci));
                }
            }
        }
        best.map(|(_, ni, ci)| (ni, ci))
    }

    pub(in crate::vehicle_sim) fn track_scale_and_gauge(&mut self, piece_id: &str, domain: VehicleDomain) -> (f64, f64) {
        if domain == VehicleDomain::Rail {
            if let Some(idx) = self.piece_idx(piece_id) {
                let cached = self.get_or_sample(idx);
                if let Some(g) = cached.entry.and_then(|e| e.gauge) {
                    if g > 2.0 {
                        return ((g / 16.5).clamp(0.35, 3.0), g);
                    }
                }
            }
        }
        let sf = scale_factor_from_h0(&self.layout.scale).max(0.1);
        (sf, 16.5 * sf)
    }

    pub(in crate::vehicle_sim) fn resolve_transition(
        &mut self,
        turnout_states: &HashMap<String, usize>,
        path_history: &[(String, usize)],
        next_idx: usize,
        entry_conn: usize,
        use_history: bool,
    ) -> Result<(usize, usize, f64, bool, Option<usize>), ()> {
        let next_piece = &self.layout.pieces[next_idx];
        let next_pid = next_piece.id.as_str();
        let hist_br = if use_history {
            path_history
                .iter()
                .rev()
                .find(|(pid, _)| pid == next_pid)
                .map(|(_, b)| *b)
        } else {
            None
        };
        let sw = turnout_states.get(next_pid).copied().unwrap_or(0);
        let (is_special, entry, br_count, br_len_fn_data) = {
            let cached = self.get_or_sample(next_idx);
            (cached.is_special, cached.entry, cached.branches.len(), cached.lengths.clone())
        };
        if is_special {
            if let Some((at_start, blen)) = check_special_entry(
                next_piece,
                entry,
                entry_conn,
                self.tt_angles,
                self.tr_offsets,
            ) {
                return Ok((
                    next_idx,
                    0,
                    if at_start { 0.0 } else { blen },
                    at_start,
                    None,
                ));
            }
            return Err(());
        }
        let (br, at_start, auto_st) =
            resolve_piece_entry(next_piece, entry, entry_conn, sw, br_count, hist_br);
        let dist = if at_start {
            0.0
        } else {
            br_len_fn_data.get(br).copied().unwrap_or(0.0)
        };
        Ok((next_idx, br, dist, at_start, auto_st))
    }
}


/// Cached variant of `walk_track_graph` that reuses sampled polylines and O(1) piece lookups.
#[allow(clippy::too_many_arguments)]
pub(in crate::vehicle_sim) fn walk_track_graph_cached(
    cache: &mut TrackWalkCache<'_>,
    turnout_states: &HashMap<String, usize>,
    path_history: &[(String, usize)],
    start_piece_id: &str,
    start_branch_idx: usize,
    start_dist_mm: f64,
    signed_delta_mm: f64,
    domain: VehicleDomain,
) -> (f64, f64, f64, f64) {
    let Some(mut cur_idx) = cache.piece_idx(start_piece_id) else {
        return (0.0, 0.0, 0.0, 0.0);
    };
    let mut cur_br = start_branch_idx;
    let mut cur_dist = start_dist_mm;
    let mut dir_pos = signed_delta_mm >= 0.0;
    let mut remain = signed_delta_mm.abs();

    for _hop in 0..16 {
        let piece = cache.piece(cur_idx);
        let (is_special, entry, br_count, br_idx, seg_len, e0, e1) = {
            let cached = cache.get_or_sample(cur_idx);
            if cached.is_road != (domain == VehicleDomain::Road) || cached.branches.is_empty() {
                break;
            }
            let bi = cur_br.min(cached.branches.len() - 1);
            let sl = cached.lengths[bi].max(1e-3);
            let lh = cached.layer_h;
            let (e0, e1) = piece
                .elevation
                .map_or((lh, lh), |el| (lh + el.start, lh + el.end));
            (cached.is_special, cached.entry, cached.branches.len(), bi, sl, e0, e1)
        };
        let _ = br_count;

        if dir_pos {
            if cur_dist + remain <= seg_len {
                let br = &cache.get_or_sample(cur_idx).branches[br_idx];
                let (wx, wy, wz, ang, _) = sample_polyline_pose(br, cur_dist + remain, e0, e1);
                return (wx, wy, wz, ang);
            }
            remain -= (seg_len - cur_dist).max(0.0);
            let exit_conn = if is_special {
                let last_pt = cache.get_or_sample(cur_idx).branches[br_idx].last().copied();
                last_pt.and_then(|pt| find_special_exit_connector(piece, pt))
            } else {
                Some(branch_endpoint_connectors(piece, entry, br_idx).1)
            };
            if let Some((next_idx, entry_conn)) =
                exit_conn.and_then(|ec| cache.find_connected_next(cur_idx, ec, domain))
            {
                if let Ok((ni, nb, nd, nf, _)) =
                    cache.resolve_transition(turnout_states, path_history, next_idx, entry_conn, true)
                {
                    cur_idx = ni;
                    cur_br = nb;
                    cur_dist = nd;
                    dir_pos = nf;
                    continue;
                }
            }
            let br = &cache.get_or_sample(cur_idx).branches[br_idx];
            let (wx, wy, wz, ang, _) = sample_polyline_pose(br, seg_len, e0, e1);
            let rad = ang.to_radians();
            let slope = (e1 - e0) / seg_len;
            return (wx + rad.cos() * remain, wy + rad.sin() * remain, wz + slope * remain, ang);
        } else {
            if cur_dist - remain >= 0.0 {
                let br = &cache.get_or_sample(cur_idx).branches[br_idx];
                let (wx, wy, wz, ang, _) = sample_polyline_pose(br, cur_dist - remain, e0, e1);
                return (wx, wy, wz, ang + 180.0);
            }
            remain -= cur_dist.max(0.0);
            let exit_conn = if is_special {
                let first_pt = cache.get_or_sample(cur_idx).branches[br_idx].first().copied();
                first_pt.and_then(|pt| find_special_exit_connector(piece, pt))
            } else {
                Some(branch_endpoint_connectors(piece, entry, br_idx).0)
            };
            if let Some((next_idx, entry_conn)) =
                exit_conn.and_then(|ec| cache.find_connected_next(cur_idx, ec, domain))
            {
                if let Ok((ni, nb, nd, nf, _)) =
                    cache.resolve_transition(turnout_states, path_history, next_idx, entry_conn, true)
                {
                    cur_idx = ni;
                    cur_br = nb;
                    cur_dist = nd;
                    dir_pos = nf;
                    continue;
                }
            }
            let br = &cache.get_or_sample(cur_idx).branches[br_idx];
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

#[allow(clippy::too_many_arguments)]
fn sample_bogie_car_pose_cached(
    cache: &mut TrackWalkCache<'_>,
    turnout_states: &HashMap<String, usize>,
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
    let (fx, fy, fz, _) = walk_track_graph_cached(
        cache,
        turnout_states,
        path_history,
        piece_id,
        branch_idx,
        dist_mm,
        f_delta,
        domain,
    );
    let (rx, ry, rz, _) = walk_track_graph_cached(
        cache,
        turnout_states,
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

/// Cached variant of `recompute_vehicle_poses` reusing `TrackWalkCache` across the entire consist.
pub(in crate::vehicle_sim) fn recompute_vehicle_poses_cached(
    v: &mut VehicleInstance,
    cache: &mut TrackWalkCache<'_>,
    turnout_states: &HashMap<String, usize>,
) {
    let (sf, gauge_mm) = cache.track_scale_and_gauge(&v.piece_id, v.domain);
    let lane_offset = if v.domain == VehicleDomain::Road {
        let road_w = cache
            .piece_idx(&v.piece_id)
            .and_then(|idx| cache.get_or_sample(idx).entry)
            .and_then(|e| e.road_width)
            .unwrap_or(60.0 * sf);
        (road_w * 0.25).clamp(4.0 * sf, 32.0 * sf)
    } else {
        0.0
    };
    let def = v.kind.def();
    let l = def.length_h0_mm * sf;
    let w = def.width_h0_mm * sf;
    let h = def.height_h0_mm * sf;
    let bogie = (def.bogie_half_span_h0_mm * sf).max(4.0);
    let orient_sign = if v.forward { 1.0 } else { -1.0 };

    let (cx, cy, cz, hdg, pitch) = sample_bogie_car_pose_cached(
        cache,
        turnout_states,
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
        let (_, _, _, ahead_ang) = walk_track_graph_cached(
            cache,
            turnout_states,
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
    let speed_norm =
        (v.current_speed_mm_s / (def.max_speed_mm_s * sf).max(1.0)).clamp(0.0, 1.0) as f32;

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
        let (wx, wy, wz, whdg, wpitch) = sample_bogie_car_pose_cached(
            cache,
            turnout_states,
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
