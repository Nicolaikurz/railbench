use std::collections::{HashMap, HashSet};

use railbench_core::types::{Layout, SignalAspect, TrackPiece};

use super::track_graph::{
    branch_endpoint_connectors, find_special_exit_connector, TrackWalkCache,
};
use super::{VehicleDomain, VehicleInstance, VehicleSimState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SignalAhead {
    Clear,
    Caution,
    Stop,
}

pub(super) fn signal_protects_direction(piece: &TrackPiece, move_pos_dist: bool) -> bool {
    match piece.signal_direction.as_deref().unwrap_or("forward") {
        "backward" => !move_pos_dist,
        "both" => true,
        _ => move_pos_dist,
    }
}

pub(super) fn signal_position_mm(piece: &TrackPiece, seg_len: f64, move_pos_dist: bool) -> f64 {
    match piece.signal_direction.as_deref().unwrap_or("forward") {
        "backward" => seg_len * 0.65,
        "both" => {
            if move_pos_dist {
                seg_len * 0.35
            } else {
                seg_len * 0.65
            }
        }
        _ => seg_len * 0.35,
    }
}

/// Shared probe helper to step one piece forward/backward along the routed track graph.
fn advance_probe_one_hop(
    walk_cache: &mut TrackWalkCache<'_>,
    turnout_states: &HashMap<String, usize>,
    history: &mut Vec<(String, usize)>,
    cur_idx: usize,
    cur_br: usize,
    is_special: bool,
    entry: Option<&railbench_core::types::CatalogEntry>,
    first_pt: Option<railbench_core::types::Vec2>,
    last_pt: Option<railbench_core::types::Vec2>,
    move_pos_dist: &mut bool,
    moving_back: bool,
) -> Option<(String, usize, f64)> {
    let piece = walk_cache.piece(cur_idx);
    let exit_conn = if *move_pos_dist {
        if is_special {
            last_pt.and_then(|pt| find_special_exit_connector(piece, pt))
        } else {
            Some(branch_endpoint_connectors(piece, entry, cur_br).1)
        }
    } else if is_special {
        first_pt.and_then(|pt| find_special_exit_connector(piece, pt))
    } else {
        Some(branch_endpoint_connectors(piece, entry, cur_br).0)
    };
    let (next_idx, entry_conn) =
        exit_conn.and_then(|ec| walk_cache.find_connected_next(cur_idx, ec, VehicleDomain::Rail))?;
    if walk_cache.get_or_sample(next_idx).is_road {
        return None;
    }
    let Ok((_, br, raw_dist, at_start, _)) =
        walk_cache.resolve_transition(turnout_states, history, next_idx, entry_conn, true)
    else {
        return None;
    };
    let next_id = walk_cache.piece(next_idx).id.clone();
    let (is_next_special, new_dist) = {
        let cached = walk_cache.get_or_sample(next_idx);
        if cached.is_special {
            *move_pos_dist = at_start ^ moving_back;
            (true, raw_dist)
        } else if at_start {
            *move_pos_dist = true;
            (false, 0.0)
        } else {
            *move_pos_dist = false;
            (false, cached.lengths.get(br).copied().unwrap_or(0.0))
        }
    };
    let _ = is_next_special;
    history.push((next_id.clone(), br));
    Some((next_id, br, new_dist))
}

/// Scans ahead from the lead bumper along the routed rail path (up to `lookahead_mm`)
/// for any trackside `has_signal` protecting the direction of travel.
pub(super) fn check_signal_ahead(
    walk_cache: &mut TrackWalkCache<'_>,
    turnout_states: &HashMap<String, usize>,
    signal_states: &HashMap<String, SignalAspect>,
    v: &VehicleInstance,
    sf: f64,
) -> SignalAhead {
    if v.domain != VehicleDomain::Rail || !v.kind.is_locomotive() {
        return SignalAhead::Clear;
    }
    let moving_back = v.velocity_mm_s < -0.5 || (v.velocity_mm_s.abs() <= 0.5 && v.reverse);
    if v.velocity_mm_s.abs() <= 0.5 && v.throttle < 0.01 && !v.stopped_at_signal {
        return SignalAhead::Clear;
    }
    let lookahead = (95.0 * sf + v.current_speed_mm_s * 1.65).clamp(95.0 * sf, 420.0 * sf);
    let bumper_offset = v.kind.def().length_h0_mm * sf * 0.48;

    let mut cur_id = v.piece_id.clone();
    let mut cur_br = v.branch_idx;
    let mut cur_dist = v.dist_mm;
    let mut move_pos_dist = v.forward ^ moving_back;
    let mut history = v.path_history.clone();

    // Advance probe origin from vehicle center to the lead bumper before scanning signals.
    let mut init_step = bumper_offset;
    for _ in 0..4 {
        if init_step <= 0.0 {
            break;
        }
        let Some(cur_idx) = walk_cache.piece_idx(&cur_id) else {
            return SignalAhead::Clear;
        };
        let (is_special, entry, seg_len, first_pt, last_pt) = {
            let cached = walk_cache.get_or_sample(cur_idx);
            if cached.branches.is_empty() {
                return SignalAhead::Clear;
            }
            let bi = cur_br.min(cached.branches.len() - 1);
            (
                cached.is_special,
                cached.entry,
                cached.lengths[bi].max(1.0),
                cached.branches[bi].first().copied(),
                cached.branches[bi].last().copied(),
            )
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
        let Some((nid, nbr, ndist)) = advance_probe_one_hop(
            walk_cache,
            turnout_states,
            &mut history,
            cur_idx,
            cur_br,
            is_special,
            entry,
            first_pt,
            last_pt,
            &mut move_pos_dist,
            moving_back,
        ) else {
            return SignalAhead::Clear;
        };
        cur_id = nid;
        cur_br = nbr;
        cur_dist = ndist;
    }

    let mut scanned = 0.0_f64;
    let mut best = SignalAhead::Clear;
    for hop in 0..10 {
        let Some(cur_idx) = walk_cache.piece_idx(&cur_id) else {
            break;
        };
        let (is_special, entry, seg_len, first_pt, last_pt) = {
            let cached = walk_cache.get_or_sample(cur_idx);
            if cached.branches.is_empty() {
                break;
            }
            let bi = cur_br.min(cached.branches.len() - 1);
            (
                cached.is_special,
                cached.entry,
                cached.lengths[bi].max(1.0),
                cached.branches[bi].first().copied(),
                cached.branches[bi].last().copied(),
            )
        };

        let piece_again = walk_cache.piece(cur_idx);
        if piece_again.has_signal == Some(true)
            && signal_protects_direction(piece_again, move_pos_dist)
        {
            let sig_pos = signal_position_mm(piece_again, seg_len, move_pos_dist);
            let ahead_on_piece = if hop == 0 {
                if move_pos_dist {
                    sig_pos + 6.0 * sf >= cur_dist && sig_pos - cur_dist <= lookahead - scanned
                } else {
                    cur_dist + 6.0 * sf >= sig_pos && cur_dist - sig_pos <= lookahead - scanned
                }
            } else {
                let delta = if move_pos_dist { sig_pos } else { seg_len - sig_pos };
                scanned + delta <= lookahead
            };
            if ahead_on_piece {
                let aspect = signal_states
                    .get(&piece_again.id)
                    .copied()
                    .unwrap_or(SignalAspect::Hp1);
                match aspect {
                    SignalAspect::Hp0 => return SignalAhead::Stop,
                    SignalAspect::Hp2 => best = SignalAhead::Caution,
                    SignalAspect::Hp1 => {}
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

        let Some((nid, nbr, ndist)) = advance_probe_one_hop(
            walk_cache,
            turnout_states,
            &mut history,
            cur_idx,
            cur_br,
            is_special,
            entry,
            first_pt,
            last_pt,
            &mut move_pos_dist,
            moving_back,
        ) else {
            break;
        };
        cur_id = nid;
        cur_br = nbr;
        cur_dist = ndist;
    }

    best
}

/// Checks if an unconnected rail end (dead-end or buffer stop) lies within `max_dist_mm` ahead.
pub(super) fn dead_end_ahead_mm(
    walk_cache: &mut TrackWalkCache<'_>,
    turnout_states: &HashMap<String, usize>,
    v: &VehicleInstance,
    max_dist_mm: f64,
) -> Option<f64> {
    if v.domain != VehicleDomain::Rail || !v.kind.is_locomotive() {
        return None;
    }
    let moving_back = v.velocity_mm_s < -0.5 || (v.velocity_mm_s.abs() <= 0.5 && v.reverse);
    let mut cur_id = v.piece_id.clone();
    let mut cur_br = v.branch_idx;
    let mut cur_dist = v.dist_mm;
    let mut move_pos_dist = v.forward ^ moving_back;
    let mut accum = 0.0_f64;
    let mut history = v.path_history.clone();

    for _ in 0..8 {
        let cur_idx = walk_cache.piece_idx(&cur_id)?;
        let (is_special, entry, seg_len, first_pt, last_pt) = {
            let cached = walk_cache.get_or_sample(cur_idx);
            if cached.branches.is_empty() {
                return Some(accum);
            }
            let bi = cur_br.min(cached.branches.len() - 1);
            (
                cached.is_special,
                cached.entry,
                cached.lengths[bi].max(1.0),
                cached.branches[bi].first().copied(),
                cached.branches[bi].last().copied(),
            )
        };
        let rem = if move_pos_dist {
            (seg_len - cur_dist).max(0.0)
        } else {
            cur_dist.max(0.0)
        };
        accum += rem;
        if accum > max_dist_mm {
            return None;
        }
        let Some((nid, nbr, ndist)) = advance_probe_one_hop(
            walk_cache,
            turnout_states,
            &mut history,
            cur_idx,
            cur_br,
            is_special,
            entry,
            first_pt,
            last_pt,
            &mut move_pos_dist,
            moving_back,
        ) else {
            return Some(accum);
        };
        cur_id = nid;
        cur_br = nbr;
        cur_dist = ndist;
    }
    None
}

impl VehicleSimState {
    pub(super) fn update_auto_block_signals(&mut self, layout: &Layout) {
        if !self.auto_block_signals {
            return;
        }
        let occupied: HashSet<&str> = self
            .vehicles
            .iter()
            .filter(|v| v.domain == VehicleDomain::Rail)
            .map(|v| v.piece_id.as_str())
            .collect();
        for piece in &layout.pieces {
            if piece.has_signal != Some(true) {
                continue;
            }
            if occupied.contains(piece.id.as_str()) {
                let cur = self
                    .signal_states
                    .get(&piece.id)
                    .copied()
                    .unwrap_or(SignalAspect::Hp1);
                if cur != SignalAspect::Hp0 {
                    self.signal_states.insert(piece.id.clone(), SignalAspect::Hp0);
                    self.auto_protected_signals.insert(piece.id.clone());
                    self.signal_version = self.signal_version.wrapping_add(1);
                }
            } else if self.auto_protected_signals.remove(&piece.id) {
                self.signal_states.remove(&piece.id);
                self.signal_version = self.signal_version.wrapping_add(1);
            }
        }
    }
}
