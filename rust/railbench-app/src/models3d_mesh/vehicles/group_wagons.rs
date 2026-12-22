//! Parametrische Reisezug- und Güterwagen für die Wagengruppen A/B/C nach NEM 103.
//!
//! Anders als die festen Standardwagen werden diese Modelle aus der Katalog-Länge
//! (Länge über Puffer) und dem halben Drehzapfenabstand aufgebaut. Dadurch sitzen die
//! Drehgestelle im 3D-Modell exakt dort, wo die Simulation sie auf dem Gleis führt, und
//! der Wagenüberhang im Bogen entspricht der jeweiligen Wagengruppe.

use super::{half_gauge_local, push_buffers_and_coupler, push_curved_roof, push_detailed_bogie};
use crate::models3d_mesh::{Mat, ModelBuilder, PrimBuilder};
use crate::viewer3d::Vertex3D;

/// Abstand der Pufferbohle vom Wagenende (H0-mm); die Pufferteller ragen ~5,4 mm darüber hinaus.
const BEAM_INSET: f32 = 4.0;

/// Aufbau eines Güterwagens der Wagengruppe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupFreightStyle {
    /// Gedeckter Schiebewandwagen (Gruppe A).
    SlidingWall,
    /// Rungenwagen mit Holzladung (Gruppe B).
    Stake,
    /// Containertragwagen mit zwei 40-Fuß-Containern (Gruppe C).
    Container,
}

/// Reisezugwagen mit Drehgestellen im Abstand `2 * pivot_half` und Kastenlänge `nom_len - 2 * BEAM_INSET`.
/// `mid_doors` ergänzt Mitteleinstiegstüren (Nahverkehrswagen der Gruppe A).
#[allow(clippy::too_many_arguments)]
pub(super) fn build_group_coach(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    rot_rad: f32,
    pitch_rad: f32,
    size: [f32; 3],
    gauge_mm: f32,
    livery: u32,
    lights_on: bool,
    nom_len: f32,
    pivot_half: f32,
    mid_doors: bool,
) {
    let nom: [f32; 3] = [nom_len, 46.5, 32.5];
    let hg = half_gauge_local(size, nom[2], gauge_mm);
    let mut b = ModelBuilder::new(verts, idxs, origin, rot_rad, size, nom).with_pitch(pitch_rad);

    let body_m = Mat::matte(livery, 0.38);
    let skirt_m = Mat::matte(0x1f2937, 0.60);
    let trim_m = Mat::matte(0xfef3c7, 0.42);
    let roof_m = Mat::metal(0x64748b, 0.48, 0.40);
    let bogie_m = Mat::metal(0x1e293b, 0.54, 0.46);
    let steel_tire = Mat::metal(0xdbe3ec, 0.20, 0.90);
    let alu_m = Mat::metal(0xcbd5e1, 0.24, 0.82);
    let bellows_m = Mat::matte(0x111827, 0.86);
    let win_m = if lights_on { Mat::warm_window(0xfde68a, 0.85) } else { Mat::glass(0x93c5fd) };

    let hl = nom_len * 0.5;
    let beam_x = hl - BEAM_INSET;

    // 1) Untergestell, Unterflur-Ausrüstung, Drehgestelle im Drehzapfenabstand, Puffer
    b.rbox([0.0, 10.0, 0.0], [nom_len - 14.0, 3.6, 28.6], bogie_m);
    b.rbox([-pivot_half * 0.25, 7.0, 0.0], [34.0, 4.4, 21.5], bogie_m);
    b.rbox([pivot_half * 0.3, 7.0, 0.0], [24.0, 4.2, 19.5], bogie_m);
    for &cx in &[-pivot_half, pivot_half] {
        push_detailed_bogie(&mut b, cx, &[-11.5, 11.5], 5.1, hg, bogie_m, bogie_m, steel_tire, alu_m, false);
    }
    push_buffers_and_coupler(&mut b, beam_x, 10.2, 1.0, bogie_m, bogie_m, steel_tire);
    push_buffers_and_coupler(&mut b, -beam_x, 10.2, -1.0, bogie_m, bogie_m, steel_tire);

    // 2) Wagenkasten mit Schürze, Zierlinie und Regenrinne
    let main_len = nom_len - 40.0;
    b.rbox([0.0, 12.2, 0.0], [main_len - 4.0, 3.2, 31.4], skirt_m);
    b.rbox([0.0, 24.4, 0.0], [main_len, 23.2, 31.2], body_m);
    b.rbox([0.0, 18.8, 0.0], [main_len + 2.0, 1.3, 31.6], trim_m);
    b.rbox([0.0, 35.8, 0.0], [nom_len - 12.0, 0.85, 31.6], alu_m);

    // 3) Eingezogene Wagenenden mit Einstiegstüren und Gummiwulstübergängen
    let end_x = hl - 12.5;
    for &dir in &[-1.0_f32, 1.0] {
        b.obox([dir * end_x, 24.2, 0.0], [16.0, 22.8, 28.8], [0.0, 0.0, 0.0], body_m);
        b.rbox([dir * (hl - 3.0), 23.6, 0.0], [5.8, 21.0, 16.5], bellows_m);
        b.rbox([dir * (hl - 2.5), 23.6, 0.0], [6.2, 18.5, 13.5], bogie_m);
        for &side in &[-1.0_f32, 1.0] {
            let dz = side * 14.6;
            b.rbox([dir * end_x, 24.0, dz], [9.8, 21.2, 0.5], body_m);
            b.rbox([dir * end_x, 27.6, dz + side * 0.15], [5.4, 8.2, 0.45], win_m);
            b.rbox([dir * end_x, 10.8, dz + side * 0.4], [9.2, 1.2, 2.2], alu_m);
            b.cyl_y([dir * (hl - 7.0), 22.0, dz + side * 0.45], 0.30, 0.30, 14.0, 8, alu_m);
        }
    }

    // 4) Fensterreihe (Anzahl aus der Kastenlänge), optional Mitteleinstieg
    let pitch = 21.0_f32;
    let mid_gap = if mid_doors { 16.0 } else { 0.0 };
    let usable = main_len - 12.0 - mid_gap;
    let mut n = (usable / pitch).floor().max(2.0) as i32;
    if mid_doors && n % 2 == 1 {
        n -= 1;
    }
    for &side in &[-1.0_f32, 1.0] {
        let sz = side * 15.7;
        for k in 0..n {
            let mut wx = -(n - 1) as f32 * pitch * 0.5 + k as f32 * pitch;
            if mid_doors {
                wx += if k < n / 2 { -mid_gap * 0.5 } else { mid_gap * 0.5 };
            }
            b.rbox([wx, 27.2, sz], [14.8, 10.6, 0.55], alu_m);
            b.rbox([wx, 27.2, sz + side * 0.16], [13.2, 9.0, 0.45], win_m);
            b.rbox([wx, 29.2, sz + side * 0.35], [13.6, 0.55, 0.35], alu_m);
        }
        if mid_doors {
            // Doppelte Schwenkschiebetür in Wagenmitte
            b.rbox([0.0, 22.6, sz + side * 0.1], [12.0, 21.0, 0.5], skirt_m);
            b.rbox([0.0, 27.4, sz + side * 0.3], [9.6, 8.4, 0.4], win_m);
            b.rbox([0.0, 10.8, sz + side * 0.5], [11.0, 1.2, 2.2], alu_m);
        } else {
            b.rbox([0.0, 16.0, sz + side * 0.15], [14.0, 2.2, 0.4], trim_m); // Zuglaufschild
        }
    }

    // 5) Tonnendach mit Lüftern (Anzahl aus der Länge)
    push_curved_roof(&mut b, 0.0, 36.0, nom_len - 12.0, 15.6, 5.4, 14, roof_m);
    let vents = ((main_len / 25.0).floor() as i32 - 1).max(2);
    for k in 0..vents {
        let vx = -(vents - 1) as f32 * 12.5 + k as f32 * 25.0;
        b.cyl_y([vx, 41.6, 0.0], 1.75, 1.75, 1.4, 10, roof_m);
    }
}

/// Drehgestell-Güterwagen der Wagengruppen (Y25-Drehgestelle im Drehzapfenabstand `2 * pivot_half`).
#[allow(clippy::too_many_arguments)]
pub(super) fn build_group_freight(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    origin: [f32; 3],
    rot_rad: f32,
    pitch_rad: f32,
    size: [f32; 3],
    gauge_mm: f32,
    livery: u32,
    nom: [f32; 3],
    pivot_half: f32,
    style: GroupFreightStyle,
) {
    let hg = half_gauge_local(size, nom[2], gauge_mm);
    let mut b = ModelBuilder::new(verts, idxs, origin, rot_rad, size, nom).with_pitch(pitch_rad);

    let nom_len = nom[0];
    let hl = nom_len * 0.5;
    let beam_x = hl - BEAM_INSET;
    let frame_m = Mat::metal(0x1e293b, 0.58, 0.45);
    let steel_tire = Mat::metal(0xdbe3ec, 0.20, 0.90);
    let spring_m = Mat::metal(0x334155, 0.52, 0.55);
    let shunter_yel = Mat::matte(0xeab308, 0.45);
    let body_m = Mat::matte(livery, 0.66);

    // 1) Untergestell: Langträger, Mittellangträger, Y25-Drehgestelle, Puffer, Rangiertritte
    let deck_y = 12.0_f32;
    b.rbox([0.0, 10.0, 0.0], [nom_len - 9.0, 3.4, 6.0], frame_m);
    for &side in &[-1.0_f32, 1.0] {
        b.rbox([0.0, 10.4, side * 14.6], [nom_len - 9.0, 4.2, 1.6], body_m);
    }
    for &cx in &[-pivot_half, pivot_half] {
        push_detailed_bogie(&mut b, cx, &[-10.3, 10.3], 5.0, hg, frame_m, frame_m, steel_tire, spring_m, false);
    }
    push_buffers_and_coupler(&mut b, beam_x, 10.2, 1.0, frame_m, frame_m, steel_tire);
    push_buffers_and_coupler(&mut b, -beam_x, 10.2, -1.0, frame_m, frame_m, steel_tire);
    for &ex in &[-(beam_x - 6.0), beam_x - 6.0] {
        for &side in &[-1.0_f32, 1.0] {
            b.rbox([ex, 6.8, side * 14.8], [7.5, 1.0, 2.6], frame_m);
            b.cyl_y([ex, 11.8, side * 15.8], 0.34, 0.34, 6.0, 8, shunter_yel);
        }
    }

    match style {
        GroupFreightStyle::SlidingWall => {
            // 2a) Schiebewände: 4 Wandfelder je Seite, Mittelstütze, Dachrinne
            let wall_m = Mat::metal(livery, 0.42, 0.35);
            let rib_m = Mat::metal(0x3f3f46, 0.50, 0.45);
            let roof_m = Mat::metal(0x94a3b8, 0.46, 0.45);
            let body_len = nom_len - 16.0;
            b.rbox([0.0, deck_y + 0.6, 0.0], [body_len, 1.2, 30.4], frame_m);
            b.rbox([0.0, 26.6, 0.0], [body_len, 28.0, 31.0], body_m);
            let panel_len = (body_len - 6.0) * 0.25;
            for &side in &[-1.0_f32, 1.0] {
                let sz = side * 15.7;
                for k in 0..4 {
                    let px = -body_len * 0.5 + 3.0 + panel_len * (k as f32 + 0.5);
                    b.rbox([px, 26.6, sz], [panel_len - 1.2, 26.4, 0.7], wall_m);
                    // Sicken der Schiebewand
                    for j in 0..3 {
                        let rx = px - panel_len * 0.3 + j as f32 * panel_len * 0.3;
                        b.rbox([rx, 26.6, sz + side * 0.45], [0.8, 24.0, 0.35], rib_m);
                    }
                }
                // Lauf- und Führungsschienen
                b.rbox([0.0, 40.2, sz + side * 0.6], [body_len, 1.0, 0.8], rib_m);
                b.rbox([0.0, 13.6, sz + side * 0.6], [body_len, 1.0, 0.8], rib_m);
                b.rbox([0.0, 26.6, sz + side * 0.7], [1.6, 27.0, 0.9], rib_m);
            }
            for &ex in &[-body_len * 0.5, body_len * 0.5] {
                b.rbox([ex, 26.6, 0.0], [1.2, 28.0, 31.2], rib_m);
            }
            push_curved_roof(&mut b, 0.0, 40.6, body_len + 2.0, 16.0, 4.6, 12, roof_m);
        }
        GroupFreightStyle::Stake => {
            // 2b) Holzboden, Stirnwände, Rungen und Schnittholz-Bündel
            let deck_m = Mat::matte(0x8b5e34, 0.85);
            let stake_m = Mat::metal(0x27272a, 0.55, 0.40);
            let wood_m = Mat::matte(0xd6a96b, 0.80);
            let strap_m = Mat::matte(0x1d4ed8, 0.55);
            let deck_len = nom_len - 12.0;
            b.rbox([0.0, deck_y + 1.0, 0.0], [deck_len, 2.0, 30.8], deck_m);
            for &ex in &[-deck_len * 0.5 + 1.0, deck_len * 0.5 - 1.0] {
                b.rbox([ex, 17.5, 0.0], [1.6, 7.0, 30.8], stake_m);
            }
            let stakes = ((deck_len / 24.0).floor() as i32).max(4);
            let spacing = deck_len / stakes as f32;
            for &side in &[-1.0_f32, 1.0] {
                for k in 0..=stakes {
                    let sx = -deck_len * 0.5 + k as f32 * spacing;
                    b.rbox([sx.clamp(-deck_len * 0.5 + 1.0, deck_len * 0.5 - 1.0), 22.5, side * 15.0], [1.5, 19.0, 1.4], stake_m);
                }
            }
            // Drei Schnittholzbündel mit Spanngurten
            let bundle_len = (deck_len - 12.0) / 3.0 - 3.0;
            for k in 0..3 {
                let bx = -(deck_len - 12.0) * 0.5 + (bundle_len + 3.0) * (k as f32 + 0.5);
                b.rbox([bx, 22.0, 0.0], [bundle_len, 16.0, 27.6], wood_m);
                for &f in &[-0.3_f32, 0.3] {
                    b.rbox([bx + f * bundle_len, 22.0, 0.0], [1.2, 16.4, 28.0], strap_m);
                }
            }
        }
        GroupFreightStyle::Container => {
            // 2c) Skelett-Tragrahmen mit Aufsetzzapfen und zwei 40-Fuß-Containern
            let lock_m = Mat::metal(0x52525b, 0.45, 0.6);
            for &x in &[-(nom_len * 0.5 - 10.0), 0.0, nom_len * 0.5 - 10.0] {
                b.rbox([x, deck_y + 0.6, 0.0], [3.0, 2.0, 29.6], body_m);
            }
            let c_len = (12192.0 / 87.0_f32).min((nom_len - 20.0) * 0.5 - 2.0);
            let c_h = 2591.0 / 87.0_f32;
            let c_w = 2438.0 / 87.0_f32;
            let colors = [0x1d4ed8_u32, 0xc2410c_u32];
            for (k, &dir) in [-1.0_f32, 1.0].iter().enumerate() {
                let cx = dir * (c_len * 0.5 + 1.5);
                let c_y0 = deck_y + 2.0;
                let box_m = Mat::metal(colors[k], 0.50, 0.25);
                let rib_m = Mat::metal(colors[k], 0.62, 0.20);
                for &ex in &[cx - c_len * 0.5 + 1.0, cx + c_len * 0.5 - 1.0] {
                    b.rbox([ex, c_y0 - 0.6, 0.0], [2.0, 1.2, c_w], lock_m);
                }
                b.rbox([cx, c_y0 + c_h * 0.5, 0.0], [c_len, c_h, c_w], box_m);
                let ribs = (c_len / 5.0).floor() as i32;
                for &side in &[-1.0_f32, 1.0] {
                    for j in 1..ribs {
                        let rx = cx - c_len * 0.5 + j as f32 * (c_len / ribs as f32);
                        b.rbox([rx, c_y0 + c_h * 0.5, side * (c_w * 0.5 + 0.2)], [0.9, c_h - 1.6, 0.4], rib_m);
                    }
                }
                // Türseite mit Verschlussstangen
                let door_x = cx + dir * (c_len * 0.5 + 0.2);
                for &z in &[-7.0_f32, -3.0, 3.0, 7.0] {
                    b.rbox([door_x, c_y0 + c_h * 0.5, z], [0.5, c_h - 2.0, 0.6], lock_m);
                }
            }
        }
    }
}
