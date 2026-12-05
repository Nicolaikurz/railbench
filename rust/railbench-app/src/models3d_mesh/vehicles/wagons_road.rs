use super::{
    half_gauge_local, push_buffers_and_coupler, push_curved_roof, push_detailed_bogie,
    push_flanged_wheelset,
};
use crate::models3d_mesh::{Mat, ModelBuilder, PrimBuilder};
use crate::viewer3d::Vertex3D;

// ============================================================================
//  4. DB UIC-X EXPRESS PASSENGER COACH (26.4m m-Wagen Bm 235)
// ============================================================================
#[allow(clippy::too_many_arguments)]
pub(super) fn build_wagon_passenger(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    rot_rad: f32,
    pitch_rad: f32,
    size: [f32; 3],
    gauge_mm: f32,
    livery: u32,
    lights_on: bool,
) {
    const NOM: [f32; 3] = [264.0, 46.5, 32.5];
    let hg = half_gauge_local(size, NOM[2], gauge_mm);
    let mut b = ModelBuilder::new(verts, idxs, origin, rot_rad, size, NOM).with_pitch(pitch_rad);

    let body_m = Mat::matte(livery, 0.38); // RAL 6020 Chromoxidgruen
    let skirt_m = Mat::matte(0x1f2937, 0.60);
    let trim_m = Mat::matte(0xfef3c7, 0.42);
    let roof_m = Mat::metal(0x64748b, 0.48, 0.40);
    let bogie_m = Mat::metal(0x1e293b, 0.54, 0.46);
    let steel_tire = Mat::metal(0xdbe3ec, 0.20, 0.90);
    let alu_m = Mat::metal(0xcbd5e1, 0.24, 0.82);
    let bellows_m = Mat::matte(0x111827, 0.86);
    let win_m = if lights_on {
        Mat::warm_window(0xfde68a, 0.85)
    } else {
        Mat::glass(0x93c5fd)
    };

    // 1) Underframe solebar, battery/heating/brake equipment boxes & 2 Minden-Deutz 36 bogies
    b.rbox([0.0, 10.0, 0.0], [250.0, 3.6, 28.6], bogie_m);
    b.rbox([-22.0, 7.0, 0.0], [34.0, 4.4, 21.5], bogie_m);
    b.rbox([26.0, 7.0, 0.0], [24.0, 4.2, 19.5], bogie_m);
    push_detailed_bogie(&mut b, -88.0, &[-11.5, 11.5], 5.1, hg, bogie_m, bogie_m, steel_tire, alu_m, false);
    push_detailed_bogie(&mut b, 88.0, &[-11.5, 11.5], 5.1, hg, bogie_m, bogie_m, steel_tire, alu_m, false);
    push_buffers_and_coupler(&mut b, 128.0, 10.2, 1.0, bogie_m, bogie_m, steel_tire);
    push_buffers_and_coupler(&mut b, -128.0, 10.2, -1.0, bogie_m, bogie_m, steel_tire);

    // 2) Main coach body (`Schuerze`) + waist trim + rain drip rail
    b.rbox([0.0, 12.2, 0.0], [220.0, 3.2, 31.4], skirt_m);
    b.rbox([0.0, 24.4, 0.0], [224.0, 23.2, 31.2], body_m);
    b.rbox([0.0, 18.8, 0.0], [226.0, 1.3, 31.6], trim_m);
    b.rbox([0.0, 35.8, 0.0], [252.0, 0.85, 31.6], alu_m);

    // 3) Authentic inward-tapered coach ends (`eingezogene Wagenenden`), folding doors & rubber gangways
    for &dir in &[-1.0_f32, 1.0] {
        b.obox([dir * 119.5, 24.2, 0.0], [16.0, 22.8, 28.8], [0.0, 0.0, 0.0], body_m);
        // Recessed pleated rubber gangway bellows (`Gummiwulstuebergang`)
        b.rbox([dir * 129.0, 23.6, 0.0], [5.8, 21.0, 16.5], bellows_m);
        b.rbox([dir * 129.5, 23.6, 0.0], [6.2, 18.5, 13.5], bogie_m);
        for &side in &[-1.0_f32, 1.0] {
            let dz = side * 14.6;
            // Recessed folding entry doors (`Drehfalttueren`), twin entry steps & vertical handrails
            b.rbox([dir * 119.5, 24.0, dz], [9.8, 21.2, 0.5], body_m);
            b.rbox([dir * 119.5, 27.6, dz + side * 0.15], [5.4, 8.2, 0.45], win_m);
            b.rbox([dir * 119.5, 10.8, dz + side * 0.4], [9.2, 1.2, 2.2], alu_m);
            b.cyl_y([dir * 125.0, 22.0, dz + side * 0.45], 0.30, 0.30, 14.0, 8, alu_m);
        }
    }

    // 4) 10 aluminum-framed split passenger compartment windows (`Uebersetzfenster`) + destination board
    for &side in &[-1.0_f32, 1.0] {
        let sz = side * 15.7;
        for k in 0..10 {
            let wx = -94.5 + k as f32 * 21.0;
            b.rbox([wx, 27.2, sz], [14.8, 10.6, 0.55], alu_m);
            b.rbox([wx, 27.2, sz + side * 0.16], [13.2, 9.0, 0.45], win_m);
            // Horizontal upper transom sash bar
            b.rbox([wx, 29.2, sz + side * 0.35], [13.6, 0.55, 0.35], alu_m);
        }
        b.rbox([0.0, 16.0, sz + side * 0.15], [14.0, 2.2, 0.4], trim_m); // Zuglaufschild
    }

    // 5) Arched barrel roof with tapered vestibule ends & 8 Kuckuck roof ventilators
    push_curved_roof(&mut b, 0.0, 36.0, 252.0, 15.6, 5.4, 14, roof_m);
    for k in 0..8 {
        let vx = -87.5 + k as f32 * 25.0;
        b.cyl_y([vx, 41.6, 0.0], 1.75, 1.75, 1.4, 10, roof_m);
    }
}

// ============================================================================
//  5. DB Gbs 254 COVERED FREIGHT BOXCAR (2-Axle UIC Boxcar)
// ============================================================================
#[allow(clippy::too_many_arguments)]
pub(super) fn build_wagon_freight(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    rot_rad: f32,
    pitch_rad: f32,
    size: [f32; 3],
    gauge_mm: f32,
    livery: u32,
) {
    const NOM: [f32; 3] = [161.0, 46.0, 33.5];
    let hg = half_gauge_local(size, NOM[2], gauge_mm);
    let mut b = ModelBuilder::new(verts, idxs, origin, rot_rad, size, NOM).with_pitch(pitch_rad);

    let body_m = Mat::matte(livery, 0.72); // RAL 8012 Rotbraun
    let door_m = Mat::matte(0x572617, 0.68);
    let rib_m = Mat::metal(0x3a1b10, 0.60, 0.35);
    let roof_m = Mat::metal(0x475569, 0.66, 0.32);
    let bogie_m = Mat::metal(0x1e293b, 0.58, 0.45);
    let steel_tire = Mat::metal(0xdbe3ec, 0.20, 0.90);
    let vent_m = Mat::metal(0x94a3b8, 0.46, 0.55);
    let shunter_yel = Mat::matte(0xeab308, 0.45);

    // 1) Heavy UIC steel underframe, brake cylinder & 2 gauge-matched wheelsets with leaf springs
    b.rbox([0.0, 9.8, 0.0], [150.0, 3.8, 28.8], bogie_m);
    b.cyl_x([0.0, 7.0, -4.8], 2.2, 2.2, 24.0, 10, bogie_m);
    let guard_z = hg + 2.3;
    for &wx in &[-46.0_f32, 46.0] {
        push_flanged_wheelset(&mut b, wx, 5.2, hg, steel_tire, bogie_m, bogie_m);
        for &side in &[-1.0_f32, 1.0] {
            // Brake shoes
            b.rbox([wx - 4.4, 5.0, side * hg], [1.4, 3.2, 1.6], bogie_m);
            // W-iron axlebox guard + laminated leaf spring (`Blattfeder`)
            b.rbox([wx, 6.2, side * guard_z], [5.2, 5.4, 1.7], bogie_m);
            b.rbox([wx, 9.0, side * (guard_z + side * 0.2)], [16.0, 1.5, 1.5], bogie_m);
        }
    }
    push_buffers_and_coupler(&mut b, 77.0, 10.2, 1.0, bogie_m, bogie_m, steel_tire);
    push_buffers_and_coupler(&mut b, -77.0, 10.2, -1.0, bogie_m, bogie_m, steel_tire);

    // 4 corner shunter footsteps (`Rangiertritte`) + yellow grab handles (`Rangierergriffe`)
    for &ex in &[-71.5_f32, 71.5] {
        for &side in &[-1.0_f32, 1.0] {
            b.rbox([ex, 6.8, side * 14.8], [7.5, 1.0, 2.6], bogie_m);
            b.cyl_y([ex, 11.8, side * 15.6], 0.34, 0.34, 8.0, 8, shunter_yel);
        }
    }

    // 2) Planked Gbs 254 boxcar body, steel stanchions, corrugated sliding doors & alu louvers
    b.rbox([0.0, 24.2, 0.0], [142.0, 25.0, 31.2], body_m);
    for &side in &[-1.0_f32, 1.0] {
        let sz = side * 15.8;
        for &rx in &[-68.0_f32, -48.0, -24.0, 24.0, 48.0, 68.0] {
            b.rbox([rx, 24.2, sz], [1.7, 24.8, 0.9], rib_m);
        }
        // Central corrugated sliding cargo door + upper/lower roller tracks
        b.rbox([0.0, 23.6, sz + side * 0.3], [32.0, 23.0, 1.1], door_m);
        for &cx in &[-10.0_f32, -5.0, 0.0, 5.0, 10.0] {
            b.rbox([cx, 23.6, sz + side * 0.9], [1.1, 21.5, 0.45], rib_m);
        }
        b.rbox([0.0, 35.6, sz + side * 0.55], [70.0, 1.1, 0.85], bogie_m);
        b.rbox([0.0, 11.8, sz + side * 0.55], [70.0, 1.1, 0.85], bogie_m);
        // Twin corner aluminum ventilation hatches (`Lueftungsklappen`)
        for &vx in &[-58.0_f32, 58.0] {
            b.rbox([vx, 30.2, sz + side * 0.2], [11.5, 5.8, 0.75], vent_m);
        }
    }
    // End wall steel stanchions & handbrake wheel at -X end
    for &ex in &[-71.4_f32, 71.4] {
        b.rbox([ex, 24.2, -7.8], [0.95, 24.0, 1.6], rib_m);
        b.rbox([ex, 24.2, 7.8], [0.95, 24.0, 1.6], rib_m);
    }
    b.cyl_x([-72.0, 16.5, -10.5], 2.2, 2.2, 0.6, 12, shunter_yel);

    // 3) Smooth curved overhanging freight roof
    push_curved_roof(&mut b, 0.0, 36.6, 146.0, 16.4, 5.0, 12, roof_m);
}

// ============================================================================
//  ROAD VEHICLES (German/European Sedan, Delivery Truck, Low-Floor City Bus)
// ============================================================================
#[allow(clippy::too_many_arguments)]
pub(super) fn build_car_sedan(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    rot_rad: f32,
    pitch_rad: f32,
    size: [f32; 3],
    livery: u32,
    headlights_on: bool,
) {
    let mut b = ModelBuilder::new(verts, idxs, origin, rot_rad, size, [52.0, 17.0, 20.5]).with_pitch(pitch_rad);
    let body_m = Mat::metal(livery, 0.22, 0.42);
    let trim_m = Mat::matte(0x181c22, 0.78);
    let chrome_m = Mat::metal(0xdbe4ee, 0.16, 0.90);
    let tire_m = Mat::matte(0x111418, 0.90);
    let rim_m = Mat::metal(0xcbd5e1, 0.22, 0.85);
    let glass_m = Mat::glass(0x385068);
    let plate_w = Mat::matte(0xf8fafc, 0.45);
    let plate_eu = Mat::matte(0x1d4ed8, 0.45);
    let front_l = if headlights_on { Mat::emissive(0xfef9c3, 1.05) } else { Mat::metal(0xe2e8f0, 0.25, 0.55) };
    let amber_l = if headlights_on { Mat::emissive(0xf59e0b, 0.65) } else { Mat::matte(0xd97706, 0.45) };
    let tail_l = if headlights_on { Mat::emissive(0xef4444, 0.95) } else { Mat::matte(0x991b1b, 0.48) };

    // 1. Wheels (bottom sits exactly on y = 0.0 asphalt) & wheel-well arches
    for &wx in &[-15.2_f32, 15.2] {
        for &wz in &[-8.9_f32, 8.9] {
            b.cyl_z([wx, 3.85, wz], 3.85, 3.85, 2.7, 16, tire_m);
            b.cyl_z([wx, 3.85, wz + wz.signum() * 0.35], 2.45, 2.45, 2.3, 14, rim_m);
            b.cyl_z([wx, 3.85, wz + wz.signum() * 0.55], 0.9, 0.9, 2.1, 10, trim_m);
        }
        b.rbox([wx, 4.4, 0.0], [9.2, 4.4, 19.6], trim_m);
    }

    // 2. Underbody floor pan, dark rocker sills & contoured front/rear bumpers
    b.rbox([0.0, 3.4, 0.0], [45.0, 1.8, 17.6], trim_m);
    b.rbox([0.0, 4.4, 0.0], [22.0, 1.4, 19.8], trim_m);
    b.rbox([24.4, 4.7, 0.0], [3.2, 3.0, 19.4], body_m);
    b.rbox([25.4, 3.2, 0.0], [1.8, 1.1, 18.6], trim_m);
    b.rbox([-24.4, 4.8, 0.0], [3.2, 3.2, 19.4], body_m);
    b.rbox([-25.4, 3.3, 0.0], [1.8, 1.3, 18.4], trim_m);
    // Twin chrome exhaust tips
    for &ez in &[-5.2_f32, 5.2] {
        b.rbox([-25.9, 3.0, ez], [1.2, 0.85, 1.1], chrome_m);
    }

    // 3. Sculpted lower body hull, gently sloped hood & trunk deck
    b.rbox([0.0, 7.1, 0.0], [48.6, 5.6, 19.6], body_m);
    b.obox([16.8, 9.75, 0.0], [14.8, 1.8, 18.4], [0.0, 0.0, -0.08], body_m);
    b.rbox([-19.2, 10.1, 0.0], [11.2, 1.5, 18.4], body_m);

    // 4. Tapered greenhouse cabin (authentic A/B/C pillars & tumblehome)
    b.frustum_rect_y([-2.2, 13.3, 0.0], 17.8, 14.4, 26.8, 17.8, 6.2, body_m);
    // Recessed dark glass band & raked front/rear windshields
    b.frustum_rect_y([-2.2, 13.1, 0.0], 17.0, 14.9, 25.0, 18.0, 4.7, glass_m);
    b.obox([8.8, 13.0, 0.0], [1.0, 6.2, 15.2], [0.0, 0.0, 0.62], glass_m);
    b.obox([-13.2, 13.0, 0.0], [1.0, 6.0, 15.0], [0.0, 0.0, -0.58], glass_m);
    // Crisp roof cap, shark-fin antenna & dark B-pillars / door handles
    b.rbox([-2.2, 16.45, 0.0], [17.4, 0.5, 14.2], body_m);
    b.obox([-8.4, 17.0, 0.0], [2.4, 0.9, 0.55], [0.0, 0.0, -0.25], trim_m);
    for &sz in &[-1.0_f32, 1.0] {
        b.rbox([-1.8, 13.1, sz * 8.3], [1.3, 4.9, 0.6], trim_m);
        b.rbox([-9.2, 13.1, sz * 8.3], [1.1, 4.9, 0.6], trim_m);
        // Side wing mirrors & door handles
        b.rbox([6.4, 10.6, sz * 10.2], [1.8, 1.3, 2.2], body_m);
        b.rbox([6.6, 10.1, sz * 9.5], [1.0, 0.7, 1.0], trim_m);
        b.rbox([1.8, 8.8, sz * 9.95], [2.2, 0.55, 0.4], chrome_m);
        b.rbox([-7.5, 8.8, sz * 9.95], [2.2, 0.55, 0.4], chrome_m);
    }

    // 5. Front radiator grille, headlights, taillights & German EU license plates
    b.rbox([25.2, 6.9, 0.0], [1.0, 2.6, 8.2], trim_m);
    b.rbox([25.5, 7.0, 0.0], [0.5, 0.55, 7.6], chrome_m);
    b.rbox([25.3, 4.8, 0.0], [0.7, 1.2, 5.4], plate_w);
    b.rbox([25.4, 4.8, -2.2], [0.65, 1.2, 1.0], plate_eu);
    b.rbox([-25.3, 5.1, 0.0], [0.7, 1.2, 5.4], plate_w);
    b.rbox([-25.4, 5.1, 2.2], [0.65, 1.2, 1.0], plate_eu);
    for &sz in &[-6.8_f32, 6.8] {
        b.rbox([24.9, 7.6, sz], [1.1, 1.9, 3.6], front_l);
        b.rbox([24.6, 7.6, sz + sz.signum() * 1.9], [1.0, 1.6, 1.0], amber_l);
        b.rbox([-24.9, 8.1, sz], [1.1, 1.8, 4.0], tail_l);
        b.rbox([-24.9, 7.1, sz + sz.signum() * 1.4], [1.0, 0.8, 1.4], amber_l);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_car_truck(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    rot_rad: f32,
    pitch_rad: f32,
    size: [f32; 3],
    livery: u32,
    headlights_on: bool,
) {
    let mut b = ModelBuilder::new(verts, idxs, origin, rot_rad, size, [96.0, 34.0, 27.0]).with_pitch(pitch_rad);
    let cab_m = Mat::metal(livery, 0.28, 0.38);
    let box_m = Mat::matte(0xf1f5f9, 0.50);
    let alu_m = Mat::metal(0xcbd5e1, 0.28, 0.80);
    let chassis_m = Mat::matte(0x1e2530, 0.78);
    let trim_m = Mat::matte(0x161a20, 0.82);
    let tire_m = Mat::matte(0x111418, 0.90);
    let rim_m = Mat::metal(0xd1d9e2, 0.24, 0.85);
    let glass_m = Mat::glass(0x385068);
    let plate_w = Mat::matte(0xf8fafc, 0.45);
    let plate_eu = Mat::matte(0x1d4ed8, 0.45);
    let hazard_r = Mat::matte(0xdc2626, 0.45);
    let front_l = if headlights_on { Mat::emissive(0xfef9c3, 1.05) } else { Mat::metal(0xe2e8f0, 0.25, 0.55) };
    let amber_l = if headlights_on { Mat::emissive(0xf59e0b, 0.75) } else { Mat::matte(0xd97706, 0.45) };
    let tail_l = if headlights_on { Mat::emissive(0xef4444, 0.95) } else { Mat::matte(0x991b1b, 0.48) };

    // 1. Steel ladder chassis, fuel tank, battery box & side underrun bars (Unterfahrschutz)
    b.rbox([-1.0, 8.2, 0.0], [88.0, 3.8, 17.0], chassis_m);
    b.rbox([6.0, 6.6, 10.2], [14.0, 4.6, 5.2], alu_m);
    b.rbox([6.0, 6.6, -10.2], [10.0, 4.2, 4.6], trim_m);
    for &sz in &[-12.2_f32, 12.2] {
        b.rbox([1.5, 5.4, sz], [34.0, 1.1, 0.8], alu_m);
        b.rbox([1.5, 7.6, sz], [34.0, 1.1, 0.8], alu_m);
    }

    // 2. Single front steer wheels & dual rear axle wheels (bottom at y = 0.0)
    for &wz in &[-11.4_f32, 11.4] {
        b.cyl_z([31.5, 5.4, wz], 5.4, 5.4, 3.2, 16, tire_m);
        b.cyl_z([31.5, 5.4, wz + wz.signum() * 0.4], 3.1, 3.1, 2.8, 14, rim_m);
        b.cyl_z([31.5, 5.4, wz + wz.signum() * 0.65], 1.2, 1.2, 2.6, 10, trim_m);
    }
    for &wx in &[-33.0_f32, -19.5] {
        for &wz in &[-10.8_f32, 10.8] {
            b.cyl_z([wx, 5.4, wz], 5.4, 5.4, 5.0, 16, tire_m);
            b.cyl_z([wx, 5.4, wz + wz.signum() * 0.7], 3.0, 3.0, 4.1, 14, rim_m);
        }
        b.rbox([wx, 9.6, 0.0], [12.5, 1.4, 25.4], trim_m);
    }

    // 3. Modern European forward-control cab
    b.rbox([34.0, 18.6, 0.0], [21.5, 19.2, 24.4], cab_m);
    // Heavy front bumper, slatted black grille, chrome bar & license plate
    b.rbox([45.3, 6.8, 0.0], [2.8, 4.4, 24.8], trim_m);
    b.rbox([45.0, 13.0, 0.0], [1.4, 6.8, 18.0], trim_m);
    for &gy in &[11.0_f32, 13.0, 15.0] {
        b.rbox([45.6, gy, 0.0], [0.5, 0.55, 16.4], alu_m);
    }
    b.rbox([46.6, 6.4, 0.0], [0.6, 1.4, 6.0], plate_w);
    b.rbox([46.7, 6.4, -2.5], [0.55, 1.4, 1.0], plate_eu);
    // Panoramic raked windshield, sun visor, side cab windows & vertical truck mirrors
    b.obox([44.6, 22.0, 0.0], [1.2, 8.8, 21.8], [0.0, 0.0, 0.10], glass_m);
    b.obox([45.6, 26.8, 0.0], [2.4, 1.1, 22.8], [0.0, 0.0, -0.22], trim_m);
    for &sz in &[-1.0_f32, 1.0] {
        b.rbox([36.2, 21.6, sz * 12.25], [12.5, 7.6, 0.6], glass_m);
        b.rbox([43.8, 21.2, sz * 13.8], [1.4, 5.6, 1.6], trim_m);
        b.rbox([43.6, 23.8, sz * 13.0], [0.7, 0.6, 2.0], trim_m);
        b.rbox([43.6, 18.6, sz * 13.0], [0.7, 0.6, 2.0], trim_m);
    }
    // Aerodynamic roof wind deflector (Dachspoiler) smoothly meeting cargo box height
    b.obox([31.0, 30.8, 0.0], [15.5, 4.8, 22.4], [0.0, 0.0, -0.26], cab_m);

    // 4. Insulated cargo box (Kofferaufbau) with aluminum trim & rear double doors
    b.rbox([-14.0, 22.2, 0.0], [66.0, 23.6, 26.2], box_m);
    for &sz in &[-13.15_f32, 13.15] {
        b.rbox([-14.0, 33.7, sz], [66.4, 0.9, 0.6], alu_m);
        b.rbox([-14.0, 10.8, sz], [66.4, 1.0, 0.6], alu_m);
        b.rbox([-14.0, 16.0, sz], [65.2, 0.7, 0.4], alu_m);
        for &mx in &[-38.0_f32, -14.0, 10.0] {
            b.rbox([mx, 11.2, sz + sz.signum() * 0.2], [1.8, 0.7, 0.4], amber_l);
        }
    }
    // Rear double doors, vertical locking bars, bumper & German Warnmarkierung
    b.rbox([-47.15, 22.2, 0.0], [0.5, 22.6, 0.6], trim_m);
    for &dz in &[-2.4_f32, 2.4] {
        b.rbox([-47.25, 22.0, dz], [0.5, 21.0, 0.55], alu_m);
    }
    b.rbox([-47.2, 12.2, -9.8], [0.5, 2.2, 4.6], hazard_r);
    b.rbox([-47.2, 12.2, 9.8], [0.5, 2.2, 4.6], hazard_r);
    b.rbox([-46.8, 7.2, 0.0], [1.8, 2.0, 24.4], alu_m);
    b.rbox([-47.6, 7.2, 0.0], [0.5, 1.3, 5.8], plate_w);

    for &sz in &[-9.0_f32, 9.0] {
        b.rbox([46.3, 7.6, sz], [1.0, 2.4, 4.2], front_l);
        b.rbox([46.2, 7.6, sz + sz.signum() * 2.5], [0.9, 2.0, 1.2], amber_l);
        b.rbox([-47.4, 7.8, sz], [0.9, 1.8, 3.6], tail_l);
        b.rbox([-47.4, 7.8, sz + sz.signum() * 2.1], [0.9, 1.8, 1.1], amber_l);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_car_bus(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    rot_rad: f32,
    pitch_rad: f32,
    size: [f32; 3],
    livery: u32,
    headlights_on: bool,
) {
    let mut b = ModelBuilder::new(verts, idxs, origin, rot_rad, size, [118.0, 33.0, 27.0]).with_pitch(pitch_rad);
    let body_m = Mat::metal(livery, 0.30, 0.28);
    let roof_m = Mat::matte(0xe2e8f0, 0.48);
    let trim_m = Mat::matte(0x181c22, 0.80);
    let alu_m = Mat::metal(0xcbd5e1, 0.25, 0.80);
    let tire_m = Mat::matte(0x111418, 0.90);
    let rim_m = Mat::metal(0xd1d9e2, 0.24, 0.85);
    let glass_m = Mat::glass(0x2c4257);
    let plate_w = Mat::matte(0xf8fafc, 0.45);
    let plate_eu = Mat::matte(0x1d4ed8, 0.45);
    let led_disp = Mat::emissive(0xfbbf24, 0.85);
    let front_l = if headlights_on { Mat::emissive(0xfef9c3, 1.05) } else { Mat::metal(0xe2e8f0, 0.25, 0.55) };
    let amber_l = if headlights_on { Mat::emissive(0xf59e0b, 0.75) } else { Mat::matte(0xd97706, 0.45) };
    let tail_l = if headlights_on { Mat::emissive(0xef4444, 0.95) } else { Mat::matte(0x991b1b, 0.48) };

    // 1. Bus wheels (bottom at y = 0.0) & wheel-well arches
    for &wx in &[-35.0_f32, 37.0] {
        for &wz in &[-11.8_f32, 11.8] {
            b.cyl_z([wx, 5.2, wz], 5.2, 5.2, 3.4, 16, tire_m);
            b.cyl_z([wx, 5.2, wz + wz.signum() * 0.45], 3.0, 3.0, 2.9, 14, rim_m);
            b.cyl_z([wx, 5.2, wz + wz.signum() * 0.65], 1.1, 1.1, 2.7, 10, trim_m);
        }
        b.rbox([wx, 6.0, 0.0], [13.2, 6.2, 26.3], trim_m);
    }

    // 2. Low-floor body hull, dark lower skirt & front/rear bumpers
    b.rbox([0.0, 17.5, 0.0], [115.6, 24.8, 26.2], body_m);
    b.rbox([0.0, 6.0, 0.0], [116.4, 3.0, 26.5], trim_m);
    b.rbox([58.0, 7.6, 0.0], [2.0, 4.8, 26.4], trim_m);
    b.rbox([-58.0, 7.6, 0.0], [2.0, 4.8, 26.4], trim_m);
    // Crisp roof cap, HVAC climate pod & two roof ventilation hatches
    b.rbox([0.0, 30.6, 0.0], [112.4, 1.8, 24.6], roof_m);
    b.rbox([-6.0, 32.6, 0.0], [34.0, 2.4, 16.5], roof_m);
    b.rbox([-6.0, 32.8, 0.0], [26.0, 1.2, 17.0], trim_m);
    for &hx in &[-38.0_f32, 28.0] {
        b.rbox([hx, 31.8, 0.0], [8.5, 0.9, 10.0], roof_m);
    }

    // 3. Panoramic front windshield, illuminated amber LED destination display (Linienanzeige) & mirrors
    b.obox([57.6, 19.2, 0.0], [1.2, 16.2, 23.8], [0.0, 0.0, 0.06], glass_m);
    b.rbox([58.0, 27.0, 0.0], [0.8, 2.6, 19.6], trim_m);
    b.rbox([58.2, 27.0, 0.0], [0.6, 1.5, 16.2], led_disp);
    for &sz in &[-1.0_f32, 1.0] {
        b.rbox([59.2, 20.5, sz * 13.9], [1.4, 4.6, 1.5], trim_m);
        b.rbox([58.4, 22.8, sz * 13.0], [2.4, 0.6, 1.8], trim_m);
    }

    // 4. Continuous panoramic side window band with crisp dark pillars & right-hand folding doors
    for &sz in &[-1.0_f32, 1.0] {
        b.rbox([-2.0, 21.8, sz * 13.2], [104.0, 11.4, 0.55], glass_m);
        for &px in &[-44.0_f32, -26.0, -8.0, 12.0, 30.0, 44.0] {
            b.rbox([px, 21.8, sz * 13.3], [1.3, 11.6, 0.5], trim_m);
        }
    }
    // Right-hand curbside double folding passenger doors (+Z side)
    for &dx in &[48.5_f32, 2.0] {
        b.rbox([dx, 16.2, 13.25], [11.0, 21.4, 0.55], trim_m);
        b.rbox([dx - 2.6, 17.6, 13.45], [4.5, 17.6, 0.4], glass_m);
        b.rbox([dx + 2.6, 17.6, 13.45], [4.5, 17.6, 0.4], glass_m);
        b.rbox([dx, 17.6, 13.5], [0.55, 18.6, 0.4], alu_m);
    }

    // 5. Rear window, engine louver grille, license plates & full front/rear lighting
    b.rbox([-58.0, 23.2, 0.0], [0.9, 8.6, 22.2], glass_m);
    for &gy in &[12.0_f32, 14.0, 16.0] {
        b.rbox([-58.1, gy, 0.0], [0.6, 0.7, 16.0], trim_m);
    }
    b.rbox([58.8, 6.4, 0.0], [0.6, 1.4, 6.0], plate_w);
    b.rbox([58.9, 6.4, -2.5], [0.55, 1.4, 1.0], plate_eu);
    b.rbox([-58.8, 6.6, 0.0], [0.6, 1.4, 6.0], plate_w);
    b.rbox([-58.9, 6.6, 2.5], [0.55, 1.4, 1.0], plate_eu);
    // High-mount rear brake bar
    b.rbox([-58.1, 29.0, 0.0], [0.7, 0.9, 8.0], tail_l);
    for &sz in &[-9.4_f32, 9.4] {
        b.rbox([58.5, 8.6, sz], [1.0, 2.3, 4.2], front_l);
        b.rbox([58.4, 8.6, sz + sz.signum() * 2.5], [0.9, 1.9, 1.2], amber_l);
        b.rbox([-58.5, 10.0, sz], [0.9, 3.8, 2.4], tail_l);
        b.rbox([-58.5, 12.6, sz], [0.9, 1.5, 2.4], amber_l);
    }
}
