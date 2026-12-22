use railbench_core::types::{
    Catalog, Layout, SavedSimulationState, SavedVehicle, SignalAspect,
};

use super::track_graph::recompute_vehicle_poses;
use super::{VehicleInstance, VehicleKind, VehicleSimState};

impl VehicleKind {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "loco-br243" => Some(Self::Br243),
            "loco-br96" => Some(Self::Br96Mallet),
            "loco-v60" => Some(Self::V60Diesel),
            "wagon-passenger" => Some(Self::PassengerCoach),
            "wagon-freight" => Some(Self::FreightCar),
            "wagon-passenger-a" => Some(Self::PassengerCoachA),
            "wagon-passenger-b" => Some(Self::PassengerCoachB),
            "wagon-passenger-c" => Some(Self::PassengerCoachC),
            "wagon-freight-a" => Some(Self::FreightCarA),
            "wagon-freight-b" => Some(Self::FreightCarB),
            "wagon-freight-c" => Some(Self::FreightCarC),
            "car-sedan" => Some(Self::Sedan),
            "car-truck" => Some(Self::Truck),
            "car-bus" => Some(Self::Bus),
            _ => None,
        }
    }
}

impl VehicleSimState {
    pub fn export_saved_state(&self) -> Option<SavedSimulationState> {
        if self.vehicles.is_empty()
            && self.turnout_states.is_empty()
            && self.signal_states.is_empty()
            && self.routes.is_empty()
            && !self.auto_block_signals
        {
            return None;
        }
        let vehicles = self
            .vehicles
            .iter()
            .map(|v| SavedVehicle {
                id: v.id.clone(),
                name: v.name.clone(),
                kind_id: v.kind.id().to_string(),
                piece_id: v.piece_id.clone(),
                branch_idx: v.branch_idx,
                dist_mm: v.dist_mm,
                forward: v.forward,
                reverse: v.reverse,
                throttle: v.throttle,
                headlights: v.headlights,
                pantograph_up: v.pantograph_up,
                steam_on: v.steam_on,
                livery_rgb: Some(v.livery_rgb),
                coupled_car_ids: v.coupled_cars.iter().map(|c| c.id().to_string()).collect(),
                shuttle_enabled: v.shuttle_enabled,
                shuttle_dwell_s: v.shuttle_dwell_s,
            })
            .collect();
        let turnout_states = self
            .turnout_states
            .iter()
            .filter(|(_, &st)| st != 0)
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        let signal_states = self
            .signal_states
            .iter()
            .filter(|(_, &asp)| asp != SignalAspect::Hp1)
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        Some(SavedSimulationState {
            vehicles,
            turnout_states,
            signal_states,
            routes: self.routes.clone(),
            auto_block_signals: self.auto_block_signals,
        })
    }

    pub fn restore_saved_state(
        &mut self,
        saved: &SavedSimulationState,
        layout: &Layout,
        catalogs: &[Catalog],
    ) {
        self.clear_all();
        self.turnout_states = saved
            .turnout_states
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        self.turnout_version = self.turnout_version.wrapping_add(1);
        self.signal_states = saved
            .signal_states
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        self.signal_version = self.signal_version.wrapping_add(1);
        self.routes = saved.routes.clone();
        self.auto_block_signals = saved.auto_block_signals;

        for sv in &saved.vehicles {
            let Some(kind) = VehicleKind::from_id(&sv.kind_id) else {
                continue;
            };
            let def = kind.def();
            self.next_seq += 1;
            let coupled_cars: Vec<VehicleKind> = sv
                .coupled_car_ids
                .iter()
                .filter_map(|cid| VehicleKind::from_id(cid))
                .collect();
            let mut veh = VehicleInstance {
                id: sv.id.clone(),
                name: sv.name.clone(),
                kind,
                domain: kind.domain(),
                piece_id: sv.piece_id.clone(),
                branch_idx: sv.branch_idx,
                dist_mm: sv.dist_mm,
                forward: sv.forward,
                throttle: sv.throttle.clamp(0.0, 1.0),
                reverse: sv.reverse,
                velocity_mm_s: 0.0,
                current_speed_mm_s: 0.0,
                grade_pct: 0.0,
                pitch_rad: 0.0,
                coupler_strain: 0.0,
                blocked_ahead: false,
                stopped_at_signal: false,
                caution_speed_limit: false,
                shuttle_enabled: sv.shuttle_enabled,
                shuttle_dwell_s: sv.shuttle_dwell_s.clamp(0.5, 60.0),
                shuttle_wait_remaining_s: 0.0,
                shuttle_cruise_throttle: sv.throttle.clamp(0.35, 1.0),
                line_plan: None,
                headlights: sv.headlights,
                wheel_angle: 0.0,
                pantograph_up: sv.pantograph_up,
                steam_on: sv.steam_on,
                steam_time: 0.0,
                mallet_articulation_rad: 0.0,
                livery_rgb: sv.livery_rgb.unwrap_or(def.default_rgb),
                coupled_cars,
                uncouple_cooldown_s: 0.0,
                world_x: 0.0,
                world_y: 0.0,
                world_z: 0.0,
                heading_deg: 0.0,
                path_history: vec![(sv.piece_id.clone(), sv.branch_idx)],
                cached_poses: Vec::new(),
            };
            recompute_vehicle_poses(
                &mut veh,
                layout,
                catalogs,
                &self.turnout_states,
                &self.turntable_angles_deg,
                &self.transfer_offsets_mm,
            );
            self.vehicles.push(veh);
        }
        self.sanitize_for_layout(layout, catalogs);
        self.selected_vehicle_id = self.vehicles.first().map(|v| v.id.clone());
        self.cached_mesh_3d = None;
    }
}
