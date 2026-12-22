//! 3D mesh generation & GPU-instanced caching for active rail and road vehicles.
//!
//! Flat rigid vehicles (cars, trucks, buses, passenger/freight wagons) are built once in
//! local space and submitted via hardware GPU instancing (`InstancedTrackPrototype3D`),
//! while animated locomotives and pitched vehicles are cached per individual pose so
//! stationary trains are never rebuilt on the CPU.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::viewer3d::{Instance3D, InstancedTrackPrototype3D, SceneMesh3D, Vertex3D};

use super::{
    level_crossings, CachedVehicleMesh3D, RigidVehicleProtoKey, VehicleDomain, VehicleSimState,
    RAIL_TOP_Y_MM, ROAD_TOP_Y_MM,
};

impl VehicleSimState {
    pub(super) fn visual_mesh_fingerprint(&self, scale: &str) -> u64 {
        let mut h = DefaultHasher::new();
        scale.hash(&mut h);
        self.crossing_closed.hash(&mut h);
        self.hide_rail_vehicles.hash(&mut h);
        self.hide_road_vehicles.hash(&mut h);
        self.hide_level_crossings.hash(&mut h);
        if self.has_closed_crossing() {
            let phase = ((self.crossing_flash_time * 2.4) as u64) & 1;
            phase.hash(&mut h);
        }
        self.vehicles.len().hash(&mut h);
        for v in &self.vehicles {
            v.id.hash(&mut h);
            (v.kind as u8).hash(&mut h);
            v.headlights.hash(&mut h);
            v.reverse.hash(&mut h);
            (v.velocity_mm_s < -1.0).hash(&mut h);
            v.pantograph_up.hash(&mut h);
            v.steam_on.hash(&mut h);
            v.wheel_angle.to_bits().hash(&mut h);
            v.steam_time.to_bits().hash(&mut h);
            v.mallet_articulation_rad.to_bits().hash(&mut h);
            for c in v.livery_rgb {
                c.to_bits().hash(&mut h);
            }
            v.cached_poses.len().hash(&mut h);
            for p in &v.cached_poses {
                (p.kind as u8).hash(&mut h);
                p.x.to_bits().hash(&mut h);
                p.y.to_bits().hash(&mut h);
                p.z.to_bits().hash(&mut h);
                p.heading_deg.to_bits().hash(&mut h);
                p.pitch_rad.to_bits().hash(&mut h);
                p.length_mm.to_bits().hash(&mut h);
                p.width_mm.to_bits().hash(&mut h);
                p.height_mm.to_bits().hash(&mut h);
                p.gauge_mm.to_bits().hash(&mut h);
                p.headlights.hash(&mut h);
                p.driving_backward.hash(&mut h);
                p.wheel_angle.to_bits().hash(&mut h);
                p.pantograph_up.hash(&mut h);
                p.steam_on.hash(&mut h);
                p.steam_time.to_bits().hash(&mut h);
                p.speed_norm.to_bits().hash(&mut h);
                p.mallet_articulation_rad.to_bits().hash(&mut h);
                for c in p.livery_rgb {
                    c.to_bits().hash(&mut h);
                }
            }
        }
        h.finish()
    }

    /// Returns a cached `(version, Arc<SceneMesh3D>)` for all active vehicles, using hardware
    /// GPU instancing for flat rigid vehicles (cars, trucks, buses, wagons) and per-pose caching
    /// for animated/pitched locomotives so stationary vehicles are never rebuilt on CPU.
    pub fn get_or_build_vehicles_mesh_3d(
        &mut self,
        scale: &str,
    ) -> Option<(u64, Arc<SceneMesh3D>)> {
        if self.vehicles.is_empty() && (!self.has_closed_crossing() || self.hide_level_crossings) {
            self.cached_mesh_3d = None;
            self.pose_mesh_cache.clear();
            return None;
        }
        let fp = self.visual_mesh_fingerprint(scale);
        if let Some(ref cached) = self.cached_mesh_3d {
            if cached.fingerprint == fp {
                return Some((cached.version, Arc::clone(&cached.mesh)));
            }
        }
        let scene_mesh = self.build_vehicles_scene_mesh_3d();
        if scene_mesh.triangle_count() == 0 {
            self.cached_mesh_3d = None;
            return None;
        }
        self.mesh_3d_version = self.mesh_3d_version.wrapping_add(1).max(1);
        let ver = self.mesh_3d_version;
        let mesh = Arc::new(scene_mesh);
        self.cached_mesh_3d = Some(CachedVehicleMesh3D {
            fingerprint: fp,
            version: ver,
            mesh: Arc::clone(&mesh),
        });
        Some((ver, mesh))
    }

    fn build_vehicles_scene_mesh_3d(&mut self) -> SceneMesh3D {
        let mut verts = Vec::<Vertex3D>::new();
        let mut idxs = Vec::<u32>::new();
        let mut instanced_groups: HashMap<RigidVehicleProtoKey, Vec<Instance3D>> = HashMap::new();
        let mut active_pose_keys = HashSet::<u64>::new();

        for p in self.vehicles.iter().flat_map(|v| v.cached_poses.iter()) {
            if !self.is_kind_rendered(p.kind) {
                continue;
            }
            let (y_off, extra_pitch) = if p.kind.domain() == VehicleDomain::Rail {
                (RAIL_TOP_Y_MM, 0.0)
            } else {
                let (ramp_y, ramp_pitch) = level_crossings::level_crossing_road_surface_offset(
                    p.x,
                    p.y,
                    p.z,
                    p.heading_deg.to_radians(),
                    &self.level_crossings,
                );
                (ROAD_TOP_Y_MM + ramp_y, ramp_pitch)
            };
            let origin = [p.x as f32, (p.z + y_off) as f32, p.y as f32];
            let total_pitch = (p.pitch_rad + extra_pitch) as f32;
            let heading_rad = (p.heading_deg as f32).to_radians();

            // Rigid flat vehicles (cars, trucks, buses, wagons) use GPU hardware instancing
            if p.kind.train_loco_kind().is_none() && total_pitch.abs() < 1e-4 {
                let key: RigidVehicleProtoKey = (
                    p.kind as u8,
                    (p.length_mm * 10.0).round() as i32,
                    (p.height_mm * 10.0).round() as i32,
                    (p.width_mm * 10.0).round() as i32,
                    (p.gauge_mm * 10.0).round() as i32,
                    [
                        (p.livery_rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                        (p.livery_rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                        (p.livery_rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                    ],
                    p.headlights,
                    p.driving_backward,
                );
                self.rigid_vehicle_protos.entry(key).or_insert_with(|| {
                    let mut pv = Vec::with_capacity(1024);
                    let mut pi = Vec::with_capacity(1800);
                    crate::models3d_mesh::push_vehicle_3d(
                        &mut pv,
                        &mut pi,
                        p.kind.id(),
                        [0.0, 0.0, 0.0],
                        0.0,
                        0.0,
                        [p.length_mm as f32, p.height_mm as f32, p.width_mm as f32],
                        p.gauge_mm as f32,
                        p.livery_rgb,
                        p.headlights,
                        p.driving_backward,
                    );
                    (Arc::new(pv), Arc::new(pi))
                });
                instanced_groups
                    .entry(key)
                    .or_default()
                    .push(Instance3D {
                        pos_rot: [origin[0], origin[1], origin[2], heading_rad],
                        tint_w: [0.0; 4],
                    });
                continue;
            }

            // Per-pose mesh caching for locomotives and pitched vehicles so stationary trains skip CPU rebuilds
            let mut h = DefaultHasher::new();
            (p.kind as u8).hash(&mut h);
            for f in [
                origin[0],
                origin[1],
                origin[2],
                heading_rad,
                total_pitch,
                p.length_mm as f32,
                p.height_mm as f32,
                p.width_mm as f32,
                p.gauge_mm as f32,
                p.livery_rgb[0],
                p.livery_rgb[1],
                p.livery_rgb[2],
                p.wheel_angle,
                p.steam_time,
                p.speed_norm,
                p.mallet_articulation_rad,
            ] {
                f.to_bits().hash(&mut h);
            }
            p.headlights.hash(&mut h);
            p.driving_backward.hash(&mut h);
            p.pantograph_up.hash(&mut h);
            p.steam_on.hash(&mut h);
            let pkey = h.finish();
            active_pose_keys.insert(pkey);

            let (pv, pi) = self.pose_mesh_cache.entry(pkey).or_insert_with(|| {
                let mut mv = Vec::with_capacity(2048);
                let mut mi = Vec::with_capacity(3600);
                if let Some(loco_kind) = p.kind.train_loco_kind() {
                    crate::trains_3d::push_locomotive_3d(
                        &mut mv,
                        &mut mi,
                        loco_kind,
                        crate::trains_3d::TrainPose {
                            pos: origin,
                            yaw_rad: heading_rad,
                            pitch_rad: total_pitch,
                            scale: (p.gauge_mm / 16.5).max(0.25) as f32,
                        },
                        crate::trains_3d::LocoAnimState {
                            wheel_angle: p.wheel_angle,
                            forward_lights: !p.driving_backward,
                            headlights_on: p.headlights,
                            pantograph_up: p.pantograph_up,
                            steam_on: p.steam_on,
                            steam_time: p.steam_time,
                            speed_norm: p.speed_norm,
                            mallet_articulation_rad: p.mallet_articulation_rad,
                        },
                    );
                } else {
                    crate::models3d_mesh::push_vehicle_3d(
                        &mut mv,
                        &mut mi,
                        p.kind.id(),
                        origin,
                        heading_rad,
                        total_pitch,
                        [p.length_mm as f32, p.height_mm as f32, p.width_mm as f32],
                        p.gauge_mm as f32,
                        p.livery_rgb,
                        p.headlights,
                        p.driving_backward,
                    );
                }
                (mv, mi)
            });

            let base = verts.len() as u32;
            verts.extend_from_slice(pv);
            idxs.extend(pi.iter().map(|&idx| base + idx));
        }

        self.pose_mesh_cache.retain(|k, _| active_pose_keys.contains(k));
        if self.rigid_vehicle_protos.len() > 64 {
            self.rigid_vehicle_protos
                .retain(|k, _| instanced_groups.contains_key(k));
        }

        if !self.hide_level_crossings {
            level_crossings::push_level_crossing_lights_3d(
                &mut verts,
                &mut idxs,
                &self.level_crossings,
                &self.crossing_closed,
                self.crossing_flash_time,
            );
        }

        let mut scene_mesh = SceneMesh3D::from_raw(verts, idxs);
        scene_mesh.instanced_tracks = instanced_groups
            .into_iter()
            .filter_map(|(k, instances)| {
                let (pv, pi) = self.rigid_vehicle_protos.get(&k)?;
                if pi.is_empty() || instances.is_empty() {
                    return None;
                }
                Some(InstancedTrackPrototype3D {
                    catalog_id: format!("veh-{}", k.0),
                    vertices: Arc::clone(pv),
                    indices: Arc::clone(pi),
                    instances,
                })
            })
            .collect();
        scene_mesh
    }

    /// Generates combined 3D vertex/index mesh for all active vehicles & coupled wagons,
    /// including authentic ramp/helix 3D pitch, exact railhead height, and gauge-matched wheelsets.
    pub fn build_vehicles_mesh_3d(&self, _scale: &str) -> (Vec<Vertex3D>, Vec<u32>) {
        let pose_count: usize = self.vehicles.iter().map(|v| v.cached_poses.len()).sum();
        let mut verts = Vec::with_capacity(pose_count * 2048);
        let mut idxs = Vec::with_capacity(pose_count * 3600);
        for p in self.vehicles.iter().flat_map(|v| v.cached_poses.iter()) {
            if !self.is_kind_rendered(p.kind) {
                continue;
            }
            let (y_off, extra_pitch) = if p.kind.domain() == VehicleDomain::Rail {
                (RAIL_TOP_Y_MM, 0.0)
            } else {
                let (ramp_y, ramp_pitch) = level_crossings::level_crossing_road_surface_offset(
                    p.x,
                    p.y,
                    p.z,
                    p.heading_deg.to_radians(),
                    &self.level_crossings,
                );
                (ROAD_TOP_Y_MM + ramp_y, ramp_pitch)
            };
            let origin = [p.x as f32, (p.z + y_off) as f32, p.y as f32];
            if let Some(loco_kind) = p.kind.train_loco_kind() {
                crate::trains_3d::push_locomotive_3d(
                    &mut verts,
                    &mut idxs,
                    loco_kind,
                    crate::trains_3d::TrainPose {
                        pos: origin,
                        yaw_rad: (p.heading_deg as f32).to_radians(),
                        pitch_rad: (p.pitch_rad + extra_pitch) as f32,
                        scale: (p.gauge_mm / 16.5).max(0.25) as f32,
                    },
                    crate::trains_3d::LocoAnimState {
                        wheel_angle: p.wheel_angle,
                        forward_lights: !p.driving_backward,
                        headlights_on: p.headlights,
                        pantograph_up: p.pantograph_up,
                        steam_on: p.steam_on,
                        steam_time: p.steam_time,
                        speed_norm: p.speed_norm,
                        mallet_articulation_rad: p.mallet_articulation_rad,
                    },
                );
            } else {
                crate::models3d_mesh::push_vehicle_3d(
                    &mut verts,
                    &mut idxs,
                    p.kind.id(),
                    origin,
                    (p.heading_deg as f32).to_radians(),
                    (p.pitch_rad + extra_pitch) as f32,
                    [p.length_mm as f32, p.height_mm as f32, p.width_mm as f32],
                    p.gauge_mm as f32,
                    p.livery_rgb,
                    p.headlights,
                    p.driving_backward,
                );
            }
        }
        if !self.hide_level_crossings {
            level_crossings::push_level_crossing_lights_3d(
                &mut verts,
                &mut idxs,
                &self.level_crossings,
                &self.crossing_closed,
                self.crossing_flash_time,
            );
        }
        (verts, idxs)
    }
}
