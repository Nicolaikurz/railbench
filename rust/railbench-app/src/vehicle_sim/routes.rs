use std::collections::{HashMap, HashSet, VecDeque};

use railbench_core::types::{Catalog, Layout, SavedRoute, SignalAspect};

use crate::catalog::{find_entry, is_road_id};
use crate::export::sample_track_branches_world;

use super::track_graph::{branch_endpoint_connectors, find_connected_next};
use super::{VehicleDomain, VehicleSimState};

/// Returns all `(exit_conn, optional (piece_id, required_turnout_state))` transitions from `entry_conn`.
fn piece_traversable_exits(
    layout_piece: &railbench_core::types::TrackPiece,
    entry: Option<&railbench_core::types::CatalogEntry>,
    entry_conn: Option<usize>,
) -> Vec<(usize, Option<usize>)> {
    let kind = entry.map(|e| e.kind.as_str()).unwrap_or("straight");
    if matches!(kind, "turntable" | "transfer-table") {
        return Vec::new();
    }
    let is_road = entry.is_some_and(|e| e.is_road == Some(true));
    let is_road_intersection = is_road
        && ((layout_piece.connectors.len() == 4 && kind != "three-way")
            || layout_piece.connectors.len() == 3);
    let is_sw = (entry.is_some_and(|e| crate::is_turnout_kind(&e.kind))
        && layout_piece.connectors.len() >= 3)
        || is_road_intersection;
    let br_cnt = if is_road && layout_piece.connectors.len() == 4 && kind != "three-way" {
        6
    } else if is_road && layout_piece.connectors.len() == 3 {
        3
    } else {
        sample_track_branches_world(layout_piece, entry).len().max(1)
    };
    let mut exits = Vec::new();
    for br in 0..br_cnt {
        let (a, b) = branch_endpoint_connectors(layout_piece, entry, br);
        let sw_state = if !is_sw {
            None
        } else if kind == "double-slip" && br_cnt >= 4 {
            Some(if br < 2 { 0 } else { 1 })
        } else {
            Some(br)
        };
        match entry_conn {
            None => {
                exits.push((a, sw_state));
                exits.push((b, sw_state));
            }
            Some(ec) if ec == a => exits.push((b, sw_state)),
            Some(ec) if ec == b => exits.push((a, sw_state)),
            _ => {}
        }
    }
    exits
}

/// Computes the shortest physically traversable route between `start_piece_id` and
/// `end_piece_id` for either rail (`VehicleDomain::Rail`) or road (`VehicleDomain::Road`),
/// optionally constraining the first exit connector (`first_exit_conn`) so a vehicle can
/// continue forward on a loop or reverse on command.
pub fn find_vehicle_route(
    layout: &Layout,
    catalogs: &[Catalog],
    start_piece_id: &str,
    end_piece_id: &str,
    domain: VehicleDomain,
    first_exit_conn: Option<usize>,
) -> Option<SavedRoute> {
    if start_piece_id == end_piece_id {
        return None;
    }
    let piece_by_id: HashMap<&str, &railbench_core::types::TrackPiece> =
        layout.pieces.iter().map(|p| (p.id.as_str(), p)).collect();
    let start_p = *piece_by_id.get(start_piece_id)?;
    let end_p = *piece_by_id.get(end_piece_id)?;
    let want_road = domain == VehicleDomain::Road;
    if is_road_id(catalogs, &start_p.catalog_id) != want_road
        || is_road_id(catalogs, &end_p.catalog_id) != want_road
    {
        return None;
    }

    #[derive(Clone)]
    struct Node {
        piece_id: String,
        entry_conn: Option<usize>,
        prev_idx: Option<usize>,
        turnout_req: Option<(String, usize)>,
    }

    let mut nodes: Vec<Node> = vec![Node {
        piece_id: start_piece_id.to_string(),
        entry_conn: None,
        prev_idx: None,
        turnout_req: None,
    }];
    let mut visited: HashSet<(String, Option<usize>)> = HashSet::new();
    visited.insert((start_piece_id.to_string(), None));
    let mut queue: VecDeque<usize> = VecDeque::from([0usize]);
    let mut goal_idx: Option<usize> = None;

    while let Some(cur_n_idx) = queue.pop_front() {
        let (cur_pid, cur_entry) = {
            let n = &nodes[cur_n_idx];
            (n.piece_id.clone(), n.entry_conn)
        };
        if cur_pid == end_piece_id && cur_entry.is_some() {
            goal_idx = Some(cur_n_idx);
            break;
        }
        let Some(&cur_p) = piece_by_id.get(cur_pid.as_str()) else {
            continue;
        };
        let entry_cat = find_entry(catalogs, &cur_p.catalog_id);
        for (exit_conn, sw_state) in piece_traversable_exits(cur_p, entry_cat, cur_entry) {
            if cur_n_idx == 0 {
                if let Some(req_exit) = first_exit_conn {
                    if exit_conn != req_exit {
                        continue;
                    }
                }
            }
            let Some((next_pid, next_entry_conn)) =
                find_connected_next(layout, catalogs, cur_p, exit_conn, domain)
            else {
                continue;
            };
            let key = (next_pid.clone(), Some(next_entry_conn));
            if !visited.insert(key) {
                continue;
            }
            let new_idx = nodes.len();
            nodes.push(Node {
                piece_id: next_pid,
                entry_conn: Some(next_entry_conn),
                prev_idx: Some(cur_n_idx),
                turnout_req: sw_state.map(|st| (cur_pid.clone(), st)),
            });
            queue.push_back(new_idx);
        }
    }

    let mut path_piece_ids = Vec::new();
    let mut turnout_states = Vec::new();
    let mut walk = goal_idx?;
    loop {
        let n = &nodes[walk];
        path_piece_ids.push(n.piece_id.clone());
        if let Some((ref tid, st)) = n.turnout_req {
            if !turnout_states.iter().any(|(existing, _)| existing == tid) {
                turnout_states.push((tid.clone(), st));
            }
        }
        if let Some(prev) = n.prev_idx {
            walk = prev;
        } else {
            break;
        }
    }
    path_piece_ids.reverse();
    turnout_states.reverse();

    let entry_signal_id = path_piece_ids
        .iter()
        .find(|pid| {
            piece_by_id
                .get(pid.as_str())
                .is_some_and(|p| p.has_signal == Some(true))
        })
        .cloned();

    let route_name = format!(
        "{} → {}",
        start_p.catalog_id, end_p.catalog_id
    );
    Some(SavedRoute {
        id: format!("rt-{start_piece_id}-{end_piece_id}"),
        name: route_name,
        start_piece_id: start_piece_id.to_string(),
        end_piece_id: end_piece_id.to_string(),
        path_piece_ids,
        turnout_states,
        entry_signal_id,
    })
}

/// Computes the shortest physically traversable rail route (*Fahrstraße*) between
/// `start_piece_id` and `end_piece_id`, along with all required turnout states.
pub fn find_rail_route(
    layout: &Layout,
    catalogs: &[Catalog],
    start_piece_id: &str,
    end_piece_id: &str,
) -> Option<SavedRoute> {
    find_vehicle_route(layout, catalogs, start_piece_id, end_piece_id, VehicleDomain::Rail, None)
}

impl VehicleSimState {
    pub fn activate_route_data(&mut self, route: &SavedRoute) {
        let route_pieces: HashSet<&str> =
            route.path_piece_ids.iter().map(String::as_str).collect();
        // Release conflicting currently-active routes that overlap in pieces
        let mut kept = Vec::with_capacity(self.active_routes.len());
        let drained: Vec<SavedRoute> = self.active_routes.drain(..).collect();
        for existing in drained {
            let conflicts = existing.id == route.id
                || existing
                    .path_piece_ids
                    .iter()
                    .any(|p| route_pieces.contains(p.as_str()));
            if conflicts {
                if let Some(ref sig_id) = existing.entry_signal_id {
                    if route.entry_signal_id.as_deref() != Some(sig_id.as_str()) {
                        self.set_signal_aspect(sig_id, SignalAspect::Hp0);
                    }
                }
            } else {
                kept.push(existing);
            }
        }
        self.active_routes = kept;

        for (tid, st) in &route.turnout_states {
            let cur = self.turnout_states.get(tid).copied().unwrap_or(0);
            if cur != *st {
                self.turnout_states.insert(tid.clone(), *st);
                self.turnout_version = self.turnout_version.wrapping_add(1);
            }
        }
        if let Some(ref sig_id) = route.entry_signal_id {
            let has_diverging = route.turnout_states.iter().any(|(_, st)| *st != 0);
            self.set_signal_aspect(
                sig_id,
                if has_diverging {
                    SignalAspect::Hp2
                } else {
                    SignalAspect::Hp1
                },
            );
        }
        self.active_routes.push(route.clone());
    }

    pub fn activate_saved_route(&mut self, route_id: &str) -> bool {
        let Some(route) = self.routes.iter().find(|r| r.id == route_id).cloned() else {
            return false;
        };
        self.activate_route_data(&route);
        true
    }

    pub fn release_all_routes(&mut self) {
        let active: Vec<SavedRoute> = self.active_routes.drain(..).collect();
        for r in active {
            if let Some(ref sig_id) = r.entry_signal_id {
                self.set_signal_aspect(sig_id, SignalAspect::Hp0);
            }
        }
    }

    pub fn locked_route_piece_ids(&self) -> HashSet<String> {
        let mut set = HashSet::new();
        for r in &self.active_routes {
            for pid in &r.path_piece_ids {
                set.insert(pid.clone());
            }
        }
        set
    }
}
