use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke};

use crate::vehicle_sim::{VehicleDomain, VehicleKind, VehicleRenderPose, VehicleSimState};

use super::Camera2D;

fn poly4(to_scr: impl Fn(f64, f64) -> Pos2, x0: f64, x1: f64, z0: f64, z1: f64) -> Vec<Pos2> {
    vec![to_scr(x1, z0), to_scr(x1, z1), to_scr(x0, z1), to_scr(x0, z0)]
}

fn draw_vehicle_top_detail(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera2D,
    p: &VehicleRenderPose,
) {
    let hl = p.length_mm * 0.5;
    let hw = p.width_mm * 0.5;
    let rad = p.heading_deg.to_radians();
    let (cs, sn) = (rad.cos(), rad.sin());
    let to_scr = |lx: f64, ly: f64| -> Pos2 {
        camera.world_to_screen(rect, p.x + lx * cs - ly * sn, p.y + lx * sn + ly * cs)
    };
    let dark_outline = Stroke::new(1.25_f32, Color32::from_rgb(15, 23, 42));
    let r = (p.livery_rgb[0].clamp(0.0, 1.0) * 255.0) as u8;
    let g = (p.livery_rgb[1].clamp(0.0, 1.0) * 255.0) as u8;
    let b = (p.livery_rgb[2].clamp(0.0, 1.0) * 255.0) as u8;
    let fill = Color32::from_rgb(r, g, b);
    let roof = Color32::from_rgb(
        (r as u16 * 72 / 100) as u8,
        (g as u16 * 72 / 100) as u8,
        (b as u16 * 72 / 100) as u8,
    );

    match p.kind {
        VehicleKind::Br96Mallet => {
            // Long DRG BR 96 Mallet: rear coal bunker + cab, twin red-trimmed chassis, cylinder boiler & chimney
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl, hl * 0.98, -hw * 0.94, hw * 0.94),
                Color32::from_rgb(24, 28, 34),
                Stroke::new(1.3_f32, Color32::from_rgb(185, 28, 28)),
            ));
            // Rear coal bunker
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.94, -hl * 0.62, -hw * 0.64, hw * 0.64),
                Color32::from_rgb(12, 14, 18),
                Stroke::NONE,
            ));
            // Side water tanks flanking boiler
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.44, hl * 0.68, -hw * 0.88, hw * 0.88),
                Color32::from_rgb(32, 37, 45),
                dark_outline,
            ));
            // Central boiler + brass steam domes + forward chimney
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.42, hl * 0.96, -hw * 0.56, hw * 0.56),
                Color32::from_rgb(42, 48, 58),
                Stroke::new(1.0_f32, Color32::from_rgb(212, 160, 23)),
            ));
            let rim = (camera.zoom * 3.0).clamp(1.6, 5.5);
            painter.circle_filled(to_scr(hl * 0.80, 0.0), rim, Color32::from_rgb(15, 23, 42));
            painter.circle_filled(to_scr(hl * 0.25, 0.0), rim * 1.15, Color32::from_rgb(180, 130, 40));
        }
        VehicleKind::Br243 => {
            // DR BR 243 bordeaux body + cream belly stripe outline + grey roof + twin red pantographs
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.98, hl * 0.98, -hw, hw),
                fill,
                Stroke::new(1.5_f32, Color32::from_rgb(241, 231, 208)),
            ));
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.78, hl * 0.78, -hw * 0.72, hw * 0.72),
                Color32::from_rgb(107, 114, 128),
                Stroke::NONE,
            ));
            let p_stroke = Stroke::new((1.4 * camera.zoom).clamp(1.0, 2.4), Color32::from_rgb(220, 38, 38));
            for px in [-hl * 0.44, hl * 0.44] {
                let d_pts = vec![
                    to_scr(px - hl * 0.08, 0.0),
                    to_scr(px, -hw * 0.56),
                    to_scr(px + hl * 0.08, 0.0),
                    to_scr(px, hw * 0.56),
                ];
                painter.add(egui::Shape::closed_line(d_pts, p_stroke));
            }
        }
        VehicleKind::V60Diesel => {
            // DB V 60 compact shunter: narrow altrot hoods with cream stripe + central raised grey-roofed cab
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl, hl, -hw * 0.88, hw * 0.88),
                Color32::from_rgb(28, 32, 38),
                dark_outline,
            ));
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.90, hl * 0.90, -hw * 0.58, hw * 0.58),
                fill,
                Stroke::new(1.1_f32, Color32::from_rgb(245, 235, 214)),
            ));
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.24, hl * 0.14, -hw * 0.82, hw * 0.82),
                Color32::from_rgb(92, 100, 112),
                dark_outline,
            ));
        }
        VehicleKind::PassengerCoach
        | VehicleKind::PassengerCoachA
        | VehicleKind::PassengerCoachB
        | VehicleKind::PassengerCoachC => {
            // Rubber gangway bellows + tapered ends + green body + silver roof with Kuckuck vents
            for sgn in [-1.0_f64, 1.0] {
                painter.add(egui::Shape::convex_polygon(
                    poly4(to_scr, sgn * hl * 0.94, sgn * hl * 1.01, -hw * 0.46, hw * 0.46),
                    Color32::from_rgb(17, 24, 39),
                    Stroke::NONE,
                ));
            }
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.96, hl * 0.96, -hw, hw),
                fill,
                dark_outline,
            ));
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.94, hl * 0.94, -hw * 0.76, hw * 0.76),
                Color32::from_rgb(115, 128, 145),
                Stroke::NONE,
            ));
            let vr = (camera.zoom * 1.6).clamp(1.0, 3.0);
            for k in -3..=3 {
                painter.circle_filled(to_scr(k as f64 * hl * 0.22, 0.0), vr, Color32::from_rgb(71, 85, 105));
            }
        }
        VehicleKind::FreightCarB => {
            // Rungenwagen: Holzboden, Rungen an den Seiten, drei Schnittholzbündel
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.96, hl * 0.96, -hw * 0.94, hw * 0.94),
                Color32::from_rgb(139, 94, 52),
                dark_outline,
            ));
            let deck = hl * 0.92;
            let bundle = (deck * 2.0 - 6.0) / 3.0;
            for k in 0..3 {
                let x0 = -deck + k as f64 * (bundle + 3.0);
                painter.add(egui::Shape::convex_polygon(
                    poly4(to_scr, x0, x0 + bundle, -hw * 0.82, hw * 0.82),
                    Color32::from_rgb(214, 169, 107),
                    Stroke::new(0.8_f32, Color32::from_rgb(120, 80, 40)),
                ));
            }
            let sr = (camera.zoom * 1.0).clamp(0.8, 2.2);
            for k in 0..=10 {
                let x = -deck + k as f64 * deck * 0.2;
                for sgn in [-1.0_f64, 1.0] {
                    painter.circle_filled(to_scr(x, sgn * hw * 0.9), sr, Color32::from_rgb(39, 39, 42));
                }
            }
        }
        VehicleKind::FreightCarC => {
            // Containertragwagen: Rahmen + zwei 40-Fuß-Container (blau / orange)
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.97, hl * 0.97, -hw * 0.92, hw * 0.92),
                fill,
                dark_outline,
            ));
            let c_len = (hl * 0.874).min(hl * 0.95 - 1.5);
            for (sgn, col) in [(-1.0_f64, Color32::from_rgb(29, 78, 216)), (1.0, Color32::from_rgb(194, 65, 12))] {
                let x0 = sgn * 1.5;
                let x1 = sgn * (1.5 + c_len);
                painter.add(egui::Shape::convex_polygon(
                    poly4(to_scr, x0.min(x1), x0.max(x1), -hw * 0.84, hw * 0.84),
                    col,
                    Stroke::new(1.0_f32, Color32::from_rgb(15, 23, 42)),
                ));
            }
        }
        VehicleKind::FreightCar | VehicleKind::FreightCarA => {
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl, hl, -hw, hw),
                fill,
                dark_outline,
            ));
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.96, hl * 0.96, -hw * 0.84, hw * 0.84),
                Color32::from_rgb(82, 96, 112),
                Stroke::NONE,
            ));
            // Sliding door strips along sides
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.22, hl * 0.22, hw * 0.88, hw * 1.04),
                Color32::from_rgb(63, 32, 20),
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.22, hl * 0.22, -hw * 1.04, -hw * 0.88),
                Color32::from_rgb(63, 32, 20),
                Stroke::NONE,
            ));
        }
        VehicleKind::Sedan => {
            let glass = Color32::from_rgb(56, 80, 104);
            let mirror = Color32::from_rgb(30, 41, 59);
            // Outer sculpted body
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl, hl, -hw, hw),
                fill,
                dark_outline,
            ));
            // Side wing mirrors
            for &side in &[-1.0_f64, 1.0] {
                painter.add(egui::Shape::convex_polygon(
                    poly4(to_scr, hl * 0.22, hl * 0.34, side * hw * 0.96, side * hw * 1.18),
                    mirror,
                    Stroke::NONE,
                ));
            }
            // Front raked windshield & rear window
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, hl * 0.22, hl * 0.50, -hw * 0.78, hw * 0.78),
                glass,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.62, -hl * 0.36, -hw * 0.76, hw * 0.76),
                glass,
                Stroke::NONE,
            ));
            // Cabin roof panel
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.36, hl * 0.22, -hw * 0.74, hw * 0.74),
                roof,
                Stroke::new(0.8_f32, Color32::from_rgb(30, 41, 59)),
            ));
        }
        VehicleKind::Truck => {
            let glass = Color32::from_rgb(56, 80, 104);
            let cargo = Color32::from_rgb(241, 245, 249);
            let mirror = Color32::from_rgb(30, 41, 59);
            // White insulated cargo box (rear ~68% of length)
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl, hl * 0.42, -hw, hw),
                cargo,
                dark_outline,
            ));
            // Subtle aluminum roof ribs on cargo box
            for frac in [-0.65_f64, -0.30, 0.05] {
                painter.line_segment(
                    [to_scr(hl * frac, -hw * 0.92), to_scr(hl * frac, hw * 0.92)],
                    Stroke::new(0.9_f32, Color32::from_rgb(203, 213, 225)),
                );
            }
            // Forward-control colored cab
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, hl * 0.48, hl, -hw * 0.92, hw * 0.92),
                fill,
                dark_outline,
            ));
            // Panoramic front windshield + roof deflector shade + vertical side mirrors
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, hl * 0.84, hl * 0.98, -hw * 0.80, hw * 0.80),
                glass,
                Stroke::NONE,
            ));
            for &side in &[-1.0_f64, 1.0] {
                painter.add(egui::Shape::convex_polygon(
                    poly4(to_scr, hl * 0.82, hl * 0.94, side * hw * 0.92, side * hw * 1.16),
                    mirror,
                    Stroke::NONE,
                ));
            }
        }
        VehicleKind::Bus => {
            let glass = Color32::from_rgb(44, 66, 87);
            let bus_roof = Color32::from_rgb(226, 232, 240);
            let ac_pod = Color32::from_rgb(203, 213, 225);
            let mirror = Color32::from_rgb(30, 41, 59);
            // Full-length body + light roof cap
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl, hl, -hw, hw),
                fill,
                dark_outline,
            ));
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.92, hl * 0.88, -hw * 0.86, hw * 0.86),
                bus_roof,
                Stroke::NONE,
            ));
            // Panoramic front windshield & rear glass
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, hl * 0.86, hl * 0.98, -hw * 0.84, hw * 0.84),
                glass,
                Stroke::NONE,
            ));
            // Roof HVAC climate unit + two escape hatches
            painter.add(egui::Shape::convex_polygon(
                poly4(to_scr, -hl * 0.34, hl * 0.22, -hw * 0.56, hw * 0.56),
                ac_pod,
                Stroke::new(0.8_f32, Color32::from_rgb(100, 116, 139)),
            ));
            for frac in [-0.66_f64, 0.48] {
                painter.add(egui::Shape::convex_polygon(
                    poly4(to_scr, hl * (frac - 0.08), hl * (frac + 0.08), -hw * 0.36, hw * 0.36),
                    ac_pod,
                    Stroke::new(0.7_f32, Color32::from_rgb(148, 163, 184)),
                ));
            }
            for &side in &[-1.0_f64, 1.0] {
                painter.add(egui::Shape::convex_polygon(
                    poly4(to_scr, hl * 0.92, hl * 1.04, side * hw * 0.94, side * hw * 1.16),
                    mirror,
                    Stroke::NONE,
                ));
            }
        }
    }

    if p.headlights && (p.kind.is_locomotive() || p.kind.domain() == VehicleDomain::Road) {
        let lr = (camera.zoom * 2.4).clamp(2.0, 5.5);
        let (fwd_col, rear_col) = if p.driving_backward {
            (Color32::from_rgb(239, 68, 68), Color32::from_rgb(254, 240, 138))
        } else {
            (Color32::from_rgb(254, 240, 138), Color32::from_rgb(239, 68, 68))
        };
        for &side in &[-0.55, 0.55] {
            painter.circle_filled(to_scr(hl * 0.96, hw * side), lr, fwd_col);
            painter.circle_filled(to_scr(-hl * 0.96, hw * side), lr * 0.78, rear_col);
        }
    }
    if !p.label.is_empty() && camera.zoom >= 0.22 {
        let cp = camera.world_to_screen(rect, p.x, p.y);
        let lpos = Pos2::new(cp.x, cp.y - (hw as f32 * camera.zoom).max(8.0) - 9.0);
        painter.text(
            lpos,
            egui::Align2::CENTER_CENTER,
            &p.label,
            FontId::proportional(10.0),
            Color32::from_rgb(248, 250, 252),
        );
    }
}

pub(super) fn draw_vehicles_2d(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera2D,
    vehicle_sim: &VehicleSimState,
    scale: &str,
) {
    if vehicle_sim.vehicles.is_empty() {
        return;
    }
    let mut poses = vehicle_sim.all_render_poses(scale);
    poses.retain(|p| vehicle_sim.is_kind_rendered(p.kind));
    for pair in poses.windows(2) {
        if pair[0].vehicle_id == pair[1].vehicle_id {
            let r0 = pair[0].heading_deg.to_radians();
            let r1 = pair[1].heading_deg.to_radians();
            let rear0 = camera.world_to_screen(
                rect,
                pair[0].x - r0.cos() * (pair[0].length_mm * 0.5),
                pair[0].y - r0.sin() * (pair[0].length_mm * 0.5),
            );
            let front1 = camera.world_to_screen(
                rect,
                pair[1].x + r1.cos() * (pair[1].length_mm * 0.5),
                pair[1].y + r1.sin() * (pair[1].length_mm * 0.5),
            );
            painter.line_segment(
                [rear0, front1],
                Stroke::new((2.2 * camera.zoom).clamp(1.4, 3.6), Color32::from_rgb(51, 65, 85)),
            );
        }
    }
    for p in &poses {
        draw_vehicle_top_detail(painter, rect, camera, p);
    }
}
