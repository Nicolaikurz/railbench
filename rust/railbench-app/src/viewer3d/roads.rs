use super::*;

fn push_beveled_disc_3d(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    cx: f32,
    y0: f32,
    cz: f32,
    r_top: f32,
    r_bot: f32,
    h: f32,
    top_col: [f32; 3],
    segs: usize,
) {
    let base_v = verts.len() as u32;
    verts.push(Vertex3D::new([cx, y0 + h, cz], [0.0, 1.0, 0.0], top_col, MAT_DEFAULT));
    let side_col = [top_col[0] * 0.84, top_col[1] * 0.84, top_col[2] * 0.84];
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let (ca, sa) = (a.cos(), a.sin());
        verts.push(Vertex3D::new(
            [cx + ca * r_top, y0 + h, cz + sa * r_top],
            [0.0, 1.0, 0.0],
            top_col,
            MAT_DEFAULT,
        ));
        verts.push(Vertex3D::new(
            [cx + ca * r_bot, y0, cz + sa * r_bot],
            [ca, 0.35, sa],
            side_col,
            MAT_DEFAULT,
        ));
    }
    for i in 0..segs {
        let next = (i + 1) % segs;
        let t0 = base_v + 1 + (i as u32) * 2;
        let b0 = t0 + 1;
        let t1 = base_v + 1 + (next as u32) * 2;
        let b1 = t1 + 1;
        idxs.extend_from_slice(&[base_v, t1, t0]);
        idxs.extend_from_slice(&[t0, t1, b1, t0, b1, b0]);
    }
}

pub(super) fn push_road_roundabout_3d(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    piece: &TrackPiece,
    rw: f32,
    e0: f64,
    e1: f64,
) {
    let c = &piece.connectors;
    if c.len() < 4 {
        return;
    }
    let asphalt = [0.22, 0.25, 0.29];
    let stripe = [0.92, 0.94, 0.96];
    let curb = [0.76, 0.78, 0.80];
    let grass = [0.24, 0.56, 0.22];
    let cx = ((c[0].x + c[1].x) * 0.5) as f32;
    let cz = ((c[0].y + c[1].y) * 0.5) as f32;
    let y0 = ((e0 + e1) * 0.5) as f32;
    let span = ((c[1].x - c[0].x).hypot(c[1].y - c[0].y) as f32).max(rw * 2.5);
    let r_out = span * 0.365;
    let r_in = (r_out - rw * 0.85).max(rw * 0.42);
    let r_mid = (r_out + r_in) * 0.5;
    let segs = 32usize;

    let has_sidewalk = piece.has_sidewalk == Some(true);
    let sw_w = if has_sidewalk {
        (rw * 0.24).clamp(6.0, 48.0)
    } else {
        0.0
    };

    if has_sidewalk {
        for conn in c.iter().take(4) {
            let px = conn.x as f32;
            let pz = conn.y as f32;
            let arm = vec![[px, y0, pz], [cx, y0, cz]];
            push_trapezoid_polyline_3d(verts, idxs, &arm, rw + sw_w * 2.0, rw + sw_w * 2.0 + 3.0, 2.1, curb);
        }
        push_beveled_disc_3d(verts, idxs, cx, y0, cz, r_out + sw_w, r_out + sw_w + 1.8, 2.1, curb, segs);
    }

    // 4 approach roads + short approach centerlines
    for conn in c.iter().take(4) {
        let px = conn.x as f32;
        let pz = conn.y as f32;
        let arm = vec![[px, y0, pz], [cx, y0, cz]];
        push_trapezoid_polyline_3d(verts, idxs, &arm, rw, rw + 4.0, 2.2, asphalt);
        let dx = cx - px;
        let dz = cz - pz;
        let d = dx.hypot(dz).max(1.0);
        let stop_d = (d - r_out * 0.96).max(2.0);
        let s_pts = vec![
            [px, y0 + 2.2, pz],
            [px + (dx / d) * stop_d, y0 + 2.2, pz + (dz / d) * stop_d],
        ];
        push_box_polyline_mat_3d(verts, idxs, &s_pts, 2.2, 0.4, stripe, MAT_DEFAULT);
    }

    // Outer circular asphalt ring
    push_beveled_disc_3d(verts, idxs, cx, y0, cz, r_out, r_out + 2.0, 2.2, asphalt, segs);

    // Circular white lane marking ring
    let mut ring_pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        ring_pts.push([cx + a.cos() * r_mid, y0 + 2.2, cz + a.sin() * r_mid]);
    }
    push_box_polyline_mat_3d(verts, idxs, &ring_pts, 2.2, 0.4, stripe, MAT_DEFAULT);

    // Raised concrete curb + green grassy central island
    push_beveled_disc_3d(verts, idxs, cx, y0 + 2.0, cz, r_in + 2.2, r_in + 3.0, 2.2, curb, segs);
    push_beveled_disc_3d(verts, idxs, cx, y0 + 2.0, cz, r_in, r_in + 0.8, 2.6, grass, segs);

    // Miniature central tree / shrub ornament on the island
    let trunk_h = (rw * 0.28).max(6.0);
    let trunk_r = (rw * 0.045).max(1.4);
    push_beveled_disc_3d(
        verts,
        idxs,
        cx,
        y0 + 4.5,
        cz,
        trunk_r * 0.85,
        trunk_r,
        trunk_h,
        [0.42, 0.28, 0.16],
        10,
    );
    let crown_r = (r_in * 0.42).max(rw * 0.18);
    let crown_h = (rw * 0.36).max(8.0);
    push_beveled_disc_3d(
        verts,
        idxs,
        cx,
        y0 + 4.5 + trunk_h * 0.75,
        cz,
        crown_r * 0.35,
        crown_r,
        crown_h,
        [0.16, 0.46, 0.18],
        14,
    );
}

/// Generates 3D sidewalks along any road piece (`has_sidewalk == Some(true)`):
/// - 2-connector roads (straights, curves, flex, bus stops, crossings) get true raised left & right
///   concrete curbs (`3.8 mm` vs `2.2 mm` asphalt).
/// - Multi-way intersections (3+ connectors) get a clean outer sidewalk apron (`2.1 mm`) so sidewalks
///   frame all exterior edges without blocking the crossing lanes.
pub(super) fn push_road_sidewalks_3d(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    piece: &TrackPiece,
    branches: &[Vec<[f32; 3]>],
    rw: f32,
) {
    let sw_w = (rw * 0.24).clamp(6.0, 48.0);
    let concrete = [0.76, 0.78, 0.80];

    if piece.connectors.len() == 1 {
        let c0 = &piece.connectors[0];
        let y0 = branches.first().and_then(|b| b.first()).map(|p| p[1]).unwrap_or(0.0);
        let stub_len = piece.custom_length.unwrap_or(90.0).max(rw as f64) as f32;
        let r_top = (stub_len * 0.5).max(rw * 0.65);
        let rad = (c0.angle + 180.0).to_radians() as f32;
        let cx = c0.x as f32 + rad.cos() * r_top;
        let cz = c0.y as f32 + rad.sin() * r_top;
        let neck = vec![[c0.x as f32, y0, c0.y as f32], [cx, y0, cz]];
        push_trapezoid_polyline_3d(verts, idxs, &neck, rw + sw_w * 2.0, rw + sw_w * 2.0 + 3.0, 2.1, concrete);
        push_beveled_disc_3d(verts, idxs, cx, y0, cz, r_top + sw_w, r_top + sw_w + 1.8, 2.1, concrete, 32);
        return;
    }

    if piece.connectors.len() >= 3 {
        for pts in branches {
            if pts.len() >= 2 {
                push_trapezoid_polyline_3d(
                    verts,
                    idxs,
                    pts,
                    rw + sw_w * 2.0,
                    rw + sw_w * 2.0 + 3.0,
                    2.1,
                    concrete,
                );
            }
        }
        return;
    }

    // 2-connector road: offset raised concrete curbs along both left and right edges
    let off = rw * 0.5 + sw_w * 0.5;
    for pts in branches {
        if pts.len() < 2 {
            continue;
        }
        for side in [-1.0_f32, 1.0_f32] {
            let mut offset_pts = Vec::with_capacity(pts.len());
            for i in 0..pts.len() {
                let a = pts[i.saturating_sub(1)];
                let b = pts[(i + 1).min(pts.len() - 1)];
                let dx = b[0] - a[0];
                let dz = b[2] - a[2];
                let len = dx.hypot(dz).max(1e-5);
                let nx = -dz / len;
                let nz = dx / len;
                offset_pts.push([
                    pts[i][0] + nx * (off * side),
                    pts[i][1],
                    pts[i][2] + nz * (off * side),
                ]);
            }
            push_trapezoid_polyline_3d(verts, idxs, &offset_pts, sw_w, sw_w + 1.6, 3.8, concrete);
        }
    }
}
