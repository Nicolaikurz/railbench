use railbench_core::types::Model3D;

use crate::viewer3d::{normalize3, rot_xz, Vertex3D, MAT_DEFAULT};

/// Per-vertex PBR-like material descriptor packed into `Vertex3D`:
/// - `rough`: surface roughness `[0.04, 1.0]`
/// - `metal`: metallic factor `[0.0, 1.0]`
/// - `emissive`: `> 0.0` always-on self-illumination; `< 0.0` dusk/night window glow magnitude
#[derive(Clone, Copy)]
pub(crate) struct Mat {
    pub(crate) col: [f32; 3],
    pub(crate) rough: f32,
    pub(crate) metal: f32,
    pub(crate) emissive: f32,
}

impl Mat {
    pub(crate) const fn matte(rgb: u32, rough: f32) -> Self {
        Self {
            col: hex(rgb),
            rough,
            metal: 0.02,
            emissive: 0.0,
        }
    }

    pub(crate) const fn metal(rgb: u32, rough: f32, metal: f32) -> Self {
        Self {
            col: hex(rgb),
            rough,
            metal,
            emissive: 0.0,
        }
    }

    pub(crate) const fn glass(rgb: u32) -> Self {
        Self {
            col: hex(rgb),
            rough: 0.10,
            metal: 0.25,
            emissive: 0.0,
        }
    }

    /// Daytime dark reflective pane that glows warmly with `emissive = -glow` as night falls.
    pub(crate) const fn warm_window(rgb: u32, glow: f32) -> Self {
        Self {
            col: hex(rgb),
            rough: 0.14,
            metal: 0.18,
            emissive: -glow,
        }
    }

    pub(crate) const fn emissive(rgb: u32, strength: f32) -> Self {
        Self {
            col: hex(rgb),
            rough: 0.20,
            metal: 0.05,
            emissive: strength,
        }
    }

    pub(crate) fn with_col(self, col: [f32; 3]) -> Self {
        Self { col, ..self }
    }

    #[inline]
    pub(crate) fn pack(self) -> [f32; 3] {
        [self.rough, self.metal, self.emissive]
    }
}

/// Convert `0xRRGGBB` to a linear-weighted color curve suitable for `Rgba8UnormSrgb` output.
pub(crate) const fn hex(rgb: u32) -> [f32; 3] {
    let r = ((rgb >> 16) & 0xFF) as f32 / 255.0;
    let g = ((rgb >> 8) & 0xFF) as f32 / 255.0;
    let b = (rgb & 0xFF) as f32 / 255.0;
    // Slight gamma darkening (x^1.32 = x * sqrt(sqrt(x)) approx via polynomial) keeps stone, brick & wood rich
    [
        r * (0.68 + 0.32 * r),
        g * (0.68 + 0.32 * g),
        b * (0.68 + 0.32 * b),
    ]
}

#[inline]
pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(crate) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(crate) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
pub(crate) fn rot_euler_xyz(p: [f32; 3], rx: f32, ry: f32, rz: f32) -> [f32; 3] {
    let [mut x, mut y, mut z] = p;
    if rx.abs() > 1e-6 {
        let (s, c) = rx.sin_cos();
        let ny = y * c - z * s;
        let nz = y * s + z * c;
        y = ny;
        z = nz;
    }
    if ry.abs() > 1e-6 {
        let (s, c) = ry.sin_cos();
        let nx = x * c + z * s;
        let nz = -x * s + z * c;
        x = nx;
        z = nz;
    }
    if rz.abs() > 1e-6 {
        let (s, c) = rz.sin_cos();
        let nx = x * c - y * s;
        let ny = x * s + y * c;
        x = nx;
        y = ny;
    }
    [x, y, z]
}

/// Shared 3D primitive geometry emission over any builder providing local->world vertex transform & mesh buffers.
pub(crate) trait PrimBuilder {
    fn xform_pos(&self, p: [f32; 3]) -> [f32; 3];
    fn xform_norm(&self, n: [f32; 3]) -> [f32; 3];
    fn mesh_buffers(&mut self) -> (&mut Vec<Vertex3D>, &mut Vec<u32>);

    #[inline]
    fn push_raw_tri(&mut self, p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], n: [f32; 3], m: Mat) {
        let wn = self.xform_norm(n);
        let wp0 = self.xform_pos(p0);
        let wp1 = self.xform_pos(p1);
        let wp2 = self.xform_pos(p2);
        let mp = m.pack();
        let (verts, idxs) = self.mesh_buffers();
        let base = verts.len() as u32;
        verts.push(Vertex3D::new(wp0, wn, m.col, mp));
        verts.push(Vertex3D::new(wp1, wn, m.col, mp));
        verts.push(Vertex3D::new(wp2, wn, m.col, mp));
        idxs.extend_from_slice(&[base, base + 1, base + 2]);
    }

    #[inline]
    fn push_raw_quad(&mut self, p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], p3: [f32; 3], n: [f32; 3], m: Mat) {
        let wn = self.xform_norm(n);
        let wp0 = self.xform_pos(p0);
        let wp1 = self.xform_pos(p1);
        let wp2 = self.xform_pos(p2);
        let wp3 = self.xform_pos(p3);
        let mp = m.pack();
        let (verts, idxs) = self.mesh_buffers();
        let base = verts.len() as u32;
        verts.push(Vertex3D::new(wp0, wn, m.col, mp));
        verts.push(Vertex3D::new(wp1, wn, m.col, mp));
        verts.push(Vertex3D::new(wp2, wn, m.col, mp));
        verts.push(Vertex3D::new(wp3, wn, m.col, mp));
        idxs.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn push_smooth_quad(
        &mut self,
        p0: [f32; 3],
        p1: [f32; 3],
        p2: [f32; 3],
        p3: [f32; 3],
        n0: [f32; 3],
        n1: [f32; 3],
        n2: [f32; 3],
        n3: [f32; 3],
        m: Mat,
    ) {
        let wp0 = self.xform_pos(p0);
        let wp1 = self.xform_pos(p1);
        let wp2 = self.xform_pos(p2);
        let wp3 = self.xform_pos(p3);
        let wn0 = self.xform_norm(n0);
        let wn1 = self.xform_norm(n1);
        let wn2 = self.xform_norm(n2);
        let wn3 = self.xform_norm(n3);
        let mp = m.pack();
        let (verts, idxs) = self.mesh_buffers();
        let base = verts.len() as u32;
        verts.push(Vertex3D::new(wp0, wn0, m.col, mp));
        verts.push(Vertex3D::new(wp1, wn1, m.col, mp));
        verts.push(Vertex3D::new(wp2, wn2, m.col, mp));
        verts.push(Vertex3D::new(wp3, wn3, m.col, mp));
        idxs.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn push_smooth_tri(
        &mut self,
        p0: [f32; 3],
        p1: [f32; 3],
        p2: [f32; 3],
        n0: [f32; 3],
        n1: [f32; 3],
        n2: [f32; 3],
        m: Mat,
    ) {
        let wp0 = self.xform_pos(p0);
        let wp1 = self.xform_pos(p1);
        let wp2 = self.xform_pos(p2);
        let wn0 = self.xform_norm(n0);
        let wn1 = self.xform_norm(n1);
        let wn2 = self.xform_norm(n2);
        let mp = m.pack();
        let (verts, idxs) = self.mesh_buffers();
        let base = verts.len() as u32;
        verts.push(Vertex3D::new(wp0, wn0, m.col, mp));
        verts.push(Vertex3D::new(wp1, wn1, m.col, mp));
        verts.push(Vertex3D::new(wp2, wn2, m.col, mp));
        idxs.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn rbox(&mut self, center: [f32; 3], size: [f32; 3], m: Mat) {
        self.obox(center, size, [0.0, 0.0, 0.0], m);
    }

    fn obox(&mut self, center: [f32; 3], size: [f32; 3], euler: [f32; 3], m: Mat) {
        let hx = size[0] * 0.5;
        let hy = size[1] * 0.5;
        let hz = size[2] * 0.5;
        let [rx, ry, rz] = euler;
        let pt = |x: f32, y: f32, z: f32| -> [f32; 3] {
            let r = rot_euler_xyz([x, y, z], rx, ry, rz);
            [center[0] + r[0], center[1] + r[1], center[2] + r[2]]
        };
        let nm = |nx: f32, ny: f32, nz: f32| -> [f32; 3] {
            normalize3(rot_euler_xyz([nx, ny, nz], rx, ry, rz))
        };

        self.push_raw_quad(pt(-hx, hy, -hz), pt(hx, hy, -hz), pt(hx, hy, hz), pt(-hx, hy, hz), nm(0.0, 1.0, 0.0), m);
        self.push_raw_quad(pt(-hx, -hy, hz), pt(hx, -hy, hz), pt(hx, -hy, -hz), pt(-hx, -hy, -hz), nm(0.0, -1.0, 0.0), m);
        self.push_raw_quad(pt(-hx, -hy, hz), pt(hx, -hy, hz), pt(hx, hy, hz), pt(-hx, hy, hz), nm(0.0, 0.0, 1.0), m);
        self.push_raw_quad(pt(hx, -hy, -hz), pt(-hx, -hy, -hz), pt(-hx, hy, -hz), pt(hx, hy, -hz), nm(0.0, 0.0, -1.0), m);
        self.push_raw_quad(pt(hx, -hy, hz), pt(hx, -hy, -hz), pt(hx, hy, -hz), pt(hx, hy, hz), nm(1.0, 0.0, 0.0), m);
        self.push_raw_quad(pt(-hx, -hy, -hz), pt(-hx, -hy, hz), pt(-hx, hy, hz), pt(-hx, hy, -hz), nm(-1.0, 0.0, 0.0), m);
    }

    fn strut_between(&mut self, p0: [f32; 3], p1: [f32; 3], width: f32, depth: f32, m: Mat) {
        let d = sub3(p1, p0);
        let len = dot3(d, d).sqrt().max(1e-4);
        let axis = [d[0] / len, d[1] / len, d[2] / len];
        let up_ref = if axis[1].abs() > 0.92 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = normalize3(cross3(axis, up_ref));
        let v = normalize3(cross3(u, axis));
        let hw = width * 0.5;
        let hd = depth * 0.5;

        let mk = |base: [f32; 3], su: f32, sv: f32| -> [f32; 3] {
            [
                base[0] + u[0] * su * hw + v[0] * sv * hd,
                base[1] + u[1] * su * hw + v[1] * sv * hd,
                base[2] + u[2] * su * hw + v[2] * sv * hd,
            ]
        };
        let a00 = mk(p0, -1.0, -1.0);
        let a10 = mk(p0, 1.0, -1.0);
        let a11 = mk(p0, 1.0, 1.0);
        let a01 = mk(p0, -1.0, 1.0);
        let b00 = mk(p1, -1.0, -1.0);
        let b10 = mk(p1, 1.0, -1.0);
        let b11 = mk(p1, 1.0, 1.0);
        let b01 = mk(p1, -1.0, 1.0);

        self.push_raw_quad(a10, a11, b11, b10, u, m);
        self.push_raw_quad(a01, a00, b00, b01, [-u[0], -u[1], -u[2]], m);
        self.push_raw_quad(a11, a01, b01, b11, v, m);
        self.push_raw_quad(a00, a10, b10, b00, [-v[0], -v[1], -v[2]], m);
        self.push_raw_quad(b00, b10, b11, b01, axis, m);
        self.push_raw_quad(a01, a11, a10, a00, [-axis[0], -axis[1], -axis[2]], m);
    }

    fn cyl_between(&mut self, p0: [f32; 3], p1: [f32; 3], r0: f32, r1: f32, segs: usize, m: Mat) {
        let segs = segs.max(8);
        let d = sub3(p1, p0);
        let len = dot3(d, d).sqrt().max(1e-4);
        let axis = [d[0] / len, d[1] / len, d[2] / len];
        let up_ref = if axis[1].abs() > 0.92 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
        let u = normalize3(cross3(axis, up_ref));
        let v = normalize3(cross3(axis, u));
        let dr = r0 - r1;

        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();

            let dir0 = [u[0] * c0 + v[0] * s0, u[1] * c0 + v[1] * s0, u[2] * c0 + v[2] * s0];
            let dir1 = [u[0] * c1 + v[0] * s1, u[1] * c1 + v[1] * s1, u[2] * c1 + v[2] * s1];
            let n0 = normalize3([
                dir0[0] * len + axis[0] * dr,
                dir0[1] * len + axis[1] * dr,
                dir0[2] * len + axis[2] * dr,
            ]);
            let n1 = normalize3([
                dir1[0] * len + axis[0] * dr,
                dir1[1] * len + axis[1] * dr,
                dir1[2] * len + axis[2] * dr,
            ]);

            let q0 = [p0[0] + dir0[0] * r0, p0[1] + dir0[1] * r0, p0[2] + dir0[2] * r0];
            let q1 = [p0[0] + dir1[0] * r0, p0[1] + dir1[1] * r0, p0[2] + dir1[2] * r0];
            let q2 = [p1[0] + dir1[0] * r1, p1[1] + dir1[1] * r1, p1[2] + dir1[2] * r1];
            let q3 = [p1[0] + dir0[0] * r1, p1[1] + dir0[1] * r1, p1[2] + dir0[2] * r1];

            if r0 > 1e-3 && r1 > 1e-3 {
                self.push_smooth_quad(q0, q1, q2, q3, n0, n1, n1, n0, m);
            } else if r0 > 1e-3 {
                let nm = normalize3([n0[0] + n1[0], n0[1] + n1[1], n0[2] + n1[2]]);
                self.push_smooth_tri(q0, q1, p1, n0, n1, nm, m);
            }

            if r0 > 1e-3 {
                self.push_raw_tri(p0, q1, q0, [-axis[0], -axis[1], -axis[2]], m);
            }
            if r1 > 1e-3 {
                self.push_raw_tri(p1, q3, q2, axis, m);
            }
        }
    }

    fn cyl_y(&mut self, center: [f32; 3], r_top: f32, r_bot: f32, height: f32, segs: usize, m: Mat) {
        self.cyl_between(
            [center[0], center[1] - height * 0.5, center[2]],
            [center[0], center[1] + height * 0.5, center[2]],
            r_bot,
            r_top,
            segs,
            m,
        );
    }

    fn cyl_x(&mut self, center: [f32; 3], r_neg: f32, r_pos: f32, length: f32, segs: usize, m: Mat) {
        self.cyl_between(
            [center[0] - length * 0.5, center[1], center[2]],
            [center[0] + length * 0.5, center[1], center[2]],
            r_neg,
            r_pos,
            segs,
            m,
        );
    }

    fn cyl_z(&mut self, center: [f32; 3], r_neg: f32, r_pos: f32, length: f32, segs: usize, m: Mat) {
        self.cyl_between(
            [center[0], center[1], center[2] - length * 0.5],
            [center[0], center[1], center[2] + length * 0.5],
            r_neg,
            r_pos,
            segs,
            m,
        );
    }

    fn curved_pipe(&mut self, pts: &[[f32; 3]], radius: f32, segs: usize, m: Mat) {
        for w in pts.windows(2) {
            self.cyl_between(w[0], w[1], radius, radius, segs, m);
        }
    }
}

pub(crate) struct ModelBuilder<'a> {
    verts: &'a mut Vec<Vertex3D>,
    idxs: &'a mut Vec<u32>,
    glass_idxs: Option<&'a mut Vec<u32>>,
    origin: [f32; 3],
    rot_sc: (f32, f32),
    pitch_sc: Option<(f32, f32)>,
    scale: [f32; 3],
    inv_scale: [f32; 3],
}

impl<'a> ModelBuilder<'a> {
    pub(crate) fn new(
        verts: &'a mut Vec<Vertex3D>,
        idxs: &'a mut Vec<u32>,
        origin: [f32; 3],
        rot_rad: f32,
        target_size: [f32; 3],
        nominal_size: [f32; 3],
    ) -> Self {
        Self::new_with_glass(verts, idxs, None, origin, rot_rad, target_size, nominal_size)
    }

    pub(crate) fn new_with_glass(
        verts: &'a mut Vec<Vertex3D>,
        idxs: &'a mut Vec<u32>,
        glass_idxs: Option<&'a mut Vec<u32>>,
        origin: [f32; 3],
        rot_rad: f32,
        target_size: [f32; 3],
        nominal_size: [f32; 3],
    ) -> Self {
        let sx = (target_size[0] / nominal_size[0].max(1.0)).max(0.05);
        let sy = (target_size[1] / nominal_size[1].max(1.0)).max(0.05);
        let sz = (target_size[2] / nominal_size[2].max(1.0)).max(0.05);
        Self {
            verts,
            idxs,
            glass_idxs,
            origin,
            rot_sc: rot_rad.sin_cos(),
            pitch_sc: None,
            scale: [sx, sy, sz],
            inv_scale: [1.0 / sx, 1.0 / sy, 1.0 / sz],
        }
    }

    pub(crate) fn with_pitch(mut self, pitch_rad: f32) -> Self {
        self.pitch_sc = (pitch_rad.abs() > 1e-5).then(|| pitch_rad.sin_cos());
        self
    }
}

impl PrimBuilder for ModelBuilder<'_> {
    #[inline]
    fn xform_pos(&self, p: [f32; 3]) -> [f32; 3] {
        let mut sx = p[0] * self.scale[0];
        let mut sy = p[1] * self.scale[1];
        let sz = p[2] * self.scale[2];
        if let Some((sp, cp)) = self.pitch_sc {
            let nx = sx * cp - sy * sp;
            let ny = sx * sp + sy * cp;
            sx = nx;
            sy = ny;
        }
        let (s, c) = self.rot_sc;
        [
            self.origin[0] + (sx * c - sz * s),
            self.origin[1] + sy,
            self.origin[2] + (sx * s + sz * c),
        ]
    }

    #[inline]
    fn xform_norm(&self, n: [f32; 3]) -> [f32; 3] {
        let mut nx = n[0] * self.inv_scale[0];
        let mut ny = n[1] * self.inv_scale[1];
        let nz = n[2] * self.inv_scale[2];
        if let Some((sp, cp)) = self.pitch_sc {
            let rnx = nx * cp - ny * sp;
            let rny = nx * sp + ny * cp;
            nx = rnx;
            ny = rny;
        }
        let (s, c) = self.rot_sc;
        normalize3([nx * c - nz * s, ny, nx * s + nz * c])
    }

    #[inline]
    fn mesh_buffers(&mut self) -> (&mut Vec<Vertex3D>, &mut Vec<u32>) {
        (self.verts, self.idxs)
    }
}

impl<'a> ModelBuilder<'a> {

    pub(crate) fn quad_oriented(&mut self, p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], p3: [f32; 3], outward: [f32; 3], m: Mat) {
        let mut n = cross3(sub3(p1, p0), sub3(p2, p0));
        if dot3(n, n) < 1e-8 {
            n = outward;
        }
        if dot3(n, outward) < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        self.push_raw_quad(p0, p1, p2, p3, normalize3(n), m);
    }

    #[inline]
    pub(crate) fn push_raw_quad_glass(
        &mut self,
        p0: [f32; 3],
        p1: [f32; 3],
        p2: [f32; 3],
        p3: [f32; 3],
        n: [f32; 3],
        m: Mat,
        alpha: f32,
    ) {
        if self.glass_idxs.is_some() {
            let wn = self.xform_norm(n);
            let wp0 = self.xform_pos(p0);
            let wp1 = self.xform_pos(p1);
            let wp2 = self.xform_pos(p2);
            let wp3 = self.xform_pos(p3);
            let mp = m.pack();
            let base = self.verts.len() as u32;
            self.verts.push(Vertex3D::new_alpha(wp0, wn, m.col, alpha, mp));
            self.verts.push(Vertex3D::new_alpha(wp1, wn, m.col, alpha, mp));
            self.verts.push(Vertex3D::new_alpha(wp2, wn, m.col, alpha, mp));
            self.verts.push(Vertex3D::new_alpha(wp3, wn, m.col, alpha, mp));
            if let Some(ref mut gidx) = self.glass_idxs {
                gidx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        } else {
            self.push_raw_quad(p0, p1, p2, p3, n, m);
        }
    }

    pub(crate) fn quad_oriented_glass(
        &mut self,
        p0: [f32; 3],
        p1: [f32; 3],
        p2: [f32; 3],
        p3: [f32; 3],
        outward: [f32; 3],
        m: Mat,
        alpha: f32,
    ) {
        let mut n = cross3(sub3(p1, p0), sub3(p2, p0));
        if dot3(n, n) < 1e-8 {
            n = outward;
        }
        if dot3(n, outward) < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        self.push_raw_quad_glass(p0, p1, p2, p3, normalize3(n), m, alpha);
    }

    /// Emits a rotated box whose top and side panes are rendered through `glass_idxs`.
    pub(crate) fn obox_glass(&mut self, center: [f32; 3], size: [f32; 3], euler: [f32; 3], m: Mat, alpha: f32) {
        let hx = size[0] * 0.5;
        let hy = size[1] * 0.5;
        let hz = size[2] * 0.5;
        let [rx, ry, rz] = euler;
        let pt = |x: f32, y: f32, z: f32| -> [f32; 3] {
            let r = rot_euler_xyz([x, y, z], rx, ry, rz);
            [center[0] + r[0], center[1] + r[1], center[2] + r[2]]
        };
        let nm = |nx: f32, ny: f32, nz: f32| -> [f32; 3] {
            normalize3(rot_euler_xyz([nx, ny, nz], rx, ry, rz))
        };
        self.push_raw_quad_glass(pt(-hx, hy, -hz), pt(hx, hy, -hz), pt(hx, hy, hz), pt(-hx, hy, hz), nm(0.0, 1.0, 0.0), m, alpha);
        self.push_raw_quad_glass(pt(-hx, -hy, hz), pt(hx, -hy, hz), pt(hx, hy, hz), pt(-hx, hy, hz), nm(0.0, 0.0, 1.0), m, alpha);
        self.push_raw_quad_glass(pt(hx, -hy, -hz), pt(-hx, -hy, -hz), pt(-hx, hy, -hz), pt(hx, hy, -hz), nm(0.0, 0.0, -1.0), m, alpha);
        self.push_raw_quad_glass(pt(hx, -hy, hz), pt(hx, -hy, -hz), pt(hx, hy, -hz), pt(hx, hy, hz), nm(1.0, 0.0, 0.0), m, alpha);
        self.push_raw_quad_glass(pt(-hx, -hy, -hz), pt(-hx, -hy, hz), pt(-hx, hy, hz), pt(-hx, hy, -hz), nm(-1.0, 0.0, 0.0), m, alpha);
    }

    /// Emits an axis-aligned glass box (`rbox_glass`) whose walls/roof are rendered through `glass_idxs`.
    pub(crate) fn rbox_glass(&mut self, center: [f32; 3], size: [f32; 3], m: Mat, alpha: f32) {
        self.obox_glass(center, size, [0.0, 0.0, 0.0], m, alpha);
    }

    pub(crate) fn tri_oriented(&mut self, p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], outward: [f32; 3], m: Mat) {
        let mut n = cross3(sub3(p1, p0), sub3(p2, p0));
        if dot3(n, n) < 1e-8 {
            n = outward;
        }
        if dot3(n, outward) < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        self.push_raw_tri(p0, p1, p2, normalize3(n), m);
    }

}

pub(crate) fn push_env_pine_3d(verts: &mut Vec<Vertex3D>, idxs: &mut Vec<u32>, x: f32, floor_y: f32, z: f32, h: f32) {
    let w = h * 0.34;
    let mut b = ModelBuilder::new(verts, idxs, [x, floor_y, z], 0.0, [w, h, w], [55.0, 135.0, 55.0]);
    let bark = Mat::matte(0x3f2e21, 0.94);
    b.cyl_y([0.0, 22.0, 0.0], 2.8, 5.2, 44.0, 7, bark);
    let tiers = [
        (24.0, 27.0, 36.0, Mat::matte(0x14532d, 0.95), 0.1),
        (46.0, 23.0, 34.0, Mat::matte(0x166534, 0.94), 0.6),
        (70.0, 18.0, 32.0, Mat::matte(0x15803d, 0.93), 1.1),
        (95.0, 12.0, 38.0, Mat::matte(0x16a34a, 0.91), 0.4),
    ];
    for (i, (y, r, th, col, yaw)) in tiers.into_iter().enumerate() {
        b.pine_whorl([0.0, y, 0.0], r, th, 8, yaw, 700 + i as u32 * 31, col);
    }
}

#[cfg(test)]
pub(crate) fn push_builtin_model_3d(verts: &mut Vec<Vertex3D>, idxs: &mut Vec<u32>, m: &Model3D, y0: f32) {
    push_builtin_model_3d_with_glass(verts, idxs, None, m, y0);
}

pub(crate) fn push_builtin_model_3d_with_glass(
    verts: &mut Vec<Vertex3D>,
    idxs: &mut Vec<u32>,
    glass_idxs: Option<&mut Vec<u32>>,
    m: &Model3D,
    y0: f32,
) {
    let scale = m.scale.unwrap_or(1.0) as f32;
    let w = m.width as f32 * scale;
    let d = m.depth as f32 * scale;
    let h = m.height as f32 * scale;
    let origin = [m.transform.x as f32, y0, m.transform.y as f32];
    let rot_rad = (m.transform.rotation as f32).to_radians();

    match m.builtin_id.as_deref() {
        Some("station") => build_station(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("signal-box") => build_signal_box(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("engine-shed") => build_engine_shed(verts, idxs, glass_idxs, origin, rot_rad, [w, h, d]),
        Some("turntable-trainhall") => build_turntable_trainhall(verts, idxs, glass_idxs, origin, rot_rad, [w, h, d]),
        Some("town-house") => build_town_house(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("apartment-house") => build_apartment_house(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("water-tower") => build_water_tower(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("coaling-station") => build_coaling_station(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("diesel-fuel-station") => build_diesel_fuel_station(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("light-signal") => build_light_signal(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("buffer-stop") => build_buffer_stop(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("pine-tree") => build_pine_tree(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("christmas-tree") => build_christmas_tree(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("deciduous-tree") => build_deciduous_tree(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("platform-lamp") => build_platform_lamp(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("platform") | Some("bahnsteig") => build_platform(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("skyscraper") => build_skyscraper(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("industry-building") => build_industry_building(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("underfloor-motor") => build_underfloor_motor(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("cable-duct") => build_cable_duct(verts, idxs, origin, rot_rad, [w, h, d]),
        Some("underfloor-box") => build_underfloor_box(verts, idxs, origin, rot_rad, [w, h, d]),
        Some(
            id @ ("loco-br243"
            | "loco-br96"
            | "loco-v60"
            | "wagon-passenger"
            | "wagon-freight"
            | "car-sedan"
            | "car-truck"
            | "car-bus"),
        ) => push_vehicle_3d(verts, idxs, id, origin, rot_rad, 0.0, [w, h, d], 0.0, [0.68, 0.14, 0.16], true, false),
        _ => build_generic_building(verts, idxs, origin, rot_rad, [w, h, d]),
    }
}

mod primitives;
mod railway_buildings;
#[allow(unused_imports)]
use railway_buildings::*;
mod service_buildings;
#[allow(unused_imports)]
use service_buildings::*;
mod signals_and_scenery;
#[allow(unused_imports)]
use signals_and_scenery::*;
mod underfloor;
#[allow(unused_imports)]
use underfloor::*;
mod vehicles;
#[allow(unused_imports)]
pub(crate) use vehicles::push_vehicle_3d;
#[allow(unused_imports)]
pub(crate) use signals_and_scenery::{
    build_buffer_stop_with_signal, build_light_signal, build_light_signal_with_aspect,
    build_turnout_accessories_3d,
};
#[cfg(test)]
mod tests;
