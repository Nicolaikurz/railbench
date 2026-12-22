mod coupling;
pub mod level_crossings;
mod level_crossings_render;
pub mod line_plan;
mod mesh_3d;
mod persistence;
mod physics;
pub mod routes;
mod signals;
#[cfg(test)]
mod feature_tests;
#[cfg(test)]
mod tests;
mod track_graph;

pub use line_plan::{layout_bus_stops, TrainLinePlan};

use std::collections::{HashMap, HashSet};

use railbench_core::types::{Catalog, Layout, SavedRoute, SignalAspect};

use crate::catalog::{find_entry, is_road_id, is_uncoupler_entry};
use crate::model_tools::scale_factor_from_h0;
use crate::viewer3d::Vertex3D;

use track_graph::{
    polyline_length, recompute_vehicle_poses, sample_active_piece_branches, track_scale_and_gauge,
    walk_track_graph_location,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleDomain {
    Rail,
    Road,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    Br243,
    Br96Mallet,
    V60Diesel,
    PassengerCoach,
    FreightCar,
    Sedan,
    Truck,
    Bus,
    /// NEM 103 Wagengruppe A: Personenwagen, Kasten 20,0 m, Drehzapfenabstand 14,0 m.
    PassengerCoachA,
    /// NEM 103 Wagengruppe B: Personenwagen, Kasten 24,2 m, Drehzapfenabstand 17,2 m.
    PassengerCoachB,
    /// NEM 103 Wagengruppe C: Personenwagen, Kasten 27,2 m, Drehzapfenabstand 19,5 m.
    PassengerCoachC,
    /// NEM 103 Wagengruppe A: gedeckter Schiebewandwagen mit Drehgestellen.
    FreightCarA,
    /// NEM 103 Wagengruppe B: Rungenwagen mit Drehgestellen.
    FreightCarB,
    /// NEM 103 Wagengruppe C: Containertragwagen mit Drehgestellen.
    FreightCarC,
}

/// Wagengruppe nach NEM 103 (Fahrzeugbegrenzung im Gleisbogen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WagonGroup {
    A,
    B,
    C,
}

impl WagonGroup {
    pub const ALL: [WagonGroup; 3] = [WagonGroup::A, WagonGroup::B, WagonGroup::C];

    pub fn letter(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }

    /// Maximale Wagenkastenlänge des Vorbilds in Metern (NEM 103).
    pub fn max_body_length_m(self) -> f64 {
        match self {
            Self::A => 20.0,
            Self::B => 24.2,
            Self::C => 27.2,
        }
    }

    /// Maximaler Drehzapfenabstand des Vorbilds in Metern (NEM 103).
    pub fn max_pivot_distance_m(self) -> f64 {
        match self {
            Self::A => 14.0,
            Self::B => 17.2,
            Self::C => 19.5,
        }
    }

    pub fn passenger_kind(self) -> VehicleKind {
        match self {
            Self::A => VehicleKind::PassengerCoachA,
            Self::B => VehicleKind::PassengerCoachB,
            Self::C => VehicleKind::PassengerCoachC,
        }
    }

    pub fn freight_kind(self) -> VehicleKind {
        match self {
            Self::A => VehicleKind::FreightCarA,
            Self::B => VehicleKind::FreightCarB,
            Self::C => VehicleKind::FreightCarC,
        }
    }
}


impl VehicleKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Br243 => "loco-br243",
            Self::Br96Mallet => "loco-br96",
            Self::V60Diesel => "loco-v60",
            Self::PassengerCoach => "wagon-passenger",
            Self::FreightCar => "wagon-freight",
            Self::PassengerCoachA => "wagon-passenger-a",
            Self::PassengerCoachB => "wagon-passenger-b",
            Self::PassengerCoachC => "wagon-passenger-c",
            Self::FreightCarA => "wagon-freight-a",
            Self::FreightCarB => "wagon-freight-b",
            Self::FreightCarC => "wagon-freight-c",
            Self::Sedan => "car-sedan",
            Self::Truck => "car-truck",
            Self::Bus => "car-bus",
        }
    }

    pub fn domain(self) -> VehicleDomain {
        match self {
            Self::Br243
            | Self::Br96Mallet
            | Self::V60Diesel
            | Self::PassengerCoach
            | Self::FreightCar
            | Self::PassengerCoachA
            | Self::PassengerCoachB
            | Self::PassengerCoachC
            | Self::FreightCarA
            | Self::FreightCarB
            | Self::FreightCarC => VehicleDomain::Rail,
            Self::Sedan | Self::Truck | Self::Bus => VehicleDomain::Road,
        }
    }

    pub fn is_locomotive(self) -> bool {
        matches!(self, Self::Br243 | Self::Br96Mallet | Self::V60Diesel)
    }

    /// Reisezugwagen (Standard-Personenwagen und Wagengruppen A/B/C).
    pub fn is_passenger_coach(self) -> bool {
        matches!(
            self,
            Self::PassengerCoach | Self::PassengerCoachA | Self::PassengerCoachB | Self::PassengerCoachC
        )
    }

    /// Güterwagen (Standard-Güterwagen und Wagengruppen A/B/C).
    pub fn is_freight_car(self) -> bool {
        matches!(self, Self::FreightCar | Self::FreightCarA | Self::FreightCarB | Self::FreightCarC)
    }

    /// Wagengruppe nach NEM 103, falls der Wagen einer Gruppe zugeordnet ist.
    pub fn wagon_group(self) -> Option<WagonGroup> {
        match self {
            Self::PassengerCoachA | Self::FreightCarA => Some(WagonGroup::A),
            Self::PassengerCoachB | Self::FreightCarB => Some(WagonGroup::B),
            Self::PassengerCoachC | Self::FreightCarC => Some(WagonGroup::C),
            _ => None,
        }
    }

    /// Kurzbezeichnung für Zugzusammenstellungs-Chips.
    pub fn short_label(self, is_de: bool) -> String {
        let base = if self.is_passenger_coach() {
            if is_de { "Pers." } else { "Coach" }
        } else if self.is_freight_car() {
            if is_de { "Güter" } else { "Frt" }
        } else {
            "Car"
        };
        match self.wagon_group() {
            Some(g) => format!("{base}{}", g.letter()),
            None => base.to_string(),
        }
    }

    pub fn train_loco_kind(self) -> Option<crate::trains_3d::TrainLocoKind> {
        match self {
            Self::Br243 => Some(crate::trains_3d::TrainLocoKind::Br243),
            Self::Br96Mallet => Some(crate::trains_3d::TrainLocoKind::Br96Mallet),
            Self::V60Diesel => Some(crate::trains_3d::TrainLocoKind::V60Diesel),
            _ => None,
        }
    }

    pub fn def(self) -> &'static VehicleCatalogDef {
        VEHICLE_CATALOG
            .iter()
            .find(|d| d.kind == self)
            .unwrap_or(&VEHICLE_CATALOG[0])
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VehicleCatalogDef {
    pub kind: VehicleKind,
    pub name_de: &'static str,
    pub name_en: &'static str,
    pub length_h0_mm: f64,
    pub width_h0_mm: f64,
    pub height_h0_mm: f64,
    pub bogie_half_span_h0_mm: f64,
    pub max_speed_mm_s: f64,
    /// Prototype mass in metric tons (used for consist inertia, rolling resistance & ramp gravity).
    pub mass_tons: f64,
    /// Peak tractive effort in kN (0 for unpowered wagons).
    pub tractive_kn: f64,
    /// Service air/disc brake force in kN.
    pub brake_kn: f64,
    pub default_rgb: [f32; 3],
}

/// Top of the rail head (`ballast_h 5.5 + tie_h 1.6 + rail_h 2.5 = 9.6 mm`) in world coordinates.
pub const RAIL_TOP_Y_MM: f64 = 9.6;
/// Top of road asphalt surface in world coordinates.
pub const ROAD_TOP_Y_MM: f64 = 2.2;

pub const VEHICLE_CATALOG: &[VehicleCatalogDef] = &[
    VehicleCatalogDef {
        kind: VehicleKind::Br243,
        name_de: "E-Lok BR 243",
        name_en: "Electric Loco BR 243",
        length_h0_mm: 191.3,
        width_h0_mm: 34.2,
        height_h0_mm: 44.1,
        bogie_half_span_h0_mm: 48.0,
        max_speed_mm_s: 280.0,
        mass_tons: 82.5,
        tractive_kn: 248.0,
        brake_kn: 175.0,
        default_rgb: [0.49, 0.11, 0.15],
    },
    VehicleCatalogDef {
        kind: VehicleKind::Br96Mallet,
        name_de: "Dampflok BR 96 Mallet",
        name_en: "Steam Loco BR 96 Mallet",
        length_h0_mm: 203.4,
        width_h0_mm: 35.6,
        height_h0_mm: 51.5,
        bogie_half_span_h0_mm: 50.0,
        max_speed_mm_s: 180.0,
        mass_tons: 127.0,
        tractive_kn: 215.0,
        brake_kn: 150.0,
        default_rgb: [0.10, 0.11, 0.13],
    },
    VehicleCatalogDef {
        kind: VehicleKind::V60Diesel,
        name_de: "Diesellok V 60",
        name_en: "Diesel Shunter V 60",
        length_h0_mm: 120.1,
        width_h0_mm: 35.6,
        height_h0_mm: 48.3,
        bogie_half_span_h0_mm: 28.0,
        max_speed_mm_s: 195.0,
        mass_tons: 53.0,
        tractive_kn: 160.0,
        brake_kn: 115.0,
        default_rgb: [0.62, 0.11, 0.14],
    },
    VehicleCatalogDef {
        kind: VehicleKind::PassengerCoach,
        name_de: "Personenwagen",
        name_en: "Passenger Coach",
        length_h0_mm: 264.0,
        width_h0_mm: 32.5,
        height_h0_mm: 46.5,
        bogie_half_span_h0_mm: 92.0,
        max_speed_mm_s: 360.0,
        mass_tons: 45.0,
        tractive_kn: 0.0,
        brake_kn: 52.0,
        default_rgb: [0.10, 0.34, 0.22],
    },
    VehicleCatalogDef {
        kind: VehicleKind::FreightCar,
        name_de: "Gueterwagen",
        name_en: "Freight Car",
        length_h0_mm: 161.0,
        width_h0_mm: 33.5,
        height_h0_mm: 46.0,
        bogie_half_span_h0_mm: 46.0,
        max_speed_mm_s: 240.0,
        mass_tons: 32.0,
        tractive_kn: 0.0,
        brake_kn: 38.0,
        default_rgb: [0.46, 0.21, 0.13],
    },
    VehicleCatalogDef {
        kind: VehicleKind::Sedan,
        name_de: "PKW Limousine",
        name_en: "Passenger Car",
        length_h0_mm: 52.0,
        width_h0_mm: 20.5,
        height_h0_mm: 17.0,
        bogie_half_span_h0_mm: 15.5,
        max_speed_mm_s: 220.0,
        mass_tons: 1.6,
        tractive_kn: 5.5,
        brake_kn: 11.0,
        default_rgb: [0.15, 0.45, 0.85],
    },
    VehicleCatalogDef {
        kind: VehicleKind::Truck,
        name_de: "LKW Lieferwagen",
        name_en: "Delivery Truck",
        length_h0_mm: 96.0,
        width_h0_mm: 27.0,
        height_h0_mm: 34.0,
        bogie_half_span_h0_mm: 30.0,
        max_speed_mm_s: 170.0,
        mass_tons: 12.0,
        tractive_kn: 26.0,
        brake_kn: 58.0,
        default_rgb: [0.85, 0.38, 0.08],
    },
    VehicleCatalogDef {
        kind: VehicleKind::Bus,
        name_de: "Linienbus",
        name_en: "City Bus",
        length_h0_mm: 118.0,
        width_h0_mm: 27.0,
        height_h0_mm: 33.0,
        bogie_half_span_h0_mm: 36.0,
        max_speed_mm_s: 185.0,
        mass_tons: 16.0,
        tractive_kn: 32.0,
        brake_kn: 72.0,
        default_rgb: [0.92, 0.72, 0.10],
    },    VehicleCatalogDef {
        kind: VehicleKind::PassengerCoachA,
        name_de: "Personenwagen Gruppe A (20,0 m)",
        name_en: "Passenger Coach Group A (20.0 m)",
        length_h0_mm: 237.8,
        width_h0_mm: 32.5,
        height_h0_mm: 46.5,
        bogie_half_span_h0_mm: 80.4,
        max_speed_mm_s: 330.0,
        mass_tons: 36.0,
        tractive_kn: 0.0,
        brake_kn: 46.0,
        default_rgb: [0.16, 0.40, 0.28],
    },
    VehicleCatalogDef {
        kind: VehicleKind::PassengerCoachB,
        name_de: "Personenwagen Gruppe B (24,2 m)",
        name_en: "Passenger Coach Group B (24.2 m)",
        length_h0_mm: 286.1,
        width_h0_mm: 32.5,
        height_h0_mm: 46.5,
        bogie_half_span_h0_mm: 98.8,
        max_speed_mm_s: 360.0,
        mass_tons: 41.0,
        tractive_kn: 0.0,
        brake_kn: 50.0,
        default_rgb: [0.11, 0.29, 0.52],
    },
    VehicleCatalogDef {
        kind: VehicleKind::PassengerCoachC,
        name_de: "Personenwagen Gruppe C (27,2 m)",
        name_en: "Passenger Coach Group C (27.2 m)",
        length_h0_mm: 320.6,
        width_h0_mm: 32.5,
        height_h0_mm: 46.5,
        bogie_half_span_h0_mm: 112.0,
        max_speed_mm_s: 380.0,
        mass_tons: 47.0,
        tractive_kn: 0.0,
        brake_kn: 55.0,
        default_rgb: [0.70, 0.13, 0.15],
    },
    VehicleCatalogDef {
        kind: VehicleKind::FreightCarA,
        name_de: "Schiebewandwagen Gruppe A (20,0 m)",
        name_en: "Sliding-Wall Wagon Group A (20.0 m)",
        length_h0_mm: 237.8,
        width_h0_mm: 33.5,
        height_h0_mm: 46.0,
        bogie_half_span_h0_mm: 80.4,
        max_speed_mm_s: 240.0,
        mass_tons: 62.0,
        tractive_kn: 0.0,
        brake_kn: 58.0,
        default_rgb: [0.46, 0.21, 0.13],
    },
    VehicleCatalogDef {
        kind: VehicleKind::FreightCarB,
        name_de: "Rungenwagen Gruppe B (24,2 m)",
        name_en: "Stake Wagon Group B (24.2 m)",
        length_h0_mm: 286.1,
        width_h0_mm: 33.0,
        height_h0_mm: 33.0,
        bogie_half_span_h0_mm: 98.8,
        max_speed_mm_s: 240.0,
        mass_tons: 70.0,
        tractive_kn: 0.0,
        brake_kn: 64.0,
        default_rgb: [0.20, 0.24, 0.30],
    },
    VehicleCatalogDef {
        kind: VehicleKind::FreightCarC,
        name_de: "Containertragwagen Gruppe C (27,2 m)",
        name_en: "Container Flat Wagon Group C (27.2 m)",
        length_h0_mm: 320.6,
        width_h0_mm: 33.0,
        height_h0_mm: 44.0,
        bogie_half_span_h0_mm: 112.0,
        max_speed_mm_s: 260.0,
        mass_tons: 78.0,
        tractive_kn: 0.0,
        brake_kn: 70.0,
        default_rgb: [0.24, 0.27, 0.31],
    },
];

#[derive(Debug, Clone)]
pub struct VehicleRenderPose {
    pub vehicle_id: String,
    pub label: String,
    pub kind: VehicleKind,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading_deg: f64,
    pub pitch_rad: f64,
    pub length_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub gauge_mm: f64,
    pub livery_rgb: [f32; 3],
    pub headlights: bool,
    pub driving_backward: bool,
    pub throttle_pct: f32,
    pub wheel_angle: f32,
    pub pantograph_up: bool,
    pub steam_on: bool,
    pub steam_time: f32,
    pub speed_norm: f32,
    pub mallet_articulation_rad: f32,
}

#[derive(Debug, Clone)]
pub struct VehicleInstance {
    pub id: String,
    pub name: String,
    pub kind: VehicleKind,
    pub domain: VehicleDomain,
    pub piece_id: String,
    pub branch_idx: usize,
    pub dist_mm: f64,
    /// Orientation of the vehicle's physical front (+X) along its current track branch.
    pub forward: bool,
    /// Throttle `0.0..=1.0`.
    pub throttle: f32,
    /// Desired direction (`false` = forward, `true` = reverse; braking smoothly through zero before reversing).
    pub reverse: bool,
    /// Signed model velocity in mm/s along physical orientation (`> 0` forward, `< 0` backward).
    pub velocity_mm_s: f64,
    /// Unsigned speed magnitude in mm/s (for UI/telemetry).
    pub current_speed_mm_s: f64,
    /// Live track grade (%) in current travel direction (positive = uphill).
    pub grade_pct: f64,
    /// Live 3D pitch angle in radians (positive = nose up).
    pub pitch_rad: f64,
    /// Normalized coupler draw/buff strain (`-1.0` compressed, `+1.0` stretched).
    pub coupler_strain: f32,
    /// True when automatic collision avoidance is holding this vehicle behind another train, wagon, or car.
    pub blocked_ahead: bool,
    /// True when holding at an approaching `Hp0` red signal.
    pub stopped_at_signal: bool,
    /// True when under an `Hp2` caution aspect (45% speed limit).
    pub caution_speed_limit: bool,
    /// Automatic Pendelzug / shuttle mode toggle (reverse & dwell automatically at track ends / signals).
    pub shuttle_enabled: bool,
    /// Configurable dwell duration at shuttle endpoints in seconds.
    pub shuttle_dwell_s: f64,
    /// Active remaining dwell countdown before reversing in shuttle mode.
    pub shuttle_wait_remaining_s: f64,
    /// Memorized cruise throttle restored when departing after shuttle dwell.
    pub shuttle_cruise_throttle: f32,
    /// Optional automatic A ↔ B train line timetable (*Linienplan*).
    pub line_plan: Option<TrainLinePlan>,
    pub headlights: bool,
    pub wheel_angle: f32,
    pub pantograph_up: bool,
    pub steam_on: bool,
    pub steam_time: f32,
    pub mallet_articulation_rad: f32,
    pub livery_rgb: [f32; 3],
    pub coupled_cars: Vec<VehicleKind>,
    /// Remaining cooldown seconds after uncoupling so a moving train clears the uncoupler safely.
    pub uncouple_cooldown_s: f64,
    pub world_x: f64,
    pub world_y: f64,
    pub world_z: f64,
    pub heading_deg: f64,
    path_history: Vec<(String, usize)>,
    cached_poses: Vec<VehicleRenderPose>,
}

impl VehicleInstance {
    /// Returns the lead vehicle's cached bogie-aligned render pose (including track-matched scale and gauge).
    pub fn lead_pose(&self) -> Option<&VehicleRenderPose> {
        self.cached_poses.first()
    }

    /// Total consist mass in metric tons (locomotive + coupled wagons).
    pub fn total_mass_tons(&self) -> f64 {
        self.kind.def().mass_tons
            + self.coupled_cars.iter().map(|w| w.def().mass_tons).sum::<f64>()
    }

    /// Prototype scale speed in km/h (H0 1:87 normalized by scale ratio).
    pub fn scale_speed_kmh(&self, scale: &str) -> f64 {
        let sf = scale_factor_from_h0(scale).max(0.1);
        (self.current_speed_mm_s / sf) * 0.087 * 3.6
    }
}

#[derive(Clone)]
struct CachedVehicleMesh3D {
    fingerprint: u64,
    version: u64,
    mesh: std::sync::Arc<crate::viewer3d::SceneMesh3D>,
}

impl std::fmt::Debug for CachedVehicleMesh3D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachedVehicleMesh3D")
            .field("fingerprint", &self.fingerprint)
            .field("version", &self.version)
            .finish()
    }
}

pub(super) type RigidVehicleProtoKey = (u8, i32, i32, i32, i32, [u8; 3], bool, bool);
pub(super) type RigidVehicleProtoVal = (
    std::sync::Arc<Vec<Vertex3D>>,
    std::sync::Arc<Vec<u32>>,
);

#[derive(Debug, Clone, Default)]
pub struct VehicleSimState {
    pub running: bool,
    pub vehicles: Vec<VehicleInstance>,
    pub selected_vehicle_id: Option<String>,
    pub turnout_states: HashMap<String, usize>,
    pub turnout_version: u64,
    pub turntable_angles_deg: HashMap<String, f64>,
    pub turntable_targets_deg: HashMap<String, f64>,
    pub transfer_offsets_mm: HashMap<String, f64>,
    pub transfer_targets_mm: HashMap<String, f64>,
    pub bridge_mesh_version: u64,
    /// Momentary active pulse timers (seconds remaining) for uncoupler tracks (e.g. Maerklin 24997).
    pub uncoupler_timers: HashMap<String, f64>,
    /// Uncoupler tracks latched in continuous Auto-Uncouple mode.
    pub armed_uncouplers: HashSet<String>,
    /// Signal aspect per track piece (`Hp0`, `Hp1`, `Hp2`; defaults to `Hp1`).
    pub signal_states: HashMap<String, SignalAspect>,
    pub signal_version: u64,
    /// When enabled, signals drop to `Hp0` while their block is occupied and restore `Hp1` when clear.
    pub auto_block_signals: bool,
    pub auto_protected_signals: HashSet<String>,
    /// Saved Stellwerk routes (*Fahrstraßen*) and active locked route snapshots.
    pub routes: Vec<SavedRoute>,
    pub active_routes: Vec<SavedRoute>,
    /// Auto-detected same-height road/rail level crossings and their active gate states.
    pub level_crossings: Vec<level_crossings::LevelCrossing>,
    pub crossing_closed: Vec<bool>,
    /// Optional manual dispatcher overrides per crossing key (`rail_piece_id:road_piece_id`):
    /// `Some(true)` = forced closed (Bü 1), `Some(false)` = forced open (Bü 0), absent = Auto.
    pub crossing_overrides: HashMap<String, bool>,
    pub crossing_flash_time: f64,
    crossings_layout_version: u64,
    crossings_initialized: bool,
    crossings_state_sig: Option<u64>,
    next_seq: u64,
    mesh_3d_version: u64,
    cached_mesh_3d: Option<CachedVehicleMesh3D>,
    /// Render-only filter (object type panel): hide rail / road vehicles in 2D and 3D.
    /// Has no effect on the simulation.
    pub hide_rail_vehicles: bool,
    pub hide_road_vehicles: bool,
    /// Render-only: hide level-crossing decorations (deck, gates, lights) because tracks or
    /// roads are hidden. Crossing logic and gate states keep running.
    pub hide_level_crossings: bool,
    rigid_vehicle_protos: HashMap<RigidVehicleProtoKey, RigidVehicleProtoVal>,
    pose_mesh_cache: HashMap<u64, (Vec<Vertex3D>, Vec<u32>)>,
}

impl VehicleSimState {
    /// Returns true if `piece` belongs strictly to `domain` (`Rail` on rail tracks, `Road` on streets).
    pub fn piece_matches_domain(
        catalogs: &[Catalog],
        piece: &railbench_core::types::TrackPiece,
        domain: VehicleDomain,
    ) -> bool {
        let is_road = is_road_id(catalogs, &piece.catalog_id);
        if is_road != (domain == VehicleDomain::Road) {
            return false;
        }
        if domain == VehicleDomain::Road {
            if let Some(e) = find_entry(catalogs, &piece.catalog_id) {
                if matches!(e.kind.as_str(), "turntable" | "transfer-table") {
                    return false;
                }
            }
        }
        true
    }

    /// Removes any vehicle whose current piece no longer exists or belongs to the wrong domain,
    /// and prunes stale `path_history` entries.
    pub fn sanitize_for_layout(&mut self, layout: &Layout, catalogs: &[Catalog]) {
        let before = self.vehicles.len();
        self.vehicles.retain_mut(|v| {
            let Some(piece) = layout.pieces.iter().find(|p| p.id == v.piece_id) else {
                return false;
            };
            if !Self::piece_matches_domain(catalogs, piece, v.domain) {
                return false;
            }
            v.path_history.retain(|(pid, _)| {
                layout
                    .pieces
                    .iter()
                    .find(|p| p.id == *pid)
                    .is_some_and(|p| Self::piece_matches_domain(catalogs, p, v.domain))
            });
            true
        });
        if self.vehicles.len() != before {
            self.cached_mesh_3d = None;
            if let Some(ref sel) = self.selected_vehicle_id {
                if !self.vehicles.iter().any(|v| &v.id == sel) {
                    self.selected_vehicle_id = self.vehicles.first().map(|v| v.id.clone());
                }
            } else {
                self.selected_vehicle_id = self.vehicles.first().map(|v| v.id.clone());
            }
            if self.vehicles.is_empty() {
                self.running = false;
            }
        }
    }

    pub fn spawn_vehicle(
        &mut self,
        layout: &Layout,
        catalogs: &[Catalog],
        kind: VehicleKind,
        preferred_piece_id: Option<&str>,
    ) -> Result<String, String> {
        let domain = kind.domain();
        let want_road = domain == VehicleDomain::Road;
        let is_piece_visible = |piece: &railbench_core::types::TrackPiece| -> bool {
            let lid = piece.layer_id.as_deref().unwrap_or("layer-1");
            layout
                .layers
                .as_ref()
                .and_then(|ls| ls.iter().find(|l| l.id == lid))
                .is_none_or(|l| l.visible)
        };
        let target_piece = preferred_piece_id
            .and_then(|pid| layout.pieces.iter().find(|p| p.id == pid))
            .filter(|p| Self::piece_matches_domain(catalogs, p, domain) && p.connectors.len() >= 2)
            .or_else(|| {
                layout
                    .pieces
                    .iter()
                    .find(|p| {
                        is_piece_visible(p)
                            && Self::piece_matches_domain(catalogs, p, domain)
                            && p.connectors.len() >= 2
                    })
                    .or_else(|| {
                        layout
                            .pieces
                            .iter()
                            .find(|p| {
                                Self::piece_matches_domain(catalogs, p, domain)
                                    && p.connectors.len() >= 2
                            })
                    })
            });

        let Some(piece) = target_piece else {
            return Err(if want_road {
                "Place at least one street piece first.".into()
            } else {
                "Place at least one track piece first.".into()
            });
        };

        self.next_seq += 1;
        let id = format!("veh-{}", self.next_seq);
        let def = kind.def();
        let entry = find_entry(catalogs, &piece.catalog_id);
        let branches = sample_active_piece_branches(
            piece,
            entry,
            &self.turntable_angles_deg,
            &self.transfer_offsets_mm,
        );
        let br = branches.first().map(|v| v.as_slice()).unwrap_or(&[]);
        let mid = polyline_length(br) * 0.5;

        let mut veh = VehicleInstance {
            id: id.clone(),
            name: format!("{} #{}", def.name_en, self.next_seq),
            kind,
            domain,
            piece_id: piece.id.clone(),
            branch_idx: 0,
            dist_mm: mid,
            forward: true,
            throttle: 0.0,
            reverse: false,
            velocity_mm_s: 0.0,
            current_speed_mm_s: 0.0,
            grade_pct: 0.0,
            pitch_rad: 0.0,
            coupler_strain: 0.0,
            blocked_ahead: false,
            stopped_at_signal: false,
            caution_speed_limit: false,
            shuttle_enabled: false,
            shuttle_dwell_s: 4.0,
            shuttle_wait_remaining_s: 0.0,
            shuttle_cruise_throttle: 0.45,
            line_plan: None,
            headlights: true,
            wheel_angle: 0.0,
            pantograph_up: true,
            steam_on: true,
            steam_time: 0.0,
            mallet_articulation_rad: 0.0,
            livery_rgb: def.default_rgb,
            coupled_cars: Vec::new(),
            uncouple_cooldown_s: 0.0,
            world_x: 0.0,
            world_y: 0.0,
            world_z: 0.0,
            heading_deg: 0.0,
            path_history: vec![(piece.id.clone(), 0)],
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
        self.selected_vehicle_id = Some(id.clone());
        Ok(id)
    }

    pub fn remove_vehicle(&mut self, id: &str) {
        self.vehicles.retain(|v| v.id != id);
        if self.selected_vehicle_id.as_deref() == Some(id) {
            self.selected_vehicle_id = self.vehicles.first().map(|v| v.id.clone());
        }
    }

    pub fn clear_all(&mut self) {
        self.vehicles.clear();
        self.selected_vehicle_id = None;
        self.running = false;
        self.signal_states.clear();
        self.signal_version = 0;
        self.auto_block_signals = false;
        self.auto_protected_signals.clear();
        self.routes.clear();
        self.active_routes.clear();
    }

    pub fn signal_aspect(&self, piece_id: &str) -> SignalAspect {
        self.signal_states.get(piece_id).copied().unwrap_or(SignalAspect::Hp1)
    }

    pub fn set_signal_aspect(&mut self, piece_id: &str, aspect: SignalAspect) {
        self.auto_protected_signals.remove(piece_id);
        let cur = self.signal_aspect(piece_id);
        if cur != aspect {
            if aspect == SignalAspect::Hp1 {
                self.signal_states.remove(piece_id);
            } else {
                self.signal_states.insert(piece_id.to_string(), aspect);
            }
            self.signal_version = self.signal_version.wrapping_add(1);
        }
    }

    pub fn cycle_signal(&mut self, piece_id: &str) -> SignalAspect {
        let next = self.signal_aspect(piece_id).cycle();
        self.set_signal_aspect(piece_id, next);
        next
    }

    pub fn emergency_stop_all(&mut self) {
        for v in &mut self.vehicles {
            v.throttle = 0.0;
            v.velocity_mm_s = 0.0;
            v.current_speed_mm_s = 0.0;
            v.coupler_strain = -1.0;
        }
    }

    pub fn toggle_turnout(&mut self, piece_id: &str, branch_count: usize) {
        let count = branch_count.max(2);
        let cur = self.turnout_states.entry(piece_id.to_string()).or_insert(0);
        *cur = (*cur + 1) % count;
        self.turnout_version = self.turnout_version.wrapping_add(1);
    }

    pub fn add_wagon(&mut self, vehicle_id: &str, wagon: VehicleKind, layout: &Layout, catalogs: &[Catalog]) {
        if let Some(v) = self.vehicles.iter_mut().find(|v| v.id == vehicle_id) {
            if v.kind.is_locomotive() && v.coupled_cars.len() < 8 {
                v.coupled_cars.push(wagon);
                recompute_vehicle_poses(
                    v,
                    layout,
                    catalogs,
                    &self.turnout_states,
                    &self.turntable_angles_deg,
                    &self.transfer_offsets_mm,
                );
            }
        }
    }

    pub fn remove_last_wagon(&mut self, vehicle_id: &str, layout: &Layout, catalogs: &[Catalog]) {
        if let Some(v) = self.vehicles.iter_mut().find(|v| v.id == vehicle_id) {
            if v.coupled_cars.pop().is_some() {
                recompute_vehicle_poses(
                    v,
                    layout,
                    catalogs,
                    &self.turnout_states,
                    &self.turntable_angles_deg,
                    &self.transfer_offsets_mm,
                );
            }
        }
    }

    pub fn remove_wagon_at(
        &mut self,
        vehicle_id: &str,
        wagon_idx: usize,
        layout: &Layout,
        catalogs: &[Catalog],
    ) {
        if let Some(v) = self.vehicles.iter_mut().find(|v| v.id == vehicle_id) {
            if wagon_idx < v.coupled_cars.len() {
                v.coupled_cars.remove(wagon_idx);
                recompute_vehicle_poses(
                    v,
                    layout,
                    catalogs,
                    &self.turnout_states,
                    &self.turntable_angles_deg,
                    &self.transfer_offsets_mm,
                );
            }
        }
    }

    /// Sets the render-only vehicle filter from the visible domains `(rail, road)`.
    pub fn set_render_filter(&mut self, show_rail: bool, show_road: bool) {
        self.hide_rail_vehicles = !show_rail;
        self.hide_road_vehicles = !show_road;
    }

    /// Hides/shows level-crossing decorations (render only).
    pub fn set_level_crossings_rendered(&mut self, rendered: bool) {
        self.hide_level_crossings = !rendered;
    }

    /// True if vehicles of this kind are drawn (render filter only, simulation unaffected).
    #[inline]
    pub fn is_kind_rendered(&self, kind: VehicleKind) -> bool {
        match kind.domain() {
            VehicleDomain::Rail => !self.hide_rail_vehicles,
            VehicleDomain::Road => !self.hide_road_vehicles,
        }
    }

    /// Returns cached track-following bogie poses for all active vehicles & coupled consist wagons.
    pub fn all_render_poses(&self, _scale: &str) -> Vec<VehicleRenderPose> {
        let mut out = Vec::with_capacity(self.vehicles.len() * 2);
        for v in &self.vehicles {
            out.extend(v.cached_poses.iter().cloned());
        }
        out
    }

    pub fn sync_level_crossings(
        &mut self,
        layout: &Layout,
        catalogs: &[Catalog],
        layout_version: u64,
    ) {
        if !self.crossings_initialized || self.crossings_layout_version != layout_version {
            self.level_crossings = level_crossings::detect_level_crossings(layout, catalogs);
            self.crossing_closed.resize(self.level_crossings.len(), false);
            self.crossings_layout_version = layout_version;
            self.crossings_initialized = true;
            self.crossings_state_sig = None;
        }
    }

    pub fn crossing_key(c: &level_crossings::LevelCrossing) -> String {
        format!("{}:{}", c.rail_piece_id, c.road_piece_id)
    }

    pub fn crossing_override(&self, idx: usize) -> Option<bool> {
        let c = self.level_crossings.get(idx)?;
        self.crossing_overrides.get(&Self::crossing_key(c)).copied()
    }

    pub fn set_crossing_override(
        &mut self,
        idx: usize,
        ov: Option<bool>,
        layout: &Layout,
        catalogs: &[Catalog],
    ) {
        let Some(c) = self.level_crossings.get(idx) else {
            return;
        };
        let key = Self::crossing_key(c);
        match ov {
            Some(val) => {
                self.crossing_overrides.insert(key, val);
            }
            None => {
                self.crossing_overrides.remove(&key);
            }
        }
        self.crossings_state_sig = None;
        self.update_crossing_states(layout, catalogs);
    }

    pub fn cycle_crossing_override(&mut self, idx: usize, layout: &Layout, catalogs: &[Catalog]) {
        let next = match self.crossing_override(idx) {
            None => Some(true),
            Some(true) => Some(false),
            Some(false) => None,
        };
        self.set_crossing_override(idx, next, layout, catalogs);
    }

    pub fn set_all_crossings_auto(&mut self, layout: &Layout, catalogs: &[Catalog]) {
        if !self.crossing_overrides.is_empty() {
            self.crossing_overrides.clear();
            self.crossings_state_sig = None;
            self.update_crossing_states(layout, catalogs);
        }
    }

    pub fn set_all_signals_aspect(&mut self, layout: &Layout, aspect: SignalAspect) {
        let mut changed = false;
        for p in &layout.pieces {
            if p.has_signal == Some(true) {
                let prev = self.signal_aspect(&p.id);
                if prev != aspect {
                    self.signal_states.insert(p.id.clone(), aspect);
                    changed = true;
                }
            }
        }
        if changed {
            self.signal_version = self.signal_version.wrapping_add(1);
            self.crossings_state_sig = None;
        }
    }

    pub fn update_crossing_states(&mut self, layout: &Layout, catalogs: &[Catalog]) {
        if !self.crossings_initialized {
            self.level_crossings = level_crossings::detect_level_crossings(layout, catalogs);
            self.crossings_initialized = true;
            self.crossings_state_sig = None;
        }
        if self.level_crossings.is_empty() {
            self.crossing_closed.clear();
            return;
        }
        if self.vehicles.is_empty() && self.crossing_overrides.is_empty() {
            if self.crossing_closed.len() != self.level_crossings.len()
                || self.crossing_closed.iter().any(|&c| c)
            {
                self.crossing_closed.clear();
                self.crossing_closed.resize(self.level_crossings.len(), false);
            }
            self.crossings_state_sig = None;
            return;
        }
        // Memoize crossing safety evaluation so idle/hover repaints skip per-frame BFS graph walks
        let state_sig = {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            let mut h = DefaultHasher::new();
            self.crossings_layout_version.hash(&mut h);
            self.signal_version.hash(&mut h);
            self.crossing_overrides.len().hash(&mut h);
            for c in &self.level_crossings {
                self.crossing_overrides.get(&Self::crossing_key(c)).hash(&mut h);
            }
            self.vehicles.len().hash(&mut h);
            for v in &self.vehicles {
                if v.domain != VehicleDomain::Rail {
                    continue;
                }
                v.piece_id.hash(&mut h);
                v.branch_idx.hash(&mut h);
                (v.dist_mm.round() as i64).hash(&mut h);
                (v.velocity_mm_s.round() as i64).hash(&mut h);
                v.forward.hash(&mut h);
                v.reverse.hash(&mut h);
                v.coupled_cars.len().hash(&mut h);
            }
            h.finish()
        };
        if self.crossings_state_sig == Some(state_sig)
            && self.crossing_closed.len() == self.level_crossings.len()
        {
            return;
        }
        self.crossings_state_sig = Some(state_sig);
        self.crossing_closed.clear();
        self.crossing_closed.reserve(self.level_crossings.len());
        for c in &self.level_crossings {
            let key = Self::crossing_key(c);
            let closed = if let Some(&ov) = self.crossing_overrides.get(&key) {
                ov
            } else {
                level_crossings::evaluate_crossing_closed(
                    c,
                    layout,
                    catalogs,
                    &self.vehicles,
                    &self.signal_states,
                )
            };
            self.crossing_closed.push(closed);
        }
    }

    pub fn has_closed_crossing(&self) -> bool {
        self.crossing_closed.iter().any(|&c| c)
    }

}
