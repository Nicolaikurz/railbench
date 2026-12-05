//! 3D model of the DR Baureihe 243 ("Weiße Lady" / LEW Hennigsdorf) Bo'Bo' electric locomotive.
//!
//! All dimensions are in H0 (1:87) scale millimeters matching prototype 16,640 mm over
//! buffers (`191.2 mm` -> `±95.6 mm` in X, `y = 0` rail head, `z = ±17.0 mm` half-width).

use super::loco_builder::{LocoAnimState, LocoBuilder, Mat, PrimBuilder, TrainPose};
use crate::viewer3d::{cross3, normalize3, Vertex3D};

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Pushes a planar/nearly-planar quad whose triangle winding and normal automatically
/// face toward `outward_ref`, guaranteeing watertight faceted hulls on both mirrored ends.
fn push_quad_oriented(
    b: &mut LocoBuilder<'_>,
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    p3: [f32; 3],
    outward_ref: [f32; 3],
    m: Mat,
) {
    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
    let n_raw = normalize3(cross3(e1, e2));
    let dot = n_raw[0] * outward_ref[0] + n_raw[1] * outward_ref[1] + n_raw[2] * outward_ref[2];
    if dot >= 0.0 {
        b.push_raw_quad(p0, p1, p2, p3, n_raw, m);
    } else {
        let n_inv = [-n_raw[0], -n_raw[1], -n_raw[2]];
        b.push_raw_quad(p0, p3, p2, p1, n_inv, m);
    }
}

/// Returns the cab end X coordinate at a given vertical Y height on the `+X` face.
#[inline]
fn cab_front_x(y: f32) -> f32 {
    if y <= 26.2 {
        // Lower apron slopes forward to the LEW Knickfront waist crease
        lerp(89.6, 91.2, ((y - 16.4) / (26.2 - 16.4)).clamp(0.0, 1.0))
    } else if y <= 38.6 {
        // Upper cab face raked back to the roof forehead brow
        lerp(91.2, 87.4, ((y - 26.2) / (38.6 - 26.2)).clamp(0.0, 1.0))
    } else if y <= 41.8 {
        lerp(87.4, 82.6, ((y - 38.6) / (41.8 - 38.6)).clamp(0.0, 1.0))
    } else {
        lerp(82.6, 75.0, ((y - 41.8) / (43.8 - 41.8)).clamp(0.0, 1.0))
    }
}

/// Builds a detailed DR Baureihe 243 ("Weiße Lady" / LEW Hennigsdorf prototype hull)
/// Bo'Bo' electric locomotive in H0 scale (`191.2 mm` over buffers x `34.2 mm` width).
pub fn push_br243_3d(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    pose: TrainPose,
    anim: LocoAnimState,
) {
    let mut b = LocoBuilder::new(verts, idxs, pose);

    // Authentic DR Bordeaux-Red + Ivory ("Weiße Lady" prototype geometry) palette
    let bordeaux = Mat::matte(0x8a1a1c, 0.36);
    let ivory = Mat::matte(0xe8dec5, 0.32);
    let roof_grey = Mat::matte(0x70757d, 0.56);
    let dark_roof_grille = Mat::matte(0x282b30, 0.72);
    let chassis_grey = Mat::matte(0x272a2f, 0.65);
    let buffer_red = Mat::matte(0xad1e1e, 0.42);
    let rubber_black = Mat::matte(0x16171a, 0.85);
    let dark_steel = Mat::metal(0x3a3f47, 0.48, 0.62);
    let chrome = Mat::metal(0xc4cbd6, 0.22, 0.88);
    let wheel_steel = Mat::metal(0x9ea6b2, 0.26, 0.84);
    let insulator_brown = Mat::matte(0x75301e, 0.35);
    let copper = Mat::metal(0xc26b33, 0.28, 0.86);
    let louver_slat = Mat::metal(0x94999e, 0.36, 0.52);
    let panto_red = Mat::matte(0xb32020, 0.38);
    let brass_plate = Mat::metal(0xc8a43d, 0.30, 0.82);
    let uic_orange = Mat::matte(0xd9571a, 0.45);

    let cab_glass = Mat::warm_window(0x3b4d5c, 0.55);
    let warm_headlight = Mat::emissive(0xfff4c2, 1.55);
    let red_taillight = Mat::emissive(0xef4444, 1.20);
    let lamp_off = Mat::glass(0x94a3b8);
    let tail_off = Mat::glass(0x6b2222);

    // =========================================================================
    // 1. WATERTIGHT FACETED KNICKFRONT BODY SHELL & WRAP-AROUND IVORY WAIST
    // =========================================================================
    #[derive(Clone, Copy)]
    struct Station {
        y: f32,
        xf: f32,
        zf: f32,
        xs: f32,
        zs: f32,
    }
    let st = [
        Station { y: 16.4, xf: 89.60, zf: 14.8, xs: 83.5, zs: 17.0 },  // 0: Lower skirt bottom
        Station { y: 22.8, xf: 90.645, zf: 14.8, xs: 83.5, zs: 17.0 }, // 1: Ivory stripe bottom
        Station { y: 26.2, xf: 91.20, zf: 14.8, xs: 83.5, zs: 17.0 },  // 2: Knickfront peak / stripe top
        Station { y: 38.6, xf: 87.40, zf: 14.6, xs: 83.5, zs: 17.0 },  // 3: Upper forehead brow
        Station { y: 41.8, xf: 82.60, zf: 13.6, xs: 79.0, zs: 14.8 },  // 4: Cantrail / roof cove top
        Station { y: 43.8, xf: 75.00, zf: 11.4, xs: 75.0, zs: 11.6 },  // 5: Flat roof crown
    ];
    let band_mats = [bordeaux, ivory, bordeaux, roof_grey, roof_grey];

    // Side body loft from -xs to +xs + bottom plate + roof crown deck
    for (k, &mat) in band_mats.iter().enumerate() {
        let s0 = st[k];
        let s1 = st[k + 1];
        for sz in [-1.0_f32, 1.0] {
            push_quad_oriented(
                &mut b,
                [-s0.xs, s0.y, sz * s0.zs],
                [s0.xs, s0.y, sz * s0.zs],
                [s1.xs, s1.y, sz * s1.zs],
                [-s1.xs, s1.y, sz * s1.zs],
                [0.0, (s0.zs - s1.zs).max(0.0) * 0.4, sz],
                mat,
            );
        }
    }
    let s_top = st[5];
    push_quad_oriented(
        &mut b,
        [-s_top.xs, s_top.y, -s_top.zs],
        [s_top.xs, s_top.y, -s_top.zs],
        [s_top.xs, s_top.y, s_top.zs],
        [-s_top.xs, s_top.y, s_top.zs],
        [0.0, 1.0, 0.0],
        roof_grey,
    );
    let s_bot = st[0];
    push_quad_oriented(
        &mut b,
        [-s_bot.xs, s_bot.y, -s_bot.zs],
        [s_bot.xs, s_bot.y, -s_bot.zs],
        [s_bot.xs, s_bot.y, s_bot.zs],
        [-s_bot.xs, s_bot.y, s_bot.zs],
        [0.0, -1.0, 0.0],
        chassis_grey,
    );

    // Mirrored front & rear Knickfront noses, 45-deg corner chamfers, and cab roof brows
    for sx in [-1.0_f32, 1.0] {
        for (k, &mat) in band_mats.iter().enumerate() {
            let s0 = st[k];
            let s1 = st[k + 1];

            // Center flat cab face across z = -zf..+zf
            push_quad_oriented(
                &mut b,
                [sx * s0.xf, s0.y, -s0.zf],
                [sx * s0.xf, s0.y, s0.zf],
                [sx * s1.xf, s1.y, s1.zf],
                [sx * s1.xf, s1.y, -s1.zf],
                [sx, if k == 0 || k == 1 { -0.15 } else { 0.35 }, 0.0],
                mat,
            );

            // Chamfered cab corner pillars & roof brow corners
            for sz in [-1.0_f32, 1.0] {
                push_quad_oriented(
                    &mut b,
                    [sx * s0.xf, s0.y, sz * s0.zf],
                    [sx * s0.xs, s0.y, sz * s0.zs],
                    [sx * s1.xs, s1.y, sz * s1.zs],
                    [sx * s1.xf, s1.y, sz * s1.zf],
                    [sx * 0.72, if k >= 3 { 0.45 } else { 0.1 }, sz * 0.72],
                    mat,
                );
            }
        }

        // Underside overhang closing the nose down to y = 16.4
        push_quad_oriented(
            &mut b,
            [sx * s_bot.xs, s_bot.y, -s_bot.zs],
            [sx * s_bot.xs, s_bot.y, s_bot.zs],
            [sx * s_bot.xf, s_bot.y, s_bot.zf],
            [sx * s_bot.xf, s_bot.y, -s_bot.zf],
            [0.0, -1.0, 0.0],
            chassis_grey,
        );
    }

    // Main underframe solebar beam & side skirt trim below y = 16.4
    b.rbox([0.0, 14.8, 0.0], [178.0, 3.2, 28.4], chassis_grey);

    // =========================================================================
    // 2. SIGNATURE SIDE FLANK SICKEN (5 HORIZONTAL BEADS), ROOF-COVE LOUVERS,
    //    CAB DOORS & MACHINE ROOM WINDOWS
    // =========================================================================
    for sz in [-1.0_f32, 1.0] {
        // 5 continuous horizontal side ribs ("Sicken") across machine room (X = -58.5..+58.5)
        for idx in 0..5 {
            let sy = 27.1 + idx as f32 * 1.15;
            b.rbox([0.0, sy, sz * 17.04], [117.0, 0.46, 0.28], bordeaux);
        }

        // High horizontal roof-cove louver band ("Lüfterband"): 6 angled bays per side
        let cantrail_tilt = sz * (17.0_f32 - 14.8).atan2(41.8 - 38.6);
        for bx in [-45.0_f32, -27.0, -9.0, 9.0, 27.0, 45.0] {
            b.obox(
                [bx, 40.15, sz * 15.96],
                [13.4, 2.75, 0.35],
                [cantrail_tilt, 0.0, 0.0],
                dark_roof_grille,
            );
            for slat in 0..4 {
                let t = (slat as f32 + 0.5) / 4.0 - 0.5;
                let sy = 40.15 + t * 2.15;
                let sz_pos = lerp(17.0, 14.8, (sy - 38.6) / (41.8 - 38.6));
                b.obox(
                    [bx, sy, sz * (sz_pos + 0.14)],
                    [12.4, 0.24, 0.26],
                    [cantrail_tilt, 0.0, 0.0],
                    louver_slat,
                );
            }
        }

        // Two small rectangular machine-room windows per side (symmetric mid-flank)
        for wx in [-36.0_f32, 36.0] {
            b.rbox([wx, 34.4, sz * 17.05], [7.2, 3.8, 0.32], rubber_black);
            b.rbox([wx, 34.4, sz * 17.16], [5.8, 2.6, 0.26], cab_glass);
        }

        // Cab side windows, sliding divider sash, rain strip, doors, grab rails & boarding steps
        for sx in [-1.0_f32, 1.0] {
            let w_x = sx * 76.2;
            b.rbox([w_x, 31.6, sz * 17.04], [9.6, 6.8, 0.32], rubber_black);
            b.rbox([w_x, 31.6, sz * 17.14], [8.2, 5.4, 0.28], cab_glass);
            b.rbox([w_x - sx * 0.4, 31.6, sz * 17.24], [0.42, 5.6, 0.24], rubber_black);
            b.rbox([w_x, 35.3, sz * 17.25], [10.4, 0.35, 0.45], dark_steel);

            // Folded driver rearview mirror & LEW builder/numberplate
            b.rbox([sx * 82.0, 31.2, sz * 17.42], [0.7, 2.8, 1.1], rubber_black);
            b.rbox([w_x, 24.5, sz * 17.16], [10.2, 2.1, 0.24], brass_plate);

            // Recessed cab access door (X = ±65.0) + door window + grab rails + boarding step
            let d_x = sx * 65.0;
            b.rbox([d_x, 27.0, sz * 16.92], [7.2, 19.2, 0.36], dark_steel);
            b.rbox([d_x, 27.0, sz * 17.0], [6.2, 18.4, 0.26], bordeaux);
            b.rbox([d_x, 24.5, sz * 17.06], [6.2, 3.4, 0.24], ivory);
            b.rbox([d_x, 31.8, sz * 17.08], [4.0, 5.2, 0.28], rubber_black);
            b.rbox([d_x, 31.8, sz * 17.16], [3.0, 4.2, 0.24], cab_glass);
            for gx in [d_x - 4.1, d_x + 4.1] {
                b.cyl_y([gx, 24.5, sz * 17.48], 0.22, 0.22, 12.6, 6, chrome);
            }
            b.rbox([d_x, 14.5, sz * 16.2], [7.8, 3.6, 2.6], chassis_grey);
            b.rbox([d_x, 13.0, sz * 16.7], [7.4, 0.45, 2.2], chrome);
            b.rbox([d_x, 15.0, sz * 16.6], [7.4, 0.45, 1.8], chrome);
        }
    }

    // =========================================================================
    // 3. CAB FRONT DETAILS: UPPER HEADLIGHT ABOVE WINDSHIELDS, DUAL OPTICS,
    //    GRAB RAILS, SNOWPLOW & BUFFER BEAM
    // =========================================================================
    let upper_rake = (91.2_f32 - 87.4).atan2(38.6 - 26.2); // ~0.2973 rad
    let lower_slope = (91.2_f32 - 89.6).atan2(26.2 - 16.4); // ~0.1618 rad

    for sx in [-1.0_f32, 1.0] {
        let is_front_end = sx > 0.0;
        let main_is_lit = anim.headlights_on && (is_front_end == anim.forward_lights);
        let tail_is_lit = anim.headlights_on && (is_front_end != anim.forward_lights);
        let end_headlight = if main_is_lit { warm_headlight } else { lamp_off };
        let end_taillight = if tail_is_lit { red_taillight } else { tail_off };

        // Forehead rain gutter at y = 38.6 across the upper brow
        b.obox(
            [sx * 87.55, 38.6, 0.0],
            [0.55, 0.40, 29.0],
            [0.0, 0.0, sx * upper_rake],
            dark_steel,
        );

        // Twin panoramic raked windshields (y = 28.0..35.4, z = ±6.8) with wipers & center mullion
        let wy = 31.7;
        let wx = sx * cab_front_x(wy);
        for sz in [-1.0_f32, 1.0] {
            b.obox(
                [wx + sx * 0.10, wy, sz * 6.8],
                [0.40, 7.4, 9.6],
                [0.0, 0.0, sx * upper_rake],
                rubber_black,
            );
            b.obox(
                [wx + sx * 0.24, wy, sz * 6.8],
                [0.24, 6.2, 8.4],
                [0.0, 0.0, sx * upper_rake],
                cab_glass,
            );
            b.obox(
                [wx + sx * 1.15, 29.4, sz * 6.0],
                [0.18, 3.6, 0.35],
                [0.28 * sz, 0.0, sx * upper_rake],
                rubber_black,
            );
        }

        // *** 3rd UPPER CENTER HEADLIGHT ("Oberes Spitzenlicht") ABOVE WINDSHIELDS ***
        let uh_y = 37.1; // Forehead space between windshields (35.4) and roof brow (38.6)
        let uh_x = sx * cab_front_x(uh_y);
        b.obox(
            [uh_x + sx * 0.20, uh_y, 0.0],
            [0.65, 2.4, 3.2],
            [0.0, 0.0, sx * upper_rake],
            rubber_black,
        );
        b.obox(
            [uh_x + sx * 0.42, uh_y, 0.0],
            [0.35, 1.7, 2.2],
            [0.0, 0.0, sx * upper_rake],
            chrome,
        );
        b.obox(
            [uh_x + sx * 0.56, uh_y, 0.0],
            [0.24, 1.35, 1.75],
            [0.0, 0.0, sx * upper_rake],
            end_headlight,
        );

        // Horizontal UIC waist grab rail directly at the Knickfront crease (y = 26.5)
        let rail_x = sx * (cab_front_x(26.5) + 0.85);
        b.cyl_z([rail_x, 26.5, 0.0], 0.24, 0.24, 26.0, 8, ivory);
        for gz in [-12.2_f32, 0.0, 12.2] {
            b.rbox([rail_x - sx * 0.45, 26.5, gz], [1.0, 0.35, 0.35], ivory);
        }

        // Vertical corner grab rails flanking the Knickfront chamfer
        for sz in [-1.0_f32, 1.0] {
            b.cyl_y([sx * 89.2, 29.5, sz * 15.8], 0.24, 0.24, 10.6, 8, chrome);
        }

        // *** LOWER DUAL-OPTIC RECESSED LAMP CLUSTERS ON SLOPED LOWER APRON ***
        let lh_y = 19.8;
        let lh_x = sx * cab_front_x(lh_y);
        for sz in [-1.0_f32, 1.0] {
            b.obox(
                [lh_x + sx * 0.18, lh_y, sz * 10.8],
                [0.65, 3.0, 6.2],
                [0.0, 0.0, -sx * lower_slope],
                rubber_black,
            );
            b.obox(
                [lh_x + sx * 0.45, lh_y, sz * 12.0],
                [0.32, 2.2, 2.3],
                [0.0, 0.0, -sx * lower_slope],
                chrome,
            );
            b.obox(
                [lh_x + sx * 0.58, lh_y, sz * 12.0],
                [0.22, 1.75, 1.85],
                [0.0, 0.0, -sx * lower_slope],
                end_headlight,
            );
            b.obox(
                [lh_x + sx * 0.45, lh_y, sz * 9.5],
                [0.32, 1.8, 1.7],
                [0.0, 0.0, -sx * lower_slope],
                chrome,
            );
            b.obox(
                [lh_x + sx * 0.58, lh_y, sz * 9.5],
                [0.22, 1.35, 1.3],
                [0.0, 0.0, -sx * lower_slope],
                end_taillight,
            );
        }

        // Front center UIC socket & number plate "243 001"
        b.obox(
            [lh_x + sx * 0.22, 19.6, 0.0],
            [0.35, 2.2, 7.6],
            [0.0, 0.0, -sx * lower_slope],
            rubber_black,
        );
        b.obox(
            [lh_x + sx * 0.36, 19.6, 0.0],
            [0.22, 1.4, 6.4],
            [0.0, 0.0, -sx * lower_slope],
            ivory,
        );
        b.rbox([sx * (cab_front_x(18.0) + 0.5), 18.0, sx * 4.5], [1.1, 1.4, 1.5], uic_orange);

        // Red buffer beam + angled steel snowplow + shunter steps + buffers (to X = ±95.6)
        b.rbox([sx * 89.8, 12.8, 0.0], [3.2, 4.6, 29.8], buffer_red);
        b.obox([sx * 87.2, 8.2, 5.8], [2.4, 5.2, 12.5], [0.0, sx * 0.24, 0.0], dark_steel);
        b.obox([sx * 87.2, 8.2, -5.8], [2.4, 5.2, 12.5], [0.0, -sx * 0.24, 0.0], dark_steel);
        for sz in [-1.0_f32, 1.0] {
            b.rbox([sx * 90.2, 9.5, sz * 13.5], [2.2, 0.5, 2.4], chrome);
            b.cyl_y([sx * 90.9, 10.2, sz * 14.4], 0.2, 0.2, 4.0, 6, ivory);
        }
        b.push_buffer_beam_details(sx * 91.4, 12.6, sx, dark_steel, rubber_black);
    }

    // =========================================================================
    // 4. AUTHENTIC 3 ANGULAR ROOF DACHHAUBEN, HV BUSBAR & DUAL PANTOGRAPHS
    // =========================================================================
    for hx in [-22.5_f32, 0.0, 22.5] {
        b.rbox([hx, 44.35, 0.0], [18.8, 1.45, 17.4], roof_grey);
        b.rbox([hx, 45.10, 0.0], [16.8, 0.35, 14.8], dark_roof_grille);
        for fin in -4..=4 {
            b.rbox([hx + fin as f32 * 1.7, 45.28, 0.0], [0.42, 0.22, 13.8], louver_slat);
        }
    }

    // Galvanized roof walkways on both sides
    for sz in [-1.0_f32, 1.0] {
        b.rbox([0.0, 44.02, sz * 9.8], [76.0, 0.35, 2.2], louver_slat);
    }

    // Air-blast main circuit breaker, earthing switch, insulators & copper HV busbar
    b.rbox([12.0, 44.5, 6.2], [5.8, 1.1, 3.6], dark_steel);
    b.cyl_y([12.0, 46.2, 6.2], 0.65, 0.55, 2.6, 10, insulator_brown);
    b.cyl_x([14.2, 47.4, 6.2], 0.35, 0.35, 5.2, 8, copper);
    b.cyl_x([0.0, 45.9, -6.2], 0.22, 0.22, 92.0, 8, copper);
    for ix in [-40.0_f32, -24.0, -8.0, 8.0, 24.0, 40.0] {
        b.cyl_y([ix, 44.8, -6.2], 0.48, 0.42, 1.8, 8, insulator_brown);
    }

    // Signal air horns on cab roof overhangs
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            b.cyl_x([sx * 73.5, 44.6, sz * 4.5], 0.25, 0.65, 2.4, 8, dark_steel);
        }
    }

    // Dual single-arm pantographs (SBS/VEM style) at X = ±50.5 mm
    let panto_h = if anim.pantograph_up { 1.0 } else { 0.0 };
    for sx in [-1.0_f32, 1.0] {
        push_single_arm_pantograph(
            &mut b,
            sx * 50.5,
            43.8,
            sx,
            panto_h,
            panto_red,
            insulator_brown,
            chrome,
        );
    }

    // =========================================================================
    // 5. UNDERFRAME TRANSFORMER, COOLING FINS, TANKS & LEW BO'BO' BOGIES
    // =========================================================================
    b.rbox([0.0, 10.6, 0.0], [34.0, 9.6, 19.0], chassis_grey);
    for fx in (-14..=14).step_by(3) {
        b.rbox([fx as f32, 10.4, 0.0], [0.5, 7.6, 20.6], dark_steel);
    }
    for sz in [-1.0_f32, 1.0] {
        b.cyl_x([24.0, 10.5, sz * 11.4], 2.7, 2.7, 13.0, 12, chassis_grey);
        b.rbox([-24.0, 10.5, sz * 11.0], [13.5, 5.2, 5.4], dark_steel);
    }
    b.rbox([27.0, 4.4, 11.8], [5.8, 1.3, 2.6], chrome); // PZB inductive magnet

    let wheel_r = 7.2_f32;
    let bogie_span_x = 48.8_f32;
    let axle_half_sep = 16.1_f32;

    for bogie_sx in [-1.0_f32, 1.0] {
        let bx = bogie_sx * bogie_span_x;

        for axle_sx in [-1.0_f32, 1.0] {
            let ax = bx + axle_sx * axle_half_sep;
            b.push_solid_wheelset(ax, wheel_r, anim.wheel_angle, wheel_steel, dark_steel, dark_steel);
            for sz in [-1.0_f32, 1.0] {
                b.rbox([ax, wheel_r, sz * 11.9], [3.8, 3.6, 2.4], dark_steel);
                for sx_sp in [-1.0_f32, 1.0] {
                    b.cyl_y(
                        [ax + sx_sp * 2.5, wheel_r + 2.5, sz * 11.9],
                        0.85,
                        0.85,
                        2.8,
                        8,
                        chassis_grey,
                    );
                }
                b.cyl_y([ax - axle_sx * 4.4, wheel_r + 2.2, sz * 12.1], 0.45, 0.45, 3.8, 8, panto_red);
                b.rbox([ax - axle_sx * 5.8, wheel_r, sz * 8.4], [1.4, 2.8, 1.8], rubber_black);
            }
        }

        // Heavy welded LEW Bo'Bo' sideframes + secondary flexicoil springs & yaw damper
        for sz in [-1.0_f32, 1.0] {
            b.rbox([bx, wheel_r + 4.4, sz * 11.6], [39.6, 2.6, 2.2], chassis_grey);
            b.rbox([bx, wheel_r + 1.6, sz * 11.6], [18.5, 4.4, 2.5], chassis_grey);
            for sp_x in [-3.4_f32, 3.4] {
                b.cyl_y([bx + sp_x, wheel_r + 2.4, sz * 12.2], 1.35, 1.35, 4.2, 10, dark_steel);
            }
            b.cyl_x([bx + bogie_sx * 9.5, wheel_r + 4.8, sz * 13.0], 0.45, 0.45, 8.2, 8, panto_red);
            b.cyl_between(
                [bx + bogie_sx * 10.5, wheel_r + 2.8, sz * 10.2],
                [bx + bogie_sx * 14.8, 2.0, sz * 8.4],
                0.22,
                0.22,
                6,
                dark_steel,
            );
        }
        b.rbox([bx, wheel_r + 4.2, 0.0], [11.0, 3.6, 20.5], dark_steel);
    }
}

/// Builds an articulated SBS/VEM single-arm pantograph rising from `base_y`.
/// Lowered (`h = 0.0`) peaks around `51.2 mm`; raised (`h = 1.0`) peaks at `64.4 mm`.
#[allow(clippy::too_many_arguments)]
fn push_single_arm_pantograph(
    b: &mut LocoBuilder<'_>,
    x: f32,
    base_y: f32,
    facing_sx: f32,
    h: f32,
    panto_red: Mat,
    insulator_brown: Mat,
    chrome: Mat,
) {
    for (dx, dz) in [(-4.2_f32, -4.0_f32), (-4.2, 4.0), (4.6, 0.0)] {
        b.cyl_y([x + facing_sx * dx, base_y + 0.7, dz], 0.55, 0.45, 1.4, 8, insulator_brown);
    }
    b.rbox([x, base_y + 1.55, 0.0], [10.4, 0.55, 9.2], panto_red);

    let lower_len = 13.2_f32;
    let upper_len = 13.8_f32;
    let theta_l = lerp(0.18, 0.90, h);
    let theta_u = lerp(0.15, 0.88, h);

    let pivot = [x - facing_sx * 3.8, base_y + 2.0, 0.0];
    let elbow = [
        pivot[0] + facing_sx * lower_len * theta_l.cos(),
        pivot[1] + lower_len * theta_l.sin(),
        0.0,
    ];
    let head_center = [
        elbow[0] - facing_sx * upper_len * theta_u.cos(),
        elbow[1] + upper_len * theta_u.sin(),
        0.0,
    ];

    for sz in [-1.0_f32, 1.0] {
        b.strut_between(
            [pivot[0], pivot[1], sz * 2.6],
            [elbow[0], elbow[1], sz * 2.1],
            0.34,
            0.34,
            panto_red,
        );
        b.strut_between(
            [elbow[0], elbow[1], sz * 1.9],
            [head_center[0], head_center[1], sz * 2.4],
            0.24,
            0.24,
            chrome,
        );
    }
    b.cyl_z(elbow, 0.30, 0.30, 4.6, 8, panto_red);
    b.cyl_z(pivot, 0.32, 0.32, 5.8, 8, panto_red);

    // Rocker collector head with twin graphite contact strips & curved end horns
    b.rbox(head_center, [2.2, 0.32, 6.2], panto_red);
    for dx in [-1.2_f32, 1.2] {
        b.rbox(
            [head_center[0] + dx, head_center[1] + 0.38, 0.0],
            [0.42, 0.30, 18.8],
            chrome,
        );
        for sz in [-1.0_f32, 1.0] {
            b.obox(
                [head_center[0] + dx, head_center[1] + 0.14, sz * 10.3],
                [0.36, 0.26, 2.2],
                [-sz * 0.24, 0.0, 0.0],
                chrome,
            );
        }
    }
}
