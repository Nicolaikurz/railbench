//! 2D and 3D rendering for automatic German railway-road level crossings (Bahnübergänge / BÜ),
//! including continuous multi-track concrete decks, smooth S-curved asphalt approach ramps,
//! stop lines, StVO 201 Andreaskreuz + Lichtzeichen road signals, and DB Bü 0 / Bü 1 train
//! monitoring signals (Überwachungssignale).

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

use crate::canvas2d::Camera2D;
use crate::viewer3d::{cross3, normalize3, push_rotated_box_mat, Vertex3D, MAT_DEFAULT};

use super::level_crossings::{crossing_ramp_spans, LevelCrossing};
use super::{VehicleSimState, RAIL_TOP_Y_MM, ROAD_TOP_Y_MM};

/// Renders automatic German level crossings in 2D: continuous multi-track deck, white stop lines,
/// outer StVO 201 Andreaskreuz + Lichtzeichen road signals, and trackside DB Bü 0 / Bü 1 train signals.
pub fn draw_level_crossings_2d(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera2D,
    vehicle_sim: &VehicleSimState,
) {
    if vehicle_sim.level_crossings.is_empty() || vehicle_sim.hide_level_crossings {
        return;
    }
    let pulse = 0.85 + 0.15 * (vehicle_sim.crossing_flash_time * 6.0).sin().abs();
    let expand_rect = rect.expand(96.0);

    for (idx, c) in vehicle_sim.level_crossings.iter().enumerate() {
        let center_sp = camera.world_to_screen(rect, c.x, c.y);
        if !expand_rect.contains(center_sp) {
            continue;
        }
        let closed = vehicle_sim.crossing_closed.get(idx).copied().unwrap_or(false);

        let (sc, ss) = (c.road_angle_rad.cos(), c.road_angle_rad.sin());
        let to_road_scr = |along: f64, across: f64| -> Pos2 {
            camera.world_to_screen(
                rect,
                c.x + along * sc - across * ss,
                c.y + along * ss + across * sc,
            )
        };
        let (x_inner, _, _, stop_along) = crossing_ramp_spans(c);

        // 1. Translucent concrete/Bodan crossing deck spanning crossed tracks so rails & track labels
        //    stay clearly visible underneath (matching the 3D rail-groove crossing look).
        let hw = c.road_width_mm * 0.54;
        let deck_poly = vec![
            to_road_scr(-x_inner, -hw),
            to_road_scr(x_inner, -hw),
            to_road_scr(x_inner, hw),
            to_road_scr(-x_inner, hw),
        ];
        painter.add(egui::Shape::convex_polygon(
            deck_poly,
            Color32::from_rgba_unmultiplied(128, 138, 152, 74),
            Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(203, 213, 225, 145)),
        ));
        // Subtle concrete approach edge & panel joints like the 3D crossing slabs
        let seam_col = Color32::from_rgba_unmultiplied(226, 232, 240, 62);
        for &dir_s in &[-1.0_f64, 1.0_f64] {
            let edge_a = dir_s * (x_inner - 4.0).max(0.0);
            painter.line_segment(
                [to_road_scr(edge_a, -hw), to_road_scr(edge_a, hw)],
                Stroke::new(1.0_f32, seam_col),
            );
        }

        // 2. White stop bars + German StVO 201 Andreaskreuz + Lichtzeichen ONLY on the two outer road approaches
        let bar_half = c.road_width_mm * 0.44;
        let stop_w = (2.2 * camera.zoom).clamp(1.2, 4.0);
        for &dir_s in &[-1.0_f64, 1.0_f64] {
            let a = dir_s * stop_along;
            painter.line_segment(
                [to_road_scr(a, -bar_half), to_road_scr(a, bar_half)],
                Stroke::new(stop_w, Color32::from_rgb(241, 245, 249)),
            );

            // Signal post sits on approaching traffic's right curb
            let curb_z = -dir_s * (c.road_width_mm * 0.55 + 7.0);
            let post = to_road_scr(a, curb_z);
            let xr = (5.4 * camera.zoom).clamp(3.8, 9.0);

            // Authentic German StVO 201 Andreaskreuz: white diagonal X with crimson-red arrow tips
            let arm_w = (xr * 0.42).clamp(1.8, 3.8);
            for &sign in &[-1.0_f32, 1.0_f32] {
                let p0 = Pos2::new(post.x - xr * 0.82, post.y - sign * xr * 0.82);
                let p1 = Pos2::new(post.x + xr * 0.82, post.y + sign * xr * 0.82);
                let m0 = Pos2::new(post.x - xr * 0.46, post.y - sign * xr * 0.46);
                let m1 = Pos2::new(post.x + xr * 0.46, post.y + sign * xr * 0.46);
                painter.line_segment([p0, p1], Stroke::new(arm_w + 1.2, Color32::from_rgb(15, 23, 42)));
                painter.line_segment([p0, p1], Stroke::new(arm_w, Color32::from_rgb(220, 38, 38)));
                painter.line_segment([m0, m1], Stroke::new(arm_w, Color32::from_rgb(248, 250, 252)));
            }

            // German vertical Lichtzeichen head (white-bordered black shield, top red + bottom amber)
            let lr = (3.0 * camera.zoom).clamp(2.2, 4.8);
            let head_cx = post.x + xr * 1.45;
            let head_cy = post.y - xr * 0.15;
            let head_rect = Rect::from_center_size(
                Pos2::new(head_cx, head_cy),
                egui::vec2(lr * 2.5 + 3.0, lr * 4.5 + 4.0),
            );
            painter.rect_filled(head_rect.expand(1.0), 2.5, Color32::from_rgb(248, 250, 252));
            painter.rect_filled(head_rect, 2.0, Color32::from_rgb(15, 23, 42));

            let red_pos = Pos2::new(head_cx, head_cy - lr * 1.05);
            let amber_pos = Pos2::new(head_cx, head_cy + lr * 1.05);
            if closed {
                let alpha = (95.0 * pulse) as u8;
                painter.circle_filled(
                    red_pos,
                    lr * 2.0,
                    Color32::from_rgba_unmultiplied(239, 68, 68, alpha),
                );
                painter.circle_filled(red_pos, lr, Color32::from_rgb(239, 68, 68));
            } else {
                painter.circle_filled(red_pos, lr * 0.85, Color32::from_rgb(51, 65, 85));
            }
            painter.circle_filled(amber_pos, lr * 0.82, Color32::from_rgb(78, 66, 36));
        }

        // 3. German DB Bü 0 / Bü 1 train monitoring signals beside each crossed track
        let bu_r = (2.6 * camera.zoom).clamp(1.9, 4.2);
        for trk in &c.tracks {
            let (rc, rs) = (trk.rail_angle_rad.cos(), trk.rail_angle_rad.sin());
            let along_dist = c.road_width_mm * 0.56 + 18.0;
            let lat_dist = trk.gauge_mm * 0.95 + 10.0;
            for &dir_r in &[-1.0_f64, 1.0_f64] {
                let lx = dir_r * along_dist;
                let lz = -dir_r * lat_dist;
                let sp = camera.world_to_screen(
                    rect,
                    trk.x + lx * rc - lz * rs,
                    trk.y + lx * rs + lz * rc,
                );
                let box_rect = Rect::from_center_size(
                    sp,
                    egui::vec2(bu_r * 2.4 + 2.5, bu_r * 3.8 + 3.0),
                );
                painter.rect_filled(box_rect.expand(1.0), 2.0, Color32::from_rgb(248, 250, 252));
                painter.rect_filled(box_rect, 1.5, Color32::from_rgb(15, 23, 42));

                // Lower yellow reflector bar (always visible on Bü 0 / Bü 1)
                let y_bar = Rect::from_center_size(
                    Pos2::new(sp.x, sp.y + bu_r * 0.95),
                    egui::vec2(bu_r * 1.6, (bu_r * 0.55).max(1.4)),
                );
                painter.rect_filled(y_bar, 1.0, Color32::from_rgb(250, 204, 21));

                // Upper white monitoring lamp: lit bright white for Bü 1 (closed/secured), dark for Bü 0
                let w_pos = Pos2::new(sp.x, sp.y - bu_r * 0.8);
                if closed {
                    let alpha = (105.0 * pulse) as u8;
                    painter.circle_filled(
                        w_pos,
                        bu_r * 1.9,
                        Color32::from_rgba_unmultiplied(255, 252, 235, alpha),
                    );
                    painter.circle_filled(w_pos, bu_r * 0.95, Color32::from_rgb(255, 252, 240));
                } else {
                    painter.circle_filled(w_pos, bu_r * 0.78, Color32::from_rgb(51, 65, 85));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_ramp_quad(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    p3: [f32; 3],
    outward_ref: [f32; 3],
    color: [f32; 3],
    mat: [f32; 3],
) {
    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
    let mut n = normalize3(cross3(e1, e2));
    let dot = n[0] * outward_ref[0] + n[1] * outward_ref[1] + n[2] * outward_ref[2];
    let quad = if dot >= 0.0 {
        [p0, p1, p2, p3]
    } else {
        n = [-n[0], -n[1], -n[2]];
        [p0, p3, p2, p1]
    };
    let base = verts.len() as u32;
    let c8 = [
        (color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        255,
    ];
    let m8 = [
        (mat[0].clamp(0.0, 1.0) * 127.0).round() as i8,
        (mat[1].clamp(0.0, 1.0) * 127.0).round() as i8,
        (mat[2].clamp(-1.0, 1.0) * 127.0).round() as i8,
        0,
    ];
    let n8 = [
        (n[0].clamp(-1.0, 1.0) * 127.0).round() as i8,
        (n[1].clamp(-1.0, 1.0) * 127.0).round() as i8,
        (n[2].clamp(-1.0, 1.0) * 127.0).round() as i8,
        0,
    ];
    for p in quad {
        verts.push(Vertex3D { pos: p, normal: n8, color: c8, mat: m8 });
    }
    idxs.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Emits a watertight 6-segment smoothstep road ramp climbing from `road_top` to `deck_top`.
#[allow(clippy::too_many_arguments)]
fn push_crossing_ramp_3d(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    road_yaw: f32,
    dir_s: f32,
    x_inner: f32,
    ramp_len: f32,
    rw: f32,
    road_top: f32,
    deck_top: f32,
    apron: [f32; 3],
    curb: [f32; 3],
    white: [f32; 3],
) {
    let (rc, rs) = (road_yaw.cos(), road_yaw.sin());
    let to_w = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        [
            origin[0] + lx * rc - lz * rs,
            origin[1] + ly,
            origin[2] + lx * rs + lz * rc,
        ]
    };
    let y_bot = (road_top - 0.5).max(0.0);
    let y_outer = road_top + 0.08;
    let hw = rw * 0.48;
    let curb_hw = rw * 0.52;
    let segs = 6usize;

    for k in 0..segs {
        let u0 = k as f32 / segs as f32;
        let u1 = (k + 1) as f32 / segs as f32;
        let s0 = u0 * u0 * (3.0 - 2.0 * u0);
        let s1 = u1 * u1 * (3.0 - 2.0 * u1);
        let lx0 = dir_s * (x_inner + ramp_len * u0);
        let lx1 = dir_s * (x_inner + ramp_len * u1);
        let y0 = deck_top + (y_outer - deck_top) * s0;
        let y1 = deck_top + (y_outer - deck_top) * s1;

        // Sloped asphalt top surface
        push_ramp_quad(
            verts,
            idxs,
            to_w(lx0, y0, -hw),
            to_w(lx1, y1, -hw),
            to_w(lx1, y1, hw),
            to_w(lx0, y0, hw),
            [0.0, 1.0, 0.0],
            apron,
            MAT_DEFAULT,
        );
        // Sloped concrete curb shoulders & solid side skirts down to road base
        for &sz in &[-1.0_f32, 1.0_f32] {
            let z_in = sz * hw;
            let z_out = sz * curb_hw;
            push_ramp_quad(
                verts,
                idxs,
                to_w(lx0, y0, z_in),
                to_w(lx1, y1, z_in),
                to_w(lx1, y1, z_out),
                to_w(lx0, y0, z_out),
                [0.0, 1.0, 0.0],
                curb,
                MAT_DEFAULT,
            );
            let side_n = [-sz * rs, 0.0, sz * rc];
            push_ramp_quad(
                verts,
                idxs,
                to_w(lx0, y_bot, z_out),
                to_w(lx1, y_bot, z_out),
                to_w(lx1, y1, z_out),
                to_w(lx0, y0, z_out),
                side_n,
                curb,
                MAT_DEFAULT,
            );
        }
        // Dashed white road centerline climbing the ramp
        if k % 2 == 0 {
            let cw = 0.7_f32;
            push_ramp_quad(
                verts,
                idxs,
                to_w(lx0, y0 + 0.14, -cw),
                to_w(lx1, y1 + 0.14, -cw),
                to_w(lx1, y1 + 0.14, cw),
                to_w(lx0, y0 + 0.14, cw),
                [0.0, 1.0, 0.0],
                white,
                MAT_DEFAULT,
            );
        }
    }
}

/// Emits a 3D diagonal bar in the YZ plane of a signal post (for authentic 45° German Andreaskreuz).
#[allow(clippy::too_many_arguments)]
fn push_diagonal_bar_3d(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    yaw: f32,
    lx: f32,
    cy: f32,
    ang: f32,
    t0: f32,
    t1: f32,
    half_w: f32,
    half_thick: f32,
    color: [f32; 3],
) {
    let (rc, rs) = (yaw.cos(), yaw.sin());
    let (ca, sa) = (ang.cos(), ang.sin());
    let to_w = |x: f32, y: f32, z: f32| -> [f32; 3] {
        [
            origin[0] + x * rc - z * rs,
            origin[1] + y,
            origin[2] + x * rs + z * rc,
        ]
    };
    let pt = |x: f32, t: f32, s: f32| -> [f32; 3] {
        let ly = cy + t * sa - s * ca;
        let lz = t * ca + s * sa;
        to_w(x, ly, lz)
    };
    let xf = lx - half_thick;
    let xb = lx + half_thick;
    let n_front = [-rc, 0.0, -rs];
    let n_back = [rc, 0.0, rs];
    push_ramp_quad(verts, idxs, pt(xf, t0, -half_w), pt(xf, t1, -half_w), pt(xf, t1, half_w), pt(xf, t0, half_w), n_front, color, MAT_DEFAULT);
    push_ramp_quad(verts, idxs, pt(xb, t0, -half_w), pt(xb, t0, half_w), pt(xb, t1, half_w), pt(xb, t1, -half_w), n_back, color, MAT_DEFAULT);
    // Side edges
    let n_side_p = [0.0, -ca, sa];
    let n_side_m = [0.0, ca, -sa];
    push_ramp_quad(verts, idxs, pt(xf, t0, half_w), pt(xf, t1, half_w), pt(xb, t1, half_w), pt(xb, t0, half_w), n_side_p, color, MAT_DEFAULT);
    push_ramp_quad(verts, idxs, pt(xf, t0, -half_w), pt(xb, t0, -half_w), pt(xb, t1, -half_w), pt(xf, t1, -half_w), n_side_m, color, MAT_DEFAULT);
}

/// Emits static 3D German level crossings: continuous multi-track concrete deck, smooth
/// outer S-curved approach ramps, German StVO 201 Andreaskreuz + Lichtzeichen road signals,
/// and trackside DB Bü 0 / Bü 1 train monitoring signals.
pub fn push_level_crossings_static_3d(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    crossings: &[LevelCrossing],
) {
    let concrete = [0.54, 0.56, 0.59];
    let apron = [0.27, 0.29, 0.33];
    let white = [0.95, 0.96, 0.98];
    let red = [0.84, 0.12, 0.12];
    let yellow = [0.95, 0.78, 0.10];
    let housing = [0.07, 0.09, 0.12];
    let dark_stripe = [0.10, 0.12, 0.15];
    let unlit = [0.16, 0.18, 0.22];

    for c in crossings {
        let road_origin = [c.x as f32, c.z as f32, c.y as f32];
        let road_yaw = c.road_angle_rad as f32;
        let rw = c.road_width_mm as f32;
        let (x_inner, ramp_len, _, stop_x_f64) = crossing_ramp_spans(c);
        let deck_half_x = x_inner as f32;
        let stop_x = stop_x_f64 as f32;
        let curb_z = rw * 0.56 + 7.0;

        // Continuous concrete crossing deck spanning all crossed tracks along the road axis
        let deck_top = RAIL_TOP_Y_MM as f32 - 0.3;
        let deck_bot = 2.0_f32;
        push_rotated_box_mat(
            verts,
            idxs,
            road_origin,
            road_yaw,
            [0.0, (deck_top + deck_bot) * 0.5, 0.0],
            [deck_half_x * 2.0 + 0.6, deck_top - deck_bot, rw * 1.06],
            concrete,
            MAT_DEFAULT,
        );
        // Per-track rail-aligned concrete apron planks for skewed crossings
        for trk in &c.tracks {
            let rail_origin = [trk.x as f32, c.z as f32, trk.y as f32];
            push_rotated_box_mat(
                verts,
                idxs,
                rail_origin,
                trk.rail_angle_rad as f32,
                [0.0, (deck_top + deck_bot) * 0.5, 0.0],
                [rw * 1.04, deck_top - deck_bot - 0.06, (trk.gauge_mm * 1.80) as f32],
                concrete,
                MAT_DEFAULT,
            );
        }

        // Outer road approach ramps, white stop bars, and ONE pair of German road signals
        let (rc, rs) = (road_yaw.cos(), road_yaw.sin());
        for &dir_s in &[-1.0_f32, 1.0_f32] {
            push_crossing_ramp_3d(
                verts,
                idxs,
                road_origin,
                road_yaw,
                dir_s,
                deck_half_x,
                ramp_len as f32,
                rw,
                ROAD_TOP_Y_MM as f32,
                deck_top,
                apron,
                concrete,
                white,
            );
            push_rotated_box_mat(
                verts,
                idxs,
                road_origin,
                road_yaw,
                [dir_s * stop_x, ROAD_TOP_Y_MM as f32 + 0.3, 0.0],
                [3.4, 0.5, rw * 0.86],
                white,
                MAT_DEFAULT,
            );

            // German BÜ road signal post on right-hand curb for approaching road traffic
            let post_yaw = if dir_s < 0.0 {
                road_yaw
            } else {
                road_yaw + std::f32::consts::PI
            };
            let lx = dir_s * (stop_x + 4.0);
            let lz = -dir_s * curb_z;
            let post_origin = [
                c.x as f32 + lx * rc - lz * rs,
                c.z as f32,
                c.y as f32 + lx * rs + lz * rc,
            ];
            // Concrete plinth & red-white striped mast
            push_rotated_box_mat(verts, idxs, post_origin, post_yaw, [0.0, 2.0, 0.0], [7.0, 4.0, 7.0], concrete, MAT_DEFAULT);
            push_rotated_box_mat(verts, idxs, post_origin, post_yaw, [0.0, 17.5, 0.0], [2.2, 29.0, 2.2], white, MAT_DEFAULT);
            for &band_y in &[9.0_f32, 17.0] {
                push_rotated_box_mat(verts, idxs, post_origin, post_yaw, [0.0, band_y, 0.0], [2.45, 4.2, 2.45], red, MAT_DEFAULT);
            }

            // Authentic German vertical Lichtzeichen head (black shield with crisp white border)
            push_rotated_box_mat(verts, idxs, post_origin, post_yaw, [-0.35, 32.5, 0.0], [1.6, 13.4, 8.4], white, MAT_DEFAULT);
            push_rotated_box_mat(verts, idxs, post_origin, post_yaw, [-0.85, 32.5, 0.0], [2.0, 11.8, 6.8], housing, MAT_DEFAULT);
            // Upper red lens + lower amber lens + sun visors
            for &ly_lamp in &[35.1_f32, 29.9] {
                push_rotated_box_mat(verts, idxs, post_origin, post_yaw, [-2.05, ly_lamp, 0.0], [0.7, 3.4, 3.4], unlit, MAT_DEFAULT);
                push_rotated_box_mat(verts, idxs, post_origin, post_yaw, [-2.6, ly_lamp + 2.0, 0.0], [2.2, 0.45, 4.0], housing, MAT_DEFAULT);
            }

            // Authentic German StVO 201 Andreaskreuz (45° diagonal X, white arms with red tips)
            let cross_y = 20.8_f32;
            let cross_x = -1.55_f32;
            for &ang in &[std::f32::consts::FRAC_PI_4, -std::f32::consts::FRAC_PI_4] {
                push_diagonal_bar_3d(verts, idxs, post_origin, post_yaw, cross_x, cross_y, ang, -6.8, 6.8, 1.35, 0.42, white);
                push_diagonal_bar_3d(verts, idxs, post_origin, post_yaw, cross_x - 0.12, cross_y, ang, 3.8, 6.85, 1.38, 0.36, red);
                push_diagonal_bar_3d(verts, idxs, post_origin, post_yaw, cross_x - 0.12, cross_y, ang, -6.85, -3.8, 1.38, 0.36, red);
            }
        }

        // Trackside German DB Bü 0 / Bü 1 train monitoring signals beside each crossed track
        for trk in &c.tracks {
            let rail_yaw = trk.rail_angle_rad as f32;
            let (tc, ts) = (rail_yaw.cos(), rail_yaw.sin());
            let along_dist = rw * 0.58 + 18.0;
            let lat_dist = trk.gauge_mm as f32 * 0.95 + 11.0;

            for &dir_r in &[-1.0_f32, 1.0_f32] {
                let sig_yaw = if dir_r < 0.0 {
                    rail_yaw
                } else {
                    rail_yaw + std::f32::consts::PI
                };
                let lx = dir_r * along_dist;
                let lz = -dir_r * lat_dist;
                let sig_origin = [
                    trk.x as f32 + lx * tc - lz * ts,
                    c.z as f32,
                    trk.y as f32 + lx * ts + lz * tc,
                ];
                // Plinth + black-and-white striped Bü mast (Mastschild)
                push_rotated_box_mat(verts, idxs, sig_origin, sig_yaw, [0.0, 1.8, 0.0], [5.8, 3.6, 5.8], concrete, MAT_DEFAULT);
                push_rotated_box_mat(verts, idxs, sig_origin, sig_yaw, [0.0, 14.5, 0.0], [2.0, 23.0, 2.0], white, MAT_DEFAULT);
                for &band_y in &[7.5_f32, 14.5, 21.5] {
                    push_rotated_box_mat(verts, idxs, sig_origin, sig_yaw, [0.0, band_y, 0.0], [2.25, 3.4, 2.25], dark_stripe, MAT_DEFAULT);
                }
                // Square black Bü shield with crisp white border
                push_rotated_box_mat(verts, idxs, sig_origin, sig_yaw, [-0.35, 28.0, 0.0], [1.6, 10.8, 10.8], white, MAT_DEFAULT);
                push_rotated_box_mat(verts, idxs, sig_origin, sig_yaw, [-0.85, 28.0, 0.0], [2.0, 9.2, 9.2], housing, MAT_DEFAULT);
                // Lower yellow reflector bar (Bü 0 / Bü 1 marker)
                push_rotated_box_mat(verts, idxs, sig_origin, sig_yaw, [-1.95, 25.2, 0.0], [0.65, 1.5, 6.2], yellow, MAT_DEFAULT);
                // Upper white monitoring lamp housing + visor
                push_rotated_box_mat(verts, idxs, sig_origin, sig_yaw, [-1.95, 29.6, 0.0], [0.7, 3.1, 3.1], unlit, MAT_DEFAULT);
                push_rotated_box_mat(verts, idxs, sig_origin, sig_yaw, [-2.5, 31.4, 0.0], [2.0, 0.45, 3.8], housing, MAT_DEFAULT);
            }
        }
    }
}

/// Emits active emissive 3D lights on closed level crossings:
/// - Bright red German road Lichtzeichen lamp on the two outer road approaches
/// - Bright white German DB Bü 1 train monitoring lamp on each crossed track's Bü signals
pub fn push_level_crossing_lights_3d(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    crossings: &[LevelCrossing],
    closed: &[bool],
    flash_time: f64,
) {
    let pulse = 0.88 + 0.12 * (flash_time * 6.0).sin().abs() as f32;
    let glow_mat = [0.25, 0.0, 1.40];
    let bright_red = [1.0, 0.12 * pulse, 0.08 * pulse];
    let bright_white = [1.0, 0.98, 0.90];

    for (idx, c) in crossings.iter().enumerate() {
        if !closed.get(idx).copied().unwrap_or(false) {
            continue;
        }
        let road_yaw = c.road_angle_rad as f32;
        let rw = c.road_width_mm as f32;
        let (_, _, _, stop_x_f64) = crossing_ramp_spans(c);
        let stop_x = stop_x_f64 as f32;
        let curb_z = rw * 0.56 + 7.0;
        let (rc, rs) = (road_yaw.cos(), road_yaw.sin());

        // 1. German road Lichtzeichen glowing red lamp (upper red lens) on both outer approaches
        for &dir_s in &[-1.0_f32, 1.0_f32] {
            let post_yaw = if dir_s < 0.0 {
                road_yaw
            } else {
                road_yaw + std::f32::consts::PI
            };
            let lx = dir_s * (stop_x + 4.0);
            let lz = -dir_s * curb_z;
            let post_origin = [
                c.x as f32 + lx * rc - lz * rs,
                c.z as f32,
                c.y as f32 + lx * rs + lz * rc,
            ];
            push_rotated_box_mat(
                verts,
                idxs,
                post_origin,
                post_yaw,
                [-2.45, 35.1, 0.0],
                [0.9, 3.2, 3.2],
                bright_red,
                glow_mat,
            );
        }

        // 2. German DB Bü 1 glowing white train monitoring lamp on every crossed track
        for trk in &c.tracks {
            let rail_yaw = trk.rail_angle_rad as f32;
            let (tc, ts) = (rail_yaw.cos(), rail_yaw.sin());
            let along_dist = rw * 0.58 + 18.0;
            let lat_dist = trk.gauge_mm as f32 * 0.95 + 11.0;

            for &dir_r in &[-1.0_f32, 1.0_f32] {
                let sig_yaw = if dir_r < 0.0 {
                    rail_yaw
                } else {
                    rail_yaw + std::f32::consts::PI
                };
                let lx = dir_r * along_dist;
                let lz = -dir_r * lat_dist;
                let sig_origin = [
                    trk.x as f32 + lx * tc - lz * ts,
                    c.z as f32,
                    trk.y as f32 + lx * ts + lz * tc,
                ];
                push_rotated_box_mat(
                    verts,
                    idxs,
                    sig_origin,
                    sig_yaw,
                    [-2.35, 29.6, 0.0],
                    [0.9, 2.9, 2.9],
                    bright_white,
                    glow_mat,
                );
            }
        }
    }
}
