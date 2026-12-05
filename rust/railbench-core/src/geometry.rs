use crate::types::Vec2;

#[inline]
pub fn deg2rad(deg: f64) -> f64 {
    deg * (std::f64::consts::PI / 180.0)
}

#[inline]
pub fn rad2deg(rad: f64) -> f64 {
    rad * (180.0 / std::f64::consts::PI)
}

#[inline]
pub fn norm_angle_deg(a: f64) -> f64 {
    let r = a % 360.0;
    if r < 0.0 { r + 360.0 } else { r }
}

#[inline]
pub fn dist(a: Vec2, b: Vec2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

#[inline]
pub fn rotate(p: Vec2, angle_deg: f64) -> Vec2 {
    let rad = deg2rad(angle_deg);
    let c = rad.cos();
    let s = rad.sin();
    Vec2 {
        x: p.x * c - p.y * s,
        y: p.x * s + p.y * c,
    }
}

#[inline]
pub fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Reconstructs the exact straight line or circular arc connecting `c0` (entry) to `c1` (exit)
/// using only their world positions and outward connector angles.
/// Works for 100% of catalogs (H0, N, TT, Z, G, curved turnouts, custom catalogs) without needing catalog lookup.
pub fn sample_arc_between_connectors(
    x0: f64,
    y0: f64,
    angle0_deg: f64,
    x1: f64,
    y1: f64,
    angle1_deg: f64,
    steps: usize,
) -> Vec<Vec2> {
    let t0 = deg2rad(angle0_deg + 180.0);
    let t1 = deg2rad(angle1_deg);
    let mut delta = (t1 - t0) % (2.0 * std::f64::consts::PI);
    if delta > std::f64::consts::PI {
        delta -= 2.0 * std::f64::consts::PI;
    } else if delta < -std::f64::consts::PI {
        delta += 2.0 * std::f64::consts::PI;
    }

    let chord = (x1 - x0).hypot(y1 - y0);
    if chord < 1e-4 {
        return vec![Vec2 { x: x0, y: y0 }];
    }

    // Straight track (or nearly straight) when both tangents and chord align
    let chord_ang = (y1 - y0).atan2(x1 - x0);
    let wrap_pi = |mut a: f64| {
        a %= 2.0 * std::f64::consts::PI;
        if a > std::f64::consts::PI {
            a -= 2.0 * std::f64::consts::PI;
        } else if a < -std::f64::consts::PI {
            a += 2.0 * std::f64::consts::PI;
        }
        a
    };
    let chord_err_from_arc = wrap_pi(chord_ang - (t0 + delta * 0.5)).abs();

    if delta.abs() < 0.012 && chord_err_from_arc < 0.025 {
        let n = steps.max(1);
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let u = i as f64 / n as f64;
            pts.push(Vec2 {
                x: x0 + (x1 - x0) * u,
                y: y0 + (y1 - y0) * u,
            });
        }
        return pts;
    }

    // Pure circular arc when chord angle matches t0 + delta/2
    if delta.abs() >= 0.012 && chord_err_from_arc < 0.025 {
        let sin_half = (delta.abs() * 0.5).sin();
        let r = chord / (2.0 * sin_half);
        let (nx, ny) = if delta > 0.0 {
            (-t0.sin(), t0.cos())
        } else {
            (t0.sin(), -t0.cos())
        };
        let cx = x0 + nx * r;
        let cy = y0 + ny * r;
        let a0 = (y0 - cy).atan2(x0 - cx);

        let n = steps.max(6);
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let u = i as f64 / n as f64;
            let ang = a0 + delta * u;
            pts.push(Vec2 {
                x: cx + r * ang.cos(),
                y: cy + r * ang.sin(),
            });
        }
        if let Some(last) = pts.last_mut() {
            *last = Vec2 { x: x1, y: y1 };
        }
        return pts;
    }

    // Compound curve / turnout diverging branch with straight lead-in/out / S-curve:
    // Exact C1 cubic Bezier matching both endpoint positions and tangent angles
    let h = chord * 0.36;
    let p1x = x0 + t0.cos() * h;
    let p1y = y0 + t0.sin() * h;
    let p2x = x1 - t1.cos() * h;
    let p2y = y1 - t1.sin() * h;

    let n = steps.max(10);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let u = i as f64 / n as f64;
        let om = 1.0 - u;
        let b0 = om * om * om;
        let b1 = 3.0 * om * om * u;
        let b2 = 3.0 * om * u * u;
        let b3 = u * u * u;
        pts.push(Vec2 {
            x: b0 * x0 + b1 * p1x + b2 * p2x + b3 * x1,
            y: b0 * y0 + b1 * p1y + b2 * p2y + b3 * y1,
        });
    }
    pts
}

#[inline]
pub fn is_point_in_any_polygon(
    x: f64,
    y: f64,
    poly_offsets: &[u32],
    poly_coords: &[f32],
) -> bool {
    if poly_offsets.len() < 2 {
        return true;
    }
    let poly_count = poly_offsets.len() - 1;
    for p in 0..poly_count {
        let start = poly_offsets[p] as usize;
        let end = poly_offsets[p + 1] as usize;
        let n = end.saturating_sub(start);
        if n < 3 {
            continue;
        }
        let mut inside = false;
        let mut j = n - 1;
        for i in 0..n {
            let xi = poly_coords[(start + i) * 2] as f64;
            let yi = poly_coords[(start + i) * 2 + 1] as f64;
            let xj = poly_coords[(start + j) * 2] as f64;
            let yj = poly_coords[(start + j) * 2 + 1] as f64;
            let intersect = ((yi > y) != (yj > y)) && (x < ((xj - xi) * (y - yi)) / (yj - yi) + xi);
            if intersect {
                inside = !inside;
            }
            j = i;
        }
        if inside {
            return true;
        }
    }
    false
}

/// Evaluates the cubic Hermite flextrack spline and returns flat `Vec<f64>` of stride 5 per sample:
/// `[x, y, nx, ny, tangent_angle_rad]`.
pub fn sample_flex_spline_points(
    chord_dist: f64,
    h1: f64,
    h2: f64,
    h3: f64,
    num_samples: usize,
) -> Vec<f64> {
    let count = num_samples + 1;
    let mut out = Vec::with_capacity(count * 5);
    let w = 0.25_f64;
    let m1 = 2.0 * h2;
    let m2 = 2.0 * (h3 - h1);
    let m3 = -2.0 * h2;
    let m0 = 2.0 * (4.0 * h1 - h2);
    let m4 = -2.0 * (4.0 * h3 - h2);
    let inv_n = if num_samples > 0 {
        1.0 / num_samples as f64
    } else {
        0.0
    };

    for step in 0..count {
        let t = (step as f64 * inv_n).clamp(0.0, 1.0);
        let seg = if t <= 0.25 {
            0
        } else if t <= 0.5 {
            1
        } else if t <= 0.75 {
            2
        } else {
            3
        };
        let u = ((t - seg as f64 * w) / w).clamp(0.0, 1.0);
        let (y_a, y_b, m_a, m_b) = match seg {
            0 => (0.0, h1, m0, m1),
            1 => (h1, h2, m1, m2),
            2 => (h2, h3, m2, m3),
            _ => (h3, 0.0, m3, m4),
        };
        let s_a = m_a * w;
        let s_b = m_b * w;
        let u2 = u * u;
        let u3 = u2 * u;

        let h0_b = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h1_b = u3 - 2.0 * u2 + u;
        let h2_b = -2.0 * u3 + 3.0 * u2;
        let h3_b = u3 - u2;
        let h = h0_b * y_a + h1_b * s_a + h2_b * y_b + h3_b * s_b;

        let dh0 = 6.0 * u2 - 6.0 * u;
        let dh1 = 3.0 * u2 - 4.0 * u + 1.0;
        let dh2 = -6.0 * u2 + 6.0 * u;
        let dh3 = 3.0 * u2 - 2.0 * u;
        let dh = (dh0 * y_a + dh1 * s_a + dh2 * y_b + dh3 * s_b) / w;

        let x = t * chord_dist;
        let tangent = dh.atan2(chord_dist);
        let nx = -tangent.sin();
        let ny = tangent.cos();

        out.push(x);
        out.push(h);
        out.push(nx);
        out.push(ny);
        out.push(tangent);
    }

    out
}

/// Sweeps a 2D tunnel cross-section along a 3D centerline path into flat `Vec<f32>` vertex positions.
pub fn build_tunnel_sweep_positions(path_xyz: &[f32], section_xy: &[f32]) -> Vec<f32> {
    let n_path = path_xyz.len() / 3;
    let n_sec = section_xy.len() / 2;
    if n_path < 2 || n_sec == 0 {
        return Vec::new();
    }

    let mut positions = Vec::with_capacity(n_path * n_sec * 3);
    let mut prev_sx = 1.0_f64;
    let mut prev_sz = 0.0_f64;

    for i in 0..n_path {
        let ia = i.saturating_sub(1);
        let ib = (i + 1).min(n_path - 1);
        let tx = (path_xyz[ib * 3] - path_xyz[ia * 3]) as f64;
        let tz = (path_xyz[ib * 3 + 2] - path_xyz[ia * 3 + 2]) as f64;
        let len = tx.hypot(tz);
        let (sx, sz) = if len > 1e-6 {
            (tz / len, -tx / len)
        } else {
            (prev_sx, prev_sz)
        };
        prev_sx = sx;
        prev_sz = sz;

        let cx = path_xyz[i * 3] as f64;
        let cy = path_xyz[i * 3 + 1] as f64;
        let cz = path_xyz[i * 3 + 2] as f64;

        for j in 0..n_sec {
            let x = section_xy[j * 2] as f64;
            let y = section_xy[j * 2 + 1] as f64;
            positions.push((cx + sx * x) as f32);
            positions.push((cy + y) as f32);
            positions.push((cz + sz * x) as f32);
        }
    }

    positions
}

/// Clamps, rounds (0.1 mm), deduplicates micro-segments, and removes collinear points
/// from a 2D table-cutout polygon (`raw_xy` stride 2).
pub fn simplify_cutout_polygon(
    raw_xy: &[f64],
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    dedup_dist: f64,
    collinear_tol: f64,
) -> Vec<f64> {
    let n_raw = raw_xy.len() / 2;
    if n_raw < 3 {
        return Vec::new();
    }

    let mut dedup: Vec<(f64, f64)> = Vec::with_capacity(n_raw);
    for i in 0..n_raw {
        let rx = (raw_xy[i * 2] * 10.0).round() * 0.1;
        let ry = (raw_xy[i * 2 + 1] * 10.0).round() * 0.1;
        let cx = rx.clamp(min_x, max_x);
        let cy = ry.clamp(min_y, max_y);
        if let Some(&(lx, ly)) = dedup.last() {
            if (cx - lx).hypot(cy - ly) < dedup_dist {
                continue;
            }
        }
        dedup.push((cx, cy));
    }

    let n = dedup.len();
    let mut simplified: Vec<(f64, f64)> = if n <= 3 {
        dedup
    } else {
        let mut res = Vec::with_capacity(n);
        for i in 0..n {
            let prev = res.last().copied().unwrap_or(dedup[(i + n - 1) % n]);
            let cur = dedup[i];
            let next = dedup[(i + 1) % n];
            let dx1 = cur.0 - prev.0;
            let dy1 = cur.1 - prev.1;
            let dx2 = next.0 - cur.0;
            let dy2 = next.1 - cur.1;
            let cross = (dx1 * dy2 - dy1 * dx2).abs();
            let len1 = dx1.hypot(dy1);
            let len2 = dx2.hypot(dy2);
            let denom =
                (if len1 == 0.0 { 1.0 } else { len1 }) * (if len2 == 0.0 { 1.0 } else { len2 });
            if cross / denom > collinear_tol || res.len() < 2 {
                res.push(cur);
            }
        }
        res
    };

    if simplified.len() > 2 {
        let first = simplified[0];
        let last = *simplified.last().unwrap();
        if (first.0 - last.0).hypot(first.1 - last.1) <= 2.0 {
            simplified.pop();
        }
    }

    let mut out = Vec::with_capacity(simplified.len() * 2);
    for (x, y) in simplified {
        out.push(x);
        out.push(y);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angle_distance_rotate_and_smoothstep_helpers() {
        assert!((deg2rad(180.0) - std::f64::consts::PI).abs() < 1e-12);
        assert!((rad2deg(std::f64::consts::FRAC_PI_2) - 90.0).abs() < 1e-12);
        assert!((norm_angle_deg(-30.0) - 330.0).abs() < 1e-12);
        assert!((norm_angle_deg(390.0) - 30.0).abs() < 1e-12);
        assert!((dist(Vec2 { x: 1.0, y: 2.0 }, Vec2 { x: 4.0, y: 6.0 }) - 5.0).abs() < 1e-12);

        let rot90 = rotate(Vec2 { x: 10.0, y: 0.0 }, 90.0);
        assert!(rot90.x.abs() < 1e-9 && (rot90.y - 10.0).abs() < 1e-9);

        assert_eq!(smoothstep(0.0, 10.0, -5.0), 0.0);
        assert_eq!(smoothstep(0.0, 10.0, 15.0), 1.0);
        assert!((smoothstep(0.0, 10.0, 5.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn sample_arc_between_connectors_handles_straight_arc_and_s_curve() {
        // Straight 188.3 mm track
        let straight = sample_arc_between_connectors(0.0, 0.0, 180.0, 188.3, 0.0, 0.0, 8);
        assert_eq!(straight.len(), 9);
        assert!((straight[4].x - 94.15).abs() < 1e-6 && straight[4].y.abs() < 1e-6);

        // 30 deg circular curve R = 360
        let a = deg2rad(30.0);
        let x1 = 360.0 * a.sin();
        let y1 = 360.0 * (1.0 - a.cos());
        let arc = sample_arc_between_connectors(0.0, 0.0, 180.0, x1, y1, 30.0, 12);
        assert_eq!(arc.len(), 13);
        let mid = arc[6];
        let cy = 360.0;
        let r_mid = (mid.x - 0.0).hypot(mid.y - cy);
        assert!((r_mid - 360.0).abs() < 0.05, "arc radius drifted: {r_mid}");

        // S-curve / non-circular offset falls back to smooth cubic Bezier preserving endpoints
        let bezier = sample_arc_between_connectors(0.0, 0.0, 180.0, 200.0, 40.0, 0.0, 10);
        assert_eq!(bezier.len(), 11);
        assert!((bezier[0].x - 0.0).abs() < 1e-9 && (bezier[0].y - 0.0).abs() < 1e-9);
        assert!((bezier[10].x - 200.0).abs() < 1e-9 && (bezier[10].y - 40.0).abs() < 1e-9);
    }

    #[test]
    fn is_point_in_any_polygon_classifies_inside_outside_and_empty() {
        // Empty offsets -> permissive true
        assert!(is_point_in_any_polygon(123.0, 456.0, &[], &[]));

        let offsets = [0_u32, 4, 8];
        let coords = [
            0.0_f32, 0.0, 100.0, 0.0, 100.0, 100.0, 0.0, 100.0,
            200.0, 0.0, 250.0, 0.0, 250.0, 50.0, 200.0, 50.0,
        ];
        assert!(is_point_in_any_polygon(50.0, 50.0, &offsets, &coords));
        assert!(is_point_in_any_polygon(225.0, 25.0, &offsets, &coords));
        assert!(!is_point_in_any_polygon(150.0, 50.0, &offsets, &coords));
    }

    #[test]
    fn sample_flex_spline_points_preserves_endpoints_and_unit_normals() {
        let straight = sample_flex_spline_points(200.0, 0.0, 0.0, 0.0, 10);
        assert_eq!(straight.len(), 11 * 5);
        assert!((straight[0] - 0.0).abs() < 1e-9 && straight[1].abs() < 1e-9);
        assert!((straight[50] - 200.0).abs() < 1e-9 && straight[51].abs() < 1e-9);

        let curved = sample_flex_spline_points(200.0, 15.0, 25.0, 15.0, 12);
        for chunk in curved.chunks_exact(5) {
            let nlen = chunk[2].hypot(chunk[3]);
            assert!((nlen - 1.0).abs() < 1e-9, "non-unit normal: {nlen}");
        }
        assert!(curved[6 * 5 + 1] > 20.0);
    }

    #[test]
    fn build_tunnel_sweep_positions_sweeps_section_along_path() {
        assert!(build_tunnel_sweep_positions(&[0.0, 0.0, 0.0], &[1.0, 2.0]).is_empty());
        let path = [0.0_f32, 0.0, 0.0, 100.0, 0.0, 0.0];
        let section = [-20.0_f32, 0.0, 20.0, 30.0];
        let pos = build_tunnel_sweep_positions(&path, &section);
        assert_eq!(pos.len(), 2 * 2 * 3);
        // Tangent along +X -> lateral vector is (0, 0, -1), so section x maps to -z.
        assert!((pos[0] - 0.0).abs() < 1e-5 && (pos[2] - 20.0).abs() < 1e-5);
        assert!((pos[9] - 100.0).abs() < 1e-5 && (pos[10] - 30.0).abs() < 1e-5 && (pos[11] - (-20.0)).abs() < 1e-5);
    }

    #[test]
    fn simplify_cutout_polygon_clamps_dedups_and_removes_collinear_points() {
        // Rectangle with a tiny duplicate start point and an interior collinear point on the right edge
        let raw = [
            -20.0, 0.0, // clamped to x = 0.0
            0.2, 0.1,   // deduped against (0, 0) since dist < 2.0
            100.0, 0.0,
            100.0, 40.0, // collinear midpoint along x = 100.0
            100.0, 80.0,
            0.0, 80.0,
        ];
        let simp = simplify_cutout_polygon(&raw, 0.0, 100.0, 0.0, 100.0, 2.0, 0.02);
        assert_eq!(simp, vec![0.0, 0.0, 100.0, 0.0, 100.0, 80.0, 0.0, 80.0]);
    }
}
