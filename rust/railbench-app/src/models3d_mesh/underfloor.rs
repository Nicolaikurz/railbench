use super::*;

// ----------------------------------------------------------------------------
// UNTERBAU: boxes hanging below the baseboard (point motors, cable ducts, generic boxes).
// The model origin is the box bottom; the mesh fills the whole box so the NEM 102 check
// (which uses the box) matches what is drawn.
// ----------------------------------------------------------------------------

/// Under-table point motor: housing, mounting flange at the top, drive rod through the plate.
pub(crate) fn build_underfloor_motor(verts: &mut Vec<Vertex3D>, idxs: &mut Vec<u32>, origin: [f32; 3], rot: f32, size: [f32; 3]) {
    let mut b = ModelBuilder::new(verts, idxs, origin, rot, size, [70.0, 50.0, 40.0]);
    let housing = Mat::matte(0x1f2937, 0.72);
    let flange = Mat::metal(0x9ca3af, 0.45, 0.70);
    let label = Mat::matte(0xfacc15, 0.60);
    let brass = Mat::metal(0xb45309, 0.35, 0.85);
    // housing (lower 44 mm) + flange plate screwed to the underside of the baseboard
    b.rbox([0.0, 22.0, 0.0], [62.0, 44.0, 36.0], housing);
    b.rbox([0.0, 47.0, 0.0], [70.0, 6.0, 40.0], flange);
    // terminal strip and type label on the long side
    b.rbox([-14.0, 10.0, 18.3], [28.0, 8.0, 1.2], label);
    for k in 0..4 {
        b.rbox([4.0 + k as f32 * 7.0, 9.0, 18.6], [4.0, 4.0, 1.4], brass);
    }
}

/// Cable duct: open U-channel with cover clips and a few cables.
pub(crate) fn build_cable_duct(verts: &mut Vec<Vertex3D>, idxs: &mut Vec<u32>, origin: [f32; 3], rot: f32, size: [f32; 3]) {
    let mut b = ModelBuilder::new(verts, idxs, origin, rot, size, [400.0, 25.0, 30.0]);
    let pvc = Mat::matte(0x9ca3af, 0.80);
    let cover = Mat::matte(0xd1d5db, 0.75);
    b.rbox([0.0, 1.0, 0.0], [400.0, 2.0, 30.0], pvc);
    b.rbox([0.0, 12.5, -14.0], [400.0, 25.0, 2.0], pvc);
    b.rbox([0.0, 12.5, 14.0], [400.0, 25.0, 2.0], pvc);
    b.rbox([0.0, 24.0, 0.0], [400.0, 2.0, 30.0], cover);
    let cable_cols = [0xdc2626, 0x2563eb, 0x16a34a, 0xeab308];
    for (k, c) in cable_cols.iter().enumerate() {
        b.rbox([0.0, 5.0 + k as f32 * 3.5, -6.0 + k as f32 * 4.0], [396.0, 3.0, 3.0], Mat::matte(*c, 0.65));
    }
}

/// Generic under-table box (decoder, distribution board, frame part).
pub(crate) fn build_underfloor_box(verts: &mut Vec<Vertex3D>, idxs: &mut Vec<u32>, origin: [f32; 3], rot: f32, size: [f32; 3]) {
    let mut b = ModelBuilder::new(verts, idxs, origin, rot, size, [100.0, 40.0, 80.0]);
    let body = Mat::matte(0x475569, 0.70);
    let edge = Mat::matte(0x94a3b8, 0.60);
    let label = Mat::matte(0xf8fafc, 0.55);
    let brass = Mat::metal(0xb45309, 0.35, 0.85);
    // housing below a mounting frame that is screwed to the underside of the plate
    b.rbox([0.0, 19.0, 0.0], [94.0, 38.0, 74.0], body);
    b.rbox([0.0, 39.0, 0.0], [100.0, 2.0, 80.0], edge);
    // mounting tabs in the corners of the frame
    for (x, z) in [(-46.0, -36.0), (46.0, -36.0), (46.0, 36.0), (-46.0, 36.0)] {
        b.rbox([x, 36.5, z], [8.0, 3.0, 8.0], edge);
    }
    // type label and a terminal strip on the front side
    b.rbox([-20.0, 22.0, 37.3], [36.0, 12.0, 0.8], label);
    for k in 0..5 {
        b.rbox([10.0 + k as f32 * 7.0, 10.0, 37.4], [4.0, 4.0, 1.0], brass);
    }
}
