use super::*;

impl<'a> ModelBuilder<'a> {
    /// Closed annular ring centered at `[center[0], center[1], center[2]]` around the Y axis,
    /// with vertical inner wall at `r_in` and outer wall tapering from `r_out_bot` to `r_out_top`.
    pub(crate) fn annular_ring_y(
        &mut self,
        center: [f32; 3],
        r_in: f32,
        r_out_bot: f32,
        r_out_top: f32,
        y_bot: f32,
        y_top: f32,
        segs: usize,
        m: Mat,
    ) {
        let segs = segs.max(12);
        let [cx, cy, cz] = center;
        let yb = cy + y_bot;
        let yt = cy + y_top;
        let h = (y_top - y_bot).max(1e-4);
        let slope_dr = r_out_bot - r_out_top;
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();

            let ib0 = [cx + r_in * c0, yb, cz + r_in * s0];
            let ib1 = [cx + r_in * c1, yb, cz + r_in * s1];
            let it0 = [cx + r_in * c0, yt, cz + r_in * s0];
            let it1 = [cx + r_in * c1, yt, cz + r_in * s1];

            let ob0 = [cx + r_out_bot * c0, yb, cz + r_out_bot * s0];
            let ob1 = [cx + r_out_bot * c1, yb, cz + r_out_bot * s1];
            let ot0 = [cx + r_out_top * c0, yt, cz + r_out_top * s0];
            let ot1 = [cx + r_out_top * c1, yt, cz + r_out_top * s1];

            let ni0 = [-c0, 0.0, -s0];
            let ni1 = [-c1, 0.0, -s1];
            self.push_smooth_quad(ib0, it0, it1, ib1, ni0, ni0, ni1, ni1, m);
            let no0 = normalize3([c0 * h, slope_dr, s0 * h]);
            let no1 = normalize3([c1 * h, slope_dr, s1 * h]);
            self.push_smooth_quad(ob0, ob1, ot1, ot0, no0, no1, no1, no0, m);
            self.quad_oriented(it0, ot0, ot1, it1, [0.0, 1.0, 0.0], m);
            self.quad_oriented(ib0, ib1, ob1, ob0, [0.0, -1.0, 0.0], m);
        }
    }

    /// Horizontal torus lying in the XZ plane around `center`.
    pub(crate) fn torus_y(
        &mut self,
        center: [f32; 3],
        major_r: f32,
        minor_r: f32,
        major_segs: usize,
        minor_segs: usize,
        m: Mat,
    ) {
        let major_segs = major_segs.max(16);
        let minor_segs = minor_segs.max(8);
        let [cx, cy, cz] = center;
        let pt = |u: f32, v: f32| -> ([f32; 3], [f32; 3]) {
            let (su, cu) = u.sin_cos();
            let (sv, cv) = v.sin_cos();
            let rr = major_r + minor_r * cv;
            (
                [cx + rr * cu, cy + minor_r * sv, cz + rr * su],
                normalize3([cv * cu, sv, cv * su]),
            )
        };
        for i in 0..major_segs {
            let u0 = (i as f32 / major_segs as f32) * std::f32::consts::TAU;
            let u1 = ((i + 1) as f32 / major_segs as f32) * std::f32::consts::TAU;
            for j in 0..minor_segs {
                let v0 = (j as f32 / minor_segs as f32) * std::f32::consts::TAU;
                let v1 = ((j + 1) as f32 / minor_segs as f32) * std::f32::consts::TAU;
                let (p00, n00) = pt(u0, v0);
                let (p10, n10) = pt(u1, v0);
                let (p11, n11) = pt(u1, v1);
                let (p01, n01) = pt(u0, v1);
                self.push_smooth_quad(p00, p01, p11, p10, n00, n01, n11, n10, m);
            }
        }
    }

    pub(super) fn cone_y(&mut self, base_center: [f32; 3], radius: f32, height: f32, segs: usize, yaw_offset: f32, m: Mat) {
        let segs = segs.max(8);
        let apex = [base_center[0], base_center[1] + height, base_center[2]];
        for i in 0..segs {
            let a0 = yaw_offset + (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = yaw_offset + ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let p0 = [base_center[0] + a0.cos() * radius, base_center[1], base_center[2] + a0.sin() * radius];
            let p1 = [base_center[0] + a1.cos() * radius, base_center[1], base_center[2] + a1.sin() * radius];
            let am = 0.5 * (a0 + a1);
            let n0 = normalize3([a0.cos() * height, radius, a0.sin() * height]);
            let n1 = normalize3([a1.cos() * height, radius, a1.sin() * height]);
            let nm = normalize3([am.cos() * height, radius, am.sin() * height]);
            self.push_smooth_tri(p0, p1, apex, n0, n1, nm, m);
            self.push_raw_tri(base_center, p1, p0, [0.0, -1.0, 0.0], m);
        }
    }

    pub(super) fn pyramid_y(&mut self, base_center: [f32; 3], half_w: f32, half_d: f32, height: f32, m: Mat) {
        let [cx, by, cz] = base_center;
        let apex = [cx, by + height, cz];
        let c0 = [cx - half_w, by, cz + half_d];
        let c1 = [cx + half_w, by, cz + half_d];
        let c2 = [cx + half_w, by, cz - half_d];
        let c3 = [cx - half_w, by, cz - half_d];
        self.tri_oriented(c0, c1, apex, [0.0, 0.5, 1.0], m);
        self.tri_oriented(c1, c2, apex, [1.0, 0.5, 0.0], m);
        self.tri_oriented(c2, c3, apex, [0.0, 0.5, -1.0], m);
        self.tri_oriented(c3, c0, apex, [-1.0, 0.5, 0.0], m);
        self.push_raw_quad(c3, c2, c1, c0, [0.0, -1.0, 0.0], m);
    }

    pub(crate) fn frustum_rect_y(
        &mut self,
        center: [f32; 3],
        top_w: f32,
        top_d: f32,
        bot_w: f32,
        bot_d: f32,
        height: f32,
        m: Mat,
    ) {
        let [cx, cy, cz] = center;
        let hy = height * 0.5;
        let (htw, htd) = (top_w * 0.5, top_d * 0.5);
        let (hbw, hbd) = (bot_w * 0.5, bot_d * 0.5);
        let y_top = cy + hy;
        let y_bot = cy - hy;
        let t0 = [cx - htw, y_top, cz + htd];
        let t1 = [cx + htw, y_top, cz + htd];
        let t2 = [cx + htw, y_top, cz - htd];
        let t3 = [cx - htw, y_top, cz - htd];
        let b0 = [cx - hbw, y_bot, cz + hbd];
        let b1 = [cx + hbw, y_bot, cz + hbd];
        let b2 = [cx + hbw, y_bot, cz - hbd];
        let b3 = [cx - hbw, y_bot, cz - hbd];
        self.quad_oriented(t0, t1, t2, t3, [0.0, 1.0, 0.0], m);
        self.quad_oriented(b3, b2, b1, b0, [0.0, -1.0, 0.0], m);
        self.quad_oriented(b0, b1, t1, t0, [0.0, -0.3, 1.0], m);
        self.quad_oriented(b1, b2, t2, t1, [1.0, -0.3, 0.0], m);
        self.quad_oriented(b2, b3, t3, t2, [0.0, -0.3, -1.0], m);
        self.quad_oriented(b3, b0, t0, t3, [-1.0, -0.3, 0.0], m);
    }

    pub(super) fn sphere(&mut self, center: [f32; 3], radius: f32, stacks: usize, slices: usize, m: Mat) {
        self.ellipsoid_perturbed(center, [radius, radius, radius], stacks.max(8), slices.max(12), 0.0, 0, m);
    }

    pub(super) fn hemi_cap_x(&mut self, center: [f32; 3], radius: f32, depth_x: f32, dir_x: f32, stacks: usize, slices: usize, m: Mat) {
        let stacks = stacks.max(6);
        let slices = slices.max(18);
        let nx_scale = radius / depth_x.max(1.0);
        for st in 0..stacks {
            let t0 = (st as f32 / stacks as f32) * std::f32::consts::FRAC_PI_2;
            let t1 = ((st + 1) as f32 / stacks as f32) * std::f32::consts::FRAC_PI_2;
            let (st0, ct0) = t0.sin_cos();
            let (st1, ct1) = t1.sin_cos();
            let (r0, x0) = (ct0 * radius, st0 * depth_x * dir_x);
            let (r1, x1) = (ct1 * radius, st1 * depth_x * dir_x);
            let nx0 = dir_x * st0 * nx_scale;
            let nx1 = dir_x * st1 * nx_scale;
            for sl in 0..slices {
                let a0 = (sl as f32 / slices as f32) * std::f32::consts::TAU;
                let a1 = ((sl + 1) as f32 / slices as f32) * std::f32::consts::TAU;
                let (sa0, ca0) = a0.sin_cos();
                let (sa1, ca1) = a1.sin_cos();
                let p0 = [center[0] + x0, center[1] + ca0 * r0, center[2] + sa0 * r0];
                let p1 = [center[0] + x0, center[1] + ca1 * r0, center[2] + sa1 * r0];
                let p2 = [center[0] + x1, center[1] + ca1 * r1, center[2] + sa1 * r1];
                let p3 = [center[0] + x1, center[1] + ca0 * r1, center[2] + sa0 * r1];
                let n00 = normalize3([nx0, ct0 * ca0, ct0 * sa0]);
                let n10 = normalize3([nx0, ct0 * ca1, ct0 * sa1]);
                let n11 = normalize3([nx1, ct1 * ca1, ct1 * sa1]);
                let n01 = normalize3([nx1, ct1 * ca0, ct1 * sa0]);
                if st + 1 < stacks {
                    if dir_x > 0.0 {
                        self.push_smooth_quad(p0, p3, p2, p1, n00, n01, n11, n10, m);
                    } else {
                        self.push_smooth_quad(p0, p1, p2, p3, n00, n10, n11, n01, m);
                    }
                } else if dir_x > 0.0 {
                    self.push_smooth_tri(p0, p2, p1, n00, n11, n10, m);
                } else {
                    self.push_smooth_tri(p0, p1, p2, n00, n10, n11, m);
                }
            }
        }
    }

    pub(super) fn ellipsoid_perturbed(
        &mut self,
        center: [f32; 3],
        radii: [f32; 3],
        stacks: usize,
        slices: usize,
        jitter: f32,
        seed: u32,
        m: Mat,
    ) {
        let stacks = stacks.max(6);
        let slices = slices.max(10);
        let pt_at = |st: usize, sl: usize| -> ([f32; 3], [f32; 3]) {
            let phi = (st as f32 / stacks as f32) * std::f32::consts::PI;
            let theta = ((sl % slices) as f32 / slices as f32) * std::f32::consts::TAU;
            let h = if st == 0 || st == stacks || jitter <= 0.0 {
                1.0
            } else {
                let n = hash_u32(seed.wrapping_add((st as u32) * 31 + (sl % slices) as u32 * 97));
                1.0 + (n - 0.5) * 2.0 * jitter
            };
            let sp = phi.sin();
            let dir = [sp * theta.cos(), phi.cos(), sp * theta.sin()];
            (
                [
                    center[0] + dir[0] * radii[0] * h,
                    center[1] + dir[1] * radii[1] * h,
                    center[2] + dir[2] * radii[2] * h,
                ],
                normalize3([
                    dir[0] / radii[0].max(0.1),
                    dir[1] / radii[1].max(0.1),
                    dir[2] / radii[2].max(0.1),
                ]),
            )
        };
        for st in 0..stacks {
            for sl in 0..slices {
                let (p0, n0) = pt_at(st, sl);
                let (p1, n1) = pt_at(st, sl + 1);
                let (p2, n2) = pt_at(st + 1, sl + 1);
                let (p3, n3) = pt_at(st + 1, sl);
                let shade = (0.86 + 0.16 * (0.5 * (n0[1] + n2[1]) * 0.5 + 0.5)).clamp(0.74, 1.06);
                let cm = m.with_col([
                    (m.col[0] * shade).min(1.0),
                    (m.col[1] * shade).min(1.0),
                    (m.col[2] * shade).min(1.0),
                ]);
                if st == 0 {
                    self.push_smooth_tri(p0, p3, p2, n0, n3, n2, cm);
                } else if st + 1 == stacks {
                    self.push_smooth_tri(p0, p3, p1, n0, n3, n1, cm);
                } else {
                    self.push_smooth_quad(p0, p3, p2, p1, n0, n3, n2, n1, cm);
                }
            }
        }
    }

    pub(super) fn organic_foliage_cluster(&mut self, center: [f32; 3], rx: f32, ry: f32, rz: f32, seed: u32, m: Mat) {
        self.ellipsoid_perturbed(center, [rx, ry, rz], 6, 9, 0.16, seed, m);
    }

    /// Tip `i` (of `segs`) on the lower rim of a `pine_whorl` with the same parameters.
    pub(super) fn pine_whorl_tip(
        base_center: [f32; 3],
        radius: f32,
        height: f32,
        segs: usize,
        yaw_offset: f32,
        seed: u32,
        i: usize,
    ) -> [f32; 3] {
        let a = yaw_offset + (i as f32 / segs as f32) * std::f32::consts::TAU;
        let k = (i % segs) as u32;
        let r = radius * (0.86 + 0.24 * hash_u32(seed.wrapping_add(k * 17)));
        let droop = -height * 0.08 * hash_u32(seed.wrapping_add(k * 43 + 9));
        [base_center[0] + a.cos() * r, base_center[1] + droop, base_center[2] + a.sin() * r]
    }

    pub(super) fn pine_whorl(
        &mut self,
        base_center: [f32; 3],
        radius: f32,
        height: f32,
        segs: usize,
        yaw_offset: f32,
        seed: u32,
        m: Mat,
    ) {
        let segs = segs.max(7);
        let apex = [base_center[0], base_center[1] + height, base_center[2]];
        let dark = m.with_col([m.col[0] * 0.72, m.col[1] * 0.72, m.col[2] * 0.72]);
        for i in 0..segs {
            let a0 = yaw_offset + (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = yaw_offset + ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let p0 = Self::pine_whorl_tip(base_center, radius, height, segs, yaw_offset, seed, i);
            let p1 = Self::pine_whorl_tip(base_center, radius, height, segs, yaw_offset, seed, i + 1);
            self.tri_oriented(p0, p1, apex, [0.5 * (a0.cos() + a1.cos()), radius / height.max(1.0), 0.5 * (a0.sin() + a1.sin())], m);
            self.tri_oriented(base_center, p1, p0, [0.0, -1.0, 0.0], dark);
        }
    }

    pub(crate) fn gable_roof_x(
        &mut self,
        base_center: [f32; 3],
        len_x: f32,
        span_z: f32,
        ridge_h: f32,
        overhang: f32,
        thick: f32,
        roof_m: Mat,
        gable_m: Mat,
        ridge_m: Mat,
    ) {
        let [cx, by, cz] = base_center;
        let hx = len_x * 0.5 + overhang;
        let hz = span_z * 0.5 + overhang;
        let wx = len_x * 0.5;
        let wz = span_z * 0.5;

        // Solid overhanging roof slabs (+Z and -Z slopes)
        self.quad_oriented([cx - hx, by, cz + hz], [cx + hx, by, cz + hz], [cx + hx, by + ridge_h, cz], [cx - hx, by + ridge_h, cz], [0.0, 1.0, 0.6], roof_m);
        self.quad_oriented([cx - hx, by - thick, cz + hz], [cx + hx, by - thick, cz + hz], [cx + hx, by + ridge_h - thick, cz], [cx - hx, by + ridge_h - thick, cz], [0.0, -1.0, -0.4], roof_m);
        self.quad_oriented([cx - hx, by - thick, cz + hz], [cx + hx, by - thick, cz + hz], [cx + hx, by, cz + hz], [cx - hx, by, cz + hz], [0.0, 0.0, 1.0], ridge_m);

        self.quad_oriented([cx + hx, by, cz - hz], [cx - hx, by, cz - hz], [cx - hx, by + ridge_h, cz], [cx + hx, by + ridge_h, cz], [0.0, 1.0, -0.6], roof_m);
        self.quad_oriented([cx + hx, by - thick, cz - hz], [cx - hx, by - thick, cz - hz], [cx - hx, by + ridge_h - thick, cz], [cx + hx, by + ridge_h - thick, cz], [0.0, -1.0, 0.4], roof_m);
        self.quad_oriented([cx + hx, by - thick, cz - hz], [cx - hx, by - thick, cz - hz], [cx - hx, by, cz - hz], [cx + hx, by, cz - hz], [0.0, 0.0, -1.0], ridge_m);

        // End bargeboards at ±hx
        for sx in [-1.0_f32, 1.0] {
            let ex = cx + sx * hx;
            self.quad_oriented([ex, by - thick, cz + hz], [ex, by, cz + hz], [ex, by + ridge_h, cz], [ex, by + ridge_h - thick, cz], [sx, 0.0, 0.0], ridge_m);
            self.quad_oriented([ex, by, cz - hz], [ex, by - thick, cz - hz], [ex, by + ridge_h - thick, cz], [ex, by + ridge_h, cz], [sx, 0.0, 0.0], ridge_m);
        }

        // Brick/plaster gable wall triangles recessed cleanly inside roof ends
        self.tri_oriented([cx - wx, by, cz - wz], [cx - wx, by, cz + wz], [cx - wx, by + ridge_h - 0.5, cz], [-1.0, 0.0, 0.0], gable_m);
        self.tri_oriented([cx + wx, by, cz + wz], [cx + wx, by, cz - wz], [cx + wx, by + ridge_h - 0.5, cz], [1.0, 0.0, 0.0], gable_m);

        // Ridge cap along X
        self.rbox([cx, by + ridge_h + 0.6, cz], [len_x + overhang * 2.0 + 1.0, 2.0, 3.0], ridge_m);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn gable_roof_x_transparent(
        &mut self,
        base_center: [f32; 3],
        len_x: f32,
        span_z: f32,
        ridge_h: f32,
        overhang: f32,
        thick: f32,
        roof_m: Mat,
        gable_m: Mat,
        ridge_m: Mat,
        rafter_m: Mat,
        alpha: f32,
        rafter_xs: &[f32],
    ) {
        let [cx, by, cz] = base_center;
        let hx = len_x * 0.5 + overhang;
        let hz = span_z * 0.5 + overhang;
        let wx = len_x * 0.5;
        let wz = span_z * 0.5;

        // Single-surface translucent roof slopes (+Z and -Z) rendered double-sided in the glass pipeline
        self.quad_oriented_glass(
            [cx - hx, by, cz + hz],
            [cx + hx, by, cz + hz],
            [cx + hx, by + ridge_h, cz],
            [cx - hx, by + ridge_h, cz],
            [0.0, 1.0, 0.6],
            roof_m,
            alpha,
        );
        self.quad_oriented_glass(
            [cx + hx, by, cz - hz],
            [cx - hx, by, cz - hz],
            [cx - hx, by + ridge_h, cz],
            [cx + hx, by + ridge_h, cz],
            [0.0, 1.0, -0.6],
            roof_m,
            alpha,
        );

        // Opaque eaves fascia strips along ±Z
        self.quad_oriented(
            [cx - hx, by - thick, cz + hz],
            [cx + hx, by - thick, cz + hz],
            [cx + hx, by, cz + hz],
            [cx - hx, by, cz + hz],
            [0.0, 0.0, 1.0],
            ridge_m,
        );
        self.quad_oriented(
            [cx + hx, by - thick, cz - hz],
            [cx - hx, by - thick, cz - hz],
            [cx - hx, by, cz - hz],
            [cx + hx, by, cz - hz],
            [0.0, 0.0, -1.0],
            ridge_m,
        );

        // End bargeboards at ±hx
        for sx in [-1.0_f32, 1.0] {
            let ex = cx + sx * hx;
            self.quad_oriented([ex, by - thick, cz + hz], [ex, by, cz + hz], [ex, by + ridge_h, cz], [ex, by + ridge_h - thick, cz], [sx, 0.0, 0.0], ridge_m);
            self.quad_oriented([ex, by, cz - hz], [ex, by - thick, cz - hz], [ex, by + ridge_h - thick, cz], [ex, by + ridge_h, cz], [sx, 0.0, 0.0], ridge_m);
        }

        // Steel rafters along roof slopes for structural framing without obstructing interior tracks
        for &rx in rafter_xs {
            self.strut_between([cx + rx, by, cz + hz], [cx + rx, by + ridge_h, cz], 2.0, 2.2, rafter_m);
            self.strut_between([cx + rx, by, cz - hz], [cx + rx, by + ridge_h, cz], 2.0, 2.2, rafter_m);
        }

        // Brick gable wall triangles recessed cleanly inside roof ends
        self.tri_oriented([cx - wx, by, cz - wz], [cx - wx, by, cz + wz], [cx - wx, by + ridge_h - 0.5, cz], [-1.0, 0.0, 0.0], gable_m);
        self.tri_oriented([cx + wx, by, cz + wz], [cx + wx, by, cz - wz], [cx + wx, by + ridge_h - 0.5, cz], [1.0, 0.0, 0.0], gable_m);

        // Ridge cap along X
        self.rbox([cx, by + ridge_h + 0.6, cz], [len_x + overhang * 2.0 + 1.0, 2.0, 3.0], ridge_m);
    }

    pub(crate) fn hip_roof(
        &mut self,
        base_center: [f32; 3],
        len_x: f32,
        span_z: f32,
        ridge_len_x: f32,
        ridge_h: f32,
        roof_m: Mat,
        ridge_m: Mat,
    ) {
        let [cx, by, cz] = base_center;
        let hx = len_x * 0.5;
        let hz = span_z * 0.5;
        let rlx = (ridge_len_x * 0.5).min(hx * 0.9);
        let ry = by + ridge_h;

        let fl = [cx - hx, by, cz + hz];
        let fr = [cx + hx, by, cz + hz];
        let br = [cx + hx, by, cz - hz];
        let bl = [cx - hx, by, cz - hz];
        let rl = [cx - rlx, ry, cz];
        let rr = [cx + rlx, ry, cz];

        self.quad_oriented(fl, fr, rr, rl, [0.0, 0.7, 1.0], roof_m);
        self.quad_oriented(br, bl, rl, rr, [0.0, 0.7, -1.0], roof_m);
        self.tri_oriented(bl, fl, rl, [-1.0, 0.7, 0.0], roof_m);
        self.tri_oriented(fr, br, rr, [1.0, 0.7, 0.0], roof_m);
        self.quad_oriented(bl, fl, fr, br, [0.0, -1.0, 0.0], roof_m);
        self.rbox([cx, ry + 0.5, cz], [rlx * 2.0 + 2.0, 2.0, 2.8], ridge_m);
    }

    pub(super) fn sawtooth_roof_bay(
        &mut self,
        x0: f32,
        x1: f32,
        z0: f32,
        z1: f32,
        base_y: f32,
        peak_h: f32,
        roof_m: Mat,
        glass_m: Mat,
        frame_m: Mat,
    ) {
        // Steep glazed north/front face at z1, sloped deck down to z0
        let fl = [x0, base_y, z1];
        let fr = [x1, base_y, z1];
        let tl = [x0, base_y + peak_h, z1 - (z1 - z0) * 0.08];
        let tr = [x1, base_y + peak_h, z1 - (z1 - z0) * 0.08];
        let bl = [x0, base_y, z0];
        let br = [x1, base_y, z0];

        // Sloped solid metal roof back
        self.quad_oriented(bl, br, tr, tl, [0.0, 1.0, -0.5], roof_m);
        // Side gable cheeks
        self.tri_oriented(bl, fl, tl, [-1.0, 0.0, 0.0], frame_m);
        self.tri_oriented(fr, br, tr, [1.0, 0.0, 0.0], frame_m);
        // Glazed skylight strip & mullions
        self.quad_oriented(fl, fr, tr, tl, [0.0, 0.2, 1.0], glass_m);
        self.rbox([(x0 + x1) * 0.5, base_y + peak_h + 0.4, tl[2]], [x1 - x0 + 1.0, 1.6, 2.2], frame_m);
        let span = x1 - x0;
        let n_mul = ((span / 32.0).round() as i32).max(2);
        for k in 1..n_mul {
            let mx = x0 + (k as f32 / n_mul as f32) * span;
            self.strut_between([mx, base_y, z1 + 0.3], [mx, base_y + peak_h, tl[2] + 0.3], 1.4, 1.0, frame_m);
        }
    }

    pub(super) fn window_z(
        &mut self,
        x: f32,
        y: f32,
        wall_z: f32,
        side: f32,
        win_w: f32,
        win_h: f32,
        glass_m: Mat,
        frame_m: Mat,
        sill_m: Mat,
        lintel_m: Mat,
    ) {
        // Non-overlapping depth layers from wall_z outward (+side) so frame, glass & mullions never z-fight
        self.rbox([x, y, wall_z + side * 0.45], [win_w + 2.2, win_h + 2.2, 0.8], frame_m);
        self.rbox([x, y, wall_z + side * 1.05], [win_w, win_h, 0.36], glass_m);
        self.rbox([x, y, wall_z + side * 1.42], [0.9, win_h, 0.32], frame_m);
        self.rbox([x, y + win_h * 0.14, wall_z + side * 1.42], [win_w, 0.9, 0.32], frame_m);
        self.rbox([x, y - win_h * 0.5 - 1.1, wall_z + side * 1.15], [win_w + 4.0, 1.6, 2.2], sill_m);
        self.rbox([x, y + win_h * 0.5 + 1.3, wall_z + side * 0.85], [win_w + 3.2, 2.2, 1.5], lintel_m);
    }

    pub(super) fn window_x(
        &mut self,
        wall_x: f32,
        y: f32,
        z: f32,
        side: f32,
        win_d: f32,
        win_h: f32,
        glass_m: Mat,
        frame_m: Mat,
        sill_m: Mat,
        lintel_m: Mat,
    ) {
        self.rbox([wall_x + side * 0.45, y, z], [0.8, win_h + 2.2, win_d + 2.2], frame_m);
        self.rbox([wall_x + side * 1.05, y, z], [0.36, win_h, win_d], glass_m);
        self.rbox([wall_x + side * 1.42, y, z], [0.32, win_h, 0.9], frame_m);
        self.rbox([wall_x + side * 1.42, y + win_h * 0.14, z], [0.32, 0.9, win_d], frame_m);
        self.rbox([wall_x + side * 1.15, y - win_h * 0.5 - 1.1, z], [2.2, 1.6, win_d + 4.0], sill_m);
        self.rbox([wall_x + side * 0.85, y + win_h * 0.5 + 1.3, z], [1.5, 2.2, win_d + 3.2], lintel_m);
    }

    pub(super) fn clock_face_z(&mut self, center: [f32; 3], side: f32, radius: f32, rim_m: Mat, dial_m: Mat, hand_m: Mat) {
        self.cyl_z([center[0], center[1], center[2] + side * 0.45], radius, radius, 0.8, 24, rim_m);
        self.cyl_z([center[0], center[1], center[2] + side * 1.05], radius * 0.84, radius * 0.84, 0.35, 24, dial_m);
        let zf = center[2] + side * 1.40;
        self.rbox([center[0] + radius * 0.26, center[1], zf], [radius * 0.52, radius * 0.13, 0.3], hand_m);
        self.rbox([center[0], center[1] + radius * 0.34, zf], [radius * 0.11, radius * 0.68, 0.3], hand_m);
    }

    pub(super) fn clock_face_x(&mut self, center: [f32; 3], side: f32, radius: f32, rim_m: Mat, dial_m: Mat, hand_m: Mat) {
        self.cyl_x([center[0] + side * 0.45, center[1], center[2]], radius, radius, 0.8, 24, rim_m);
        self.cyl_x([center[0] + side * 1.05, center[1], center[2]], radius * 0.84, radius * 0.84, 0.35, 24, dial_m);
        let xf = center[0] + side * 1.40;
        self.rbox([xf, center[1], center[2] + radius * 0.26], [0.3, radius * 0.13, radius * 0.52], hand_m);
        self.rbox([xf, center[1] + radius * 0.34, center[2]], [0.3, radius * 0.68, radius * 0.11], hand_m);
    }
}
