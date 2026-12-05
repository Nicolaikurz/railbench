use std::collections::HashMap;

use railbench_core::types::{Catalog, Layout};

use crate::model_tools::scale_factor_from_h0;

use super::routes::find_vehicle_route;
use super::track_graph::{branch_endpoint_connectors, TrackWalkCache};
use super::{VehicleDomain, VehicleInstance, VehicleSimState};

/// One scheduled station / stop along an automated rail or road line.
#[derive(Debug, Clone)]
pub struct LineStop {
    pub piece_id: String,
    pub name: String,
    pub dwell_s: f64,
    /// When `true`, the vehicle changes/reverses driving direction upon departing this stop.
    pub reverse_here: bool,
}

/// Multi-stop automatic timetable (*Automatik / Linienplan*) for any train or road vehicle:
/// drives sequentially through 2..N stops, throws required turnouts, slows smoothly into each
/// stop, dwells for `stop.dwell_s`, optionally reverses direction (`stop.reverse_here`), and
/// loops in either **Bounce/Pendel (`1→2→3→2→1`)** or **Loop/Ring (`1→2→3→1`)** mode.
#[derive(Debug, Clone)]
pub struct TrainLinePlan {
    pub active: bool,
    pub stops: Vec<LineStop>,
    /// `true` = Bounce/Pendel (`0→1→…→N-1→…→0`); `false` = Loop/Ring (`0→1→…→N-1→0`).
    pub bounce_mode: bool,
    /// Index into `stops` of the stop currently being approached (or dwelled at).
    pub target_stop_idx: usize,
    /// Current traversal direction in Bounce mode (`true` = ascending, `false` = descending).
    pub ascending: bool,
    /// Ordered piece IDs along the active leg toward `stops[target_stop_idx]`.
    pub current_leg_pieces: Vec<String>,
    /// Required turnout states `(piece_id, state)` along the active leg.
    pub current_leg_turnouts: Vec<(String, usize)>,
    /// Remaining station dwell countdown (seconds). `0.0` while moving.
    pub dwell_remaining_s: f64,
    /// Target cruise throttle (`0.25..=1.0`).
    pub cruise_throttle: f32,
    /// Total completed stop arrivals.
    pub completed_trips: u32,
    /// Live normalized progress `0.0..=1.0` along the current leg.
    pub leg_progress_01: f32,
}

impl TrainLinePlan {
    pub fn new_empty(cruise_throttle: f32) -> Self {
        Self {
            active: false,
            stops: Vec::new(),
            bounce_mode: true,
            target_stop_idx: 0,
            ascending: true,
            current_leg_pieces: Vec::new(),
            current_leg_turnouts: Vec::new(),
            dwell_remaining_s: 0.0,
            cruise_throttle: cruise_throttle.clamp(0.25, 1.0),
            completed_trips: 0,
            leg_progress_01: 0.0,
        }
    }

    pub fn target_stop(&self) -> Option<&LineStop> {
        self.stops.get(self.target_stop_idx)
    }

    /// Computes the next stop index & updated `ascending` flag after departing `target_stop_idx`.
    pub fn next_stop_index(&self) -> (usize, bool) {
        let n = self.stops.len();
        if n < 2 {
            return (0, true);
        }
        if self.bounce_mode {
            if self.ascending {
                if self.target_stop_idx + 1 < n {
                    (self.target_stop_idx + 1, true)
                } else {
                    (self.target_stop_idx.saturating_sub(1), false)
                }
            } else if self.target_stop_idx > 0 {
                (self.target_stop_idx - 1, false)
            } else {
                (1.min(n - 1), true)
            }
        } else {
            ((self.target_stop_idx + 1) % n, true)
        }
    }
}

fn default_stop_name(
    layout: &Layout,
    catalogs: &[Catalog],
    piece_id: &str,
    stop_num: usize,
    is_road: bool,
) -> String {
    if is_road {
        if let Some((_, bus_idx)) = layout_bus_stops(layout, catalogs)
            .into_iter()
            .find(|(pid, _)| pid == piece_id)
        {
            return format!("Bus H {bus_idx}");
        }
    }
    let prefix = if is_road { "H" } else { "Bf" };
    layout
        .pieces
        .iter()
        .find(|p| p.id == piece_id)
        .map(|p| format!("{prefix} {stop_num} ({})", p.catalog_id))
        .unwrap_or_else(|| format!("{prefix} {stop_num}"))
}

/// Lists all placed bus-stop street pieces (`ST-*-BUS`) on the layout as `(piece_id, 1-based index)`.
pub fn layout_bus_stops(layout: &Layout, catalogs: &[Catalog]) -> Vec<(String, usize)> {
    layout
        .pieces
        .iter()
        .filter(|p| {
            crate::catalog::find_entry(catalogs, &p.catalog_id)
                .is_some_and(crate::catalog::is_road_bus_stop)
        })
        .enumerate()
        .map(|(i, p)| (p.id.clone(), i + 1))
        .collect()
}

fn recompute_leg(
    layout: &Layout,
    catalogs: &[Catalog],
    from_piece_id: &str,
    to_piece_id: &str,
    domain: VehicleDomain,
    preferred_exit: Option<usize>,
) -> Option<(Vec<String>, Vec<(String, usize)>)> {
    if let Some(r) = find_vehicle_route(layout, catalogs, from_piece_id, to_piece_id, domain, preferred_exit) {
        return Some((r.path_piece_ids, r.turnout_states));
    }
    if preferred_exit.is_some() {
        if let Some(r) = find_vehicle_route(layout, catalogs, from_piece_id, to_piece_id, domain, None) {
            return Some((r.path_piece_ids, r.turnout_states));
        }
    }
    None
}

impl VehicleSimState {
    /// Appends a stop to `vehicle_id`'s automation line plan (works for both trains and road vehicles).
    /// Returns `true` if added successfully (rejects pieces of the wrong domain).
    pub fn add_line_stop(
        &mut self,
        layout: &Layout,
        catalogs: &[Catalog],
        vehicle_id: &str,
        piece_id: &str,
        dwell_s: f64,
        reverse_here: bool,
    ) -> bool {
        let Some(v_idx) = self.vehicles.iter().position(|v| v.id == vehicle_id) else {
            return false;
        };
        let domain = self.vehicles[v_idx].domain;
        let want_road = domain == VehicleDomain::Road;
        let Some(piece) = layout.pieces.iter().find(|p| p.id == piece_id) else {
            return false;
        };
        if crate::catalog::is_road_id(catalogs, &piece.catalog_id) != want_road {
            return false;
        }
        if domain == VehicleDomain::Rail && !self.vehicles[v_idx].kind.is_locomotive() {
            return false;
        }

        let cruise = self.vehicles[v_idx].throttle.max(0.55);
        let cur_pid = self.vehicles[v_idx].piece_id.clone();
        let plan = self.vehicles[v_idx]
            .line_plan
            .get_or_insert_with(|| TrainLinePlan::new_empty(cruise));
        if plan.stops.last().is_some_and(|s| s.piece_id == piece_id) {
            return false;
        }
        let stop_num = plan.stops.len() + 1;
        plan.stops.push(LineStop {
            piece_id: piece_id.to_string(),
            name: default_stop_name(layout, catalogs, piece_id, stop_num, want_road),
            dwell_s: dwell_s.clamp(0.5, 60.0),
            reverse_here,
        });
        if plan.stops.len() == 2 {
            plan.target_stop_idx = if plan.stops[0].piece_id == cur_pid { 1 } else { 0 };
            plan.ascending = plan.target_stop_idx > 0;
        }
        let target_pid = plan
            .target_stop()
            .map(|s| s.piece_id.clone())
            .unwrap_or_default();
        if let Some((path, turnouts)) = recompute_leg(layout, catalogs, &cur_pid, &target_pid, domain, None) {
            plan.current_leg_pieces = path;
            plan.current_leg_turnouts = turnouts;
        }
        true
    }

    /// Appends every `ST-*-BUS` piece not yet in `vehicle_id`'s route, ordered by nearest-neighbor
    /// from the vehicle's current position (or last scheduled stop) so bus lines stay tidy.
    pub fn add_all_bus_stops(
        &mut self,
        layout: &Layout,
        catalogs: &[Catalog],
        vehicle_id: &str,
        dwell_s: f64,
    ) -> usize {
        let Some(v_idx) = self.vehicles.iter().position(|v| v.id == vehicle_id) else {
            return 0;
        };
        if self.vehicles[v_idx].domain != VehicleDomain::Road {
            return 0;
        }
        let existing: std::collections::HashSet<String> = self.vehicles[v_idx]
            .line_plan
            .as_ref()
            .map(|lp| lp.stops.iter().map(|s| s.piece_id.clone()).collect())
            .unwrap_or_default();

        let mut remaining: Vec<(String, f64, f64)> = layout_bus_stops(layout, catalogs)
            .into_iter()
            .filter(|(pid, _)| !existing.contains(pid))
            .filter_map(|(pid, _)| {
                layout
                    .pieces
                    .iter()
                    .find(|p| p.id == pid)
                    .map(|p| (pid, p.transform.x, p.transform.y))
            })
            .collect();
        if remaining.is_empty() {
            return 0;
        }

        // Anchor nearest-neighbor ordering at the last stop (or the vehicle's current position)
        let (mut cur_x, mut cur_y) = self.vehicles[v_idx]
            .line_plan
            .as_ref()
            .and_then(|lp| lp.stops.last())
            .and_then(|s| layout.pieces.iter().find(|p| p.id == s.piece_id))
            .map(|p| (p.transform.x, p.transform.y))
            .unwrap_or((self.vehicles[v_idx].world_x, self.vehicles[v_idx].world_y));

        let mut added = 0usize;
        while !remaining.is_empty() {
            let best_i = remaining
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let da = (a.1 - cur_x).hypot(a.2 - cur_y);
                    let db = (b.1 - cur_x).hypot(b.2 - cur_y);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(i, _)| i)
                .unwrap_or(0);
            let (pid, px, py) = remaining.remove(best_i);
            if self.add_line_stop(layout, catalogs, vehicle_id, &pid, dwell_s, false) {
                added += 1;
                cur_x = px;
                cur_y = py;
            }
        }
        added
    }

    /// Assigns and activates a 2-stop A ↔ B line plan (with automatic reversal at both ends).
    pub fn assign_train_line_plan(
        &mut self,
        layout: &Layout,
        catalogs: &[Catalog],
        vehicle_id: &str,
        station_a_id: &str,
        station_b_id: &str,
        dwell_s: f64,
    ) -> bool {
        let Some(v_idx) = self.vehicles.iter().position(|v| v.id == vehicle_id) else {
            return false;
        };
        let domain = self.vehicles[v_idx].domain;
        if domain == VehicleDomain::Rail && !self.vehicles[v_idx].kind.is_locomotive() {
            return false;
        }
        let Some(route) = find_vehicle_route(layout, catalogs, station_a_id, station_b_id, domain, None) else {
            return false;
        };
        let is_road = domain == VehicleDomain::Road;
        let cruise = self.vehicles[v_idx]
            .line_plan
            .as_ref()
            .map(|p| p.cruise_throttle)
            .unwrap_or_else(|| self.vehicles[v_idx].throttle.max(0.55));
        let start_at_b = self.vehicles[v_idx].piece_id == station_b_id;
        let mut plan = TrainLinePlan {
            active: true,
            stops: vec![
                LineStop {
                    piece_id: station_a_id.to_string(),
                    name: default_stop_name(layout, catalogs, station_a_id, 1, is_road),
                    dwell_s: dwell_s.clamp(0.5, 60.0),
                    reverse_here: true,
                },
                LineStop {
                    piece_id: station_b_id.to_string(),
                    name: default_stop_name(layout, catalogs, station_b_id, 2, is_road),
                    dwell_s: dwell_s.clamp(0.5, 60.0),
                    reverse_here: true,
                },
            ],
            bounce_mode: true,
            target_stop_idx: if start_at_b { 0 } else { 1 },
            ascending: !start_at_b,
            current_leg_pieces: if start_at_b {
                let mut rev = route.path_piece_ids.clone();
                rev.reverse();
                rev
            } else {
                route.path_piece_ids
            },
            current_leg_turnouts: route.turnout_states,
            dwell_remaining_s: 0.0,
            cruise_throttle: cruise.clamp(0.25, 1.0),
            completed_trips: 0,
            leg_progress_01: 0.0,
        };
        for (tid, st) in &plan.current_leg_turnouts {
            let cur = self.turnout_states.get(tid).copied().unwrap_or(0);
            if cur != *st {
                self.turnout_states.insert(tid.clone(), *st);
                self.turnout_version = self.turnout_version.wrapping_add(1);
            }
        }
        plan.active = true;
        self.vehicles[v_idx].shuttle_enabled = false;
        self.vehicles[v_idx].headlights = true;
        self.vehicles[v_idx].line_plan = Some(plan);
        true
    }
}

/// Determines whether moving toward `end_conn` (`true`, +dist) or `start_conn` (`false`, -dist)
/// on `v.piece_id` exits into `next_piece_id`.
fn piece_exit_dir_toward(
    walk_cache: &mut TrackWalkCache<'_>,
    v: &VehicleInstance,
    next_piece_id: &str,
) -> Option<bool> {
    let cur_idx = walk_cache.piece_idx(&v.piece_id)?;
    let entry = walk_cache.get_or_sample(cur_idx).entry;
    // Round turnaround loop (`ST-*-LOOP`) is always traversed forward (0 -> seg_len)
    if entry.is_some_and(crate::catalog::is_road_turnaround) {
        return Some(true);
    }
    let piece = walk_cache.piece(cur_idx);
    let (start_c, end_c) = branch_endpoint_connectors(piece, entry, v.branch_idx);
    if let Some((ni, _)) = walk_cache.find_connected_next(cur_idx, end_c, v.domain) {
        if walk_cache.piece(ni).id == next_piece_id {
            return Some(true);
        }
    }
    if let Some((ni, _)) = walk_cache.find_connected_next(cur_idx, start_c, v.domain) {
        if walk_cache.piece(ni).id == next_piece_id {
            return Some(false);
        }
    }
    None
}

/// Returns the preferred first exit connector on `v.piece_id` based on whether `reverse_here`
/// requests reversing direction or continuing forward.
fn preferred_departure_exit(
    walk_cache: &mut TrackWalkCache<'_>,
    v: &VehicleInstance,
    reverse_here: bool,
) -> Option<usize> {
    let cur_idx = walk_cache.piece_idx(&v.piece_id)?;
    let entry = walk_cache.get_or_sample(cur_idx).entry;
    let piece = walk_cache.piece(cur_idx);
    let (start_c, end_c) = branch_endpoint_connectors(piece, entry, v.branch_idx);
    let cur_move_pos = v.forward ^ v.reverse;
    let want_pos = if reverse_here { !cur_move_pos } else { cur_move_pos };
    Some(if want_pos { end_c } else { start_c })
}

/// Advances all active multi-stop `TrainLinePlan` schedules for both trains and road vehicles.
#[allow(clippy::too_many_arguments)]
pub(super) fn step_train_line_plans(
    vehicles: &mut [VehicleInstance],
    turnout_states: &mut HashMap<String, usize>,
    turnout_version: &mut u64,
    dt: f64,
    layout: &Layout,
    catalogs: &[Catalog],
    walk_cache: &mut TrackWalkCache<'_>,
) {
    let sf = scale_factor_from_h0(&layout.scale).max(0.1);

    for v in vehicles.iter_mut() {
        let Some(plan_snapshot) = v.line_plan.clone() else {
            continue;
        };
        if !plan_snapshot.active || plan_snapshot.stops.len() < 2 {
            continue;
        }
        let target_idx = plan_snapshot.target_stop_idx.min(plan_snapshot.stops.len() - 1);
        let target_stop = &plan_snapshot.stops[target_idx];
        let target_id = target_stop.piece_id.clone();

        let cur_pid = v.piece_id.clone();
        let cur_br = v.branch_idx;
        let cur_dist = v.dist_mm;
        let seg_len = walk_cache
            .piece_idx(&cur_pid)
            .map(|idx| {
                let c = walk_cache.get_or_sample(idx);
                let bi = cur_br.min(c.lengths.len().saturating_sub(1));
                c.lengths.get(bi).copied().unwrap_or(100.0).max(1.0)
            })
            .unwrap_or(100.0);

        // Update live normalized progress along current leg (0.0 .. 1.0)
        let leg_len = plan_snapshot.current_leg_pieces.len();
        if let Some(pidx) = plan_snapshot.current_leg_pieces.iter().position(|id| id == &cur_pid) {
            let frac = if leg_len <= 1 {
                1.0
            } else {
                pidx as f32 / (leg_len - 1) as f32
            };
            if let Some(lp) = v.line_plan.as_mut() {
                lp.leg_progress_01 = frac.clamp(0.0, 1.0);
            }
        }

        // 1. Active station dwell countdown -> on completion, pick next stop & compute leg
        if plan_snapshot.dwell_remaining_s > 0.0 {
            v.velocity_mm_s = 0.0;
            v.current_speed_mm_s = 0.0;
            v.throttle = 0.0;
            let rem = (plan_snapshot.dwell_remaining_s - dt).max(0.0);
            if rem > 0.0 {
                if let Some(lp) = v.line_plan.as_mut() {
                    lp.dwell_remaining_s = rem;
                }
                continue;
            }
            // Departing stop! Compute next stop and honor `reverse_here`
            let (next_idx, next_asc) = plan_snapshot.next_stop_index();
            let next_target_pid = plan_snapshot.stops[next_idx].piece_id.clone();
            let rev_here = target_stop.reverse_here;
            let pref_exit = preferred_departure_exit(walk_cache, v, rev_here);
            let leg = recompute_leg(layout, catalogs, &cur_pid, &next_target_pid, v.domain, pref_exit);
            if let Some(lp) = v.line_plan.as_mut() {
                lp.dwell_remaining_s = 0.0;
                lp.target_stop_idx = next_idx;
                lp.ascending = next_asc;
                lp.leg_progress_01 = 0.0;
                if let Some((path, turnouts)) = leg {
                    lp.current_leg_pieces = path;
                    lp.current_leg_turnouts = turnouts;
                } else {
                    lp.current_leg_pieces.clear();
                    lp.current_leg_turnouts.clear();
                }
            }
            continue;
        }

        // 2. Ensure required leg path exists and consume already-passed prefix pieces
        // (Consuming the prefix is critical when a route passes through a turnaround loop
        //  like `r1 -> loop1 -> r1`, so the return pass on `r1` never re-matches the first `r1`!)
        let mut leg_pieces = plan_snapshot.current_leg_pieces;
        let mut leg_turnouts = plan_snapshot.current_leg_turnouts;
        if leg_pieces.len() >= 2 && leg_pieces[0] != cur_pid && leg_pieces[1] == cur_pid {
            leg_pieces.remove(0);
            if let Some(lp) = v.line_plan.as_mut() {
                lp.current_leg_pieces = leg_pieces.clone();
            }
        }
        let leg_valid = leg_pieces.last().is_some_and(|p| p == &target_id)
            && leg_pieces.first().is_some_and(|p| p == &cur_pid);
        if !leg_valid && cur_pid != target_id {
            // If we're mid-leg (e.g. jumped 2 short pieces in one tick), trim up to the first match
            if leg_pieces.last().is_some_and(|p| p == &target_id) {
                if let Some(pos) = leg_pieces.iter().position(|p| p == &cur_pid) {
                    leg_pieces.drain(0..pos);
                    if let Some(lp) = v.line_plan.as_mut() {
                        lp.current_leg_pieces = leg_pieces.clone();
                    }
                }
            }
            let still_valid = leg_pieces.last().is_some_and(|p| p == &target_id)
                && leg_pieces.first().is_some_and(|p| p == &cur_pid);
            if !still_valid {
                if let Some((path, turnouts)) = recompute_leg(layout, catalogs, &cur_pid, &target_id, v.domain, None) {
                    leg_pieces = path.clone();
                    leg_turnouts = turnouts.clone();
                    if let Some(lp) = v.line_plan.as_mut() {
                        lp.current_leg_pieces = path;
                        lp.current_leg_turnouts = turnouts;
                    }
                }
            }
        }

        for (tid, st) in &leg_turnouts {
            let cur = turnout_states.get(tid).copied().unwrap_or(0);
            if cur != *st {
                turnout_states.insert(tid.clone(), *st);
                *turnout_version = turnout_version.wrapping_add(1);
            }
        }

        // 3. Arrived on target stop piece -> glide to midpoint & start dwell
        if cur_pid == target_id {
            let mid = seg_len * 0.5;
            let err = mid - cur_dist;
            if err.abs() <= 10.0 * sf {
                v.velocity_mm_s = 0.0;
                v.current_speed_mm_s = 0.0;
                v.throttle = 0.0;
                if let Some(lp) = v.line_plan.as_mut() {
                    lp.dwell_remaining_s = lp.stops[target_idx].dwell_s.clamp(0.5, 60.0);
                    lp.completed_trips = lp.completed_trips.saturating_add(1);
                    lp.leg_progress_01 = 1.0;
                }
            } else {
                let want_pos_dist = err > 0.0;
                v.reverse = v.forward ^ want_pos_dist;
                v.throttle = (plan_snapshot.cruise_throttle * 0.35).clamp(0.20, 0.35);
            }
            continue;
        }

        // 4. Steer toward next piece along `leg_pieces` (head is always `cur_pid`)
        if leg_pieces.len() >= 2 && leg_pieces[0] == cur_pid {
            let next_pid = &leg_pieces[1];
            let one_hop = next_pid == &target_id;
            let on_loop = walk_cache
                .piece_idx(&cur_pid)
                .and_then(|idx| walk_cache.get_or_sample(idx).entry)
                .is_some_and(crate::catalog::is_road_turnaround);
            if on_loop {
                // Always drive strictly forward through a round turnaround loop
                v.forward = true;
                v.reverse = false;
                v.throttle = (plan_snapshot.cruise_throttle * 0.65).clamp(0.30, 0.70);
            } else if let Some(want_pos_dist) = piece_exit_dir_toward(walk_cache, v, next_pid) {
                v.reverse = v.forward ^ want_pos_dist;
                v.throttle = if one_hop {
                    (plan_snapshot.cruise_throttle * 0.55).clamp(0.28, 0.60)
                } else {
                    plan_snapshot.cruise_throttle.clamp(0.25, 1.0)
                };
            }
        }
    }
}
