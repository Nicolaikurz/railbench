use super::*;

// Trackbed boards ("Trasse": wood plate mode "tight") in the 2D plan.
//
// The bed follows the real centre line of every track, so curves keep their radius. Where a
// track is connected, both pieces share the same end edge and the bed runs on without a gap;
// open ends stay cut at a right angle to the track. All beds of a layer are merged into one
// surface: overlaps (turnouts, narrow parallel tracks) are cut out once, so the translucent
// fill has the same tone everywhere, and only the outer contour is outlined.

/// Width of the bed in mm.
pub(super) const TRACK_BED_WIDTH_MM: f64 = 72.0;
/// Extra margin of the bed around turntables and transfer tables in mm.
const TABLE_PAD_MM: f64 = 12.0;
const EPS: f64 = 0.02;

type Aabb = (f64, f64, f64, f64);

pub(super) struct TrackBed2D {
    /// Convex polygons that do not overlap each other.
    pub(super) parts: Vec<(Aabb, Vec<Vec2>)>,
    /// Pieces of the outer contour.
    pub(super) outline: Vec<[Vec2; 2]>,
}

fn aabb_of(poly: &[Vec2]) -> Aabb {
    poly.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |b, p| {
        (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y))
    })
}

fn cross(o: Vec2, a: Vec2, b: Vec2) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn lerp(a: Vec2, b: Vec2, t: f64) -> Vec2 {
    Vec2 { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }
}

fn area(poly: &[Vec2]) -> f64 {
    (1..poly.len().saturating_sub(1)).map(|i| cross(poly[0], poly[i], poly[i + 1])).sum::<f64>() * 0.5
}

/// Convex hull with positive orientation (also untangles quads in very tight curves).
fn convex_hull(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |it: &mut dyn Iterator<Item = &Vec2>| {
        let mut out: Vec<Vec2> = Vec::new();
        for &p in it {
            while out.len() >= 2 && cross(out[out.len() - 2], out[out.len() - 1], p) <= 1e-9 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut hull = half(&mut pts.iter());
    hull.extend(half(&mut pts.iter().rev()));
    hull
}

/// Splits a convex polygon at the line a -> b: (left part, right part).
fn split(poly: &[Vec2], a: Vec2, b: Vec2) -> (Vec<Vec2>, Vec<Vec2>) {
    let len = (b.x - a.x).hypot(b.y - a.y).max(1e-9);
    let side = |p: Vec2| {
        let d = cross(a, b, p) / len;
        if d.abs() < 1e-6 { 0.0 } else { d }
    };
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (i, &p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (dp, dq) = (side(p), side(q));
        if dp >= 0.0 {
            left.push(p);
        }
        if dp <= 0.0 {
            right.push(p);
        }
        if dp * dq < 0.0 {
            let x = lerp(p, q, dp / (dp - dq));
            left.push(x);
            right.push(x);
        }
    }
    (left, right)
}

/// Convex `poly` minus convex `cut`, as convex parts.
fn subtract(poly: Vec<Vec2>, cut: &[Vec2], out: &mut Vec<Vec<Vec2>>) {
    // Quick exit: an edge of `cut` with the whole polygon on its outer side
    let apart = (0..cut.len()).any(|i| {
        let (a, b) = (cut[i], cut[(i + 1) % cut.len()]);
        poly.iter().all(|&p| cross(a, b, p) <= 1e-6)
    });
    if apart {
        out.push(poly);
        return;
    }
    let mut outside = Vec::new();
    let mut rest = poly.clone();
    for (i, &a) in cut.iter().enumerate() {
        let (inner, outer) = split(&rest, a, cut[(i + 1) % cut.len()]);
        if outer.len() >= 3 && area(&outer) > 1e-3 {
            outside.push(outer);
        }
        if inner.len() < 3 || area(&inner) < 1e-3 {
            out.push(poly); // no overlap: keep the polygon in one piece
            return;
        }
        rest = inner;
    }
    out.extend(outside);
}

/// Range of segment a -> b hidden by `cover`. Where both contours (nearly) coincide, e.g. at the
/// toe of a turnout, it counts as hidden only when `cover_first`, so exactly one of them draws it.
fn hidden_range(a: Vec2, b: Vec2, cover: &[Vec2], cover_first: bool) -> Option<(f64, f64)> {
    let len = (b.x - a.x).hypot(b.y - a.y);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (i, &p) in cover.iter().enumerate() {
        let q = cover[(i + 1) % cover.len()];
        let l = (q.x - p.x).hypot(q.y - p.y);
        if l < 1e-9 {
            continue;
        }
        let (da, db) = (cross(p, q, a) / l, cross(p, q, b) / l);
        let same_direction = (b.x - a.x) * (q.x - p.x) + (b.y - a.y) * (q.y - p.y) > 0.999 * len * l;
        let tol = if same_direction && !cover_first { -2.0 * EPS } else { 2.0 * EPS };
        let (da, db) = (da + tol, db + tol);
        if da < 0.0 && db < 0.0 {
            return None;
        }
        if da < 0.0 {
            t0 = t0.max(da / (da - db));
        } else if db < 0.0 {
            t1 = t1.min(da / (da - db));
        }
    }
    (t1 > t0).then_some((t0, t1))
}

/// Position and outward direction (radians) where the bed of a piece ends at connector `ci`.
/// Connected tracks meet exactly in the middle between both connectors.
fn bed_end(layout: &Layout, ids: &HashMap<String, usize>, piece: &TrackPiece, ci: usize) -> (Vec2, f64) {
    let c = &piece.connectors[ci];
    let (pos, angle) = (Vec2 { x: c.x, y: c.y }, c.angle);
    let partner = c
        .connected_to
        .as_ref()
        .and_then(|r| layout.pieces.get(*ids.get(&r.piece_id)?)?.connectors.get(r.connector_index));
    match partner {
        Some(o) if (o.x - c.x).hypot(o.y - c.y) < 5.0 => {
            let turn = (o.angle + 180.0 - angle + 180.0).rem_euclid(360.0) - 180.0;
            let turn = if turn.abs() < 20.0 { turn } else { 0.0 };
            (lerp(pos, Vec2 { x: o.x, y: o.y }, 0.5), (angle + turn * 0.5).to_radians())
        }
        _ => (pos, angle.to_radians()),
    }
}

/// Bed of one track branch as convex quads, one per section of the centre line.
fn branch_quads(layout: &Layout, ids: &HashMap<String, usize>, piece: &TrackPiece, branch: &[Vec2], out: &mut Vec<Vec<Vec2>>) {
    let mut pts = branch.to_vec();
    let last = pts.len() - 1;
    let ends = [0, last].map(|i| {
        let near = |c: &railbench_core::types::Connector| (c.x - pts[i].x).hypot(c.y - pts[i].y);
        (0..piece.connectors.len())
            .filter(|&k| near(&piece.connectors[k]) < 1.0)
            .min_by(|&a, &b| near(&piece.connectors[a]).total_cmp(&near(&piece.connectors[b])))
            .map(|k| bed_end(layout, ids, piece, k))
    });
    for (i, end) in [0, last].into_iter().zip(&ends) {
        if let Some((pos, _)) = end {
            pts[i] = *pos;
        }
    }
    let half = TRACK_BED_WIDTH_MM * 0.5;
    // Straight branches need only one quad
    let (a, b) = (pts[0], pts[last]);
    let chord = (b.x - a.x).hypot(b.y - a.y).max(1e-9);
    if pts.iter().all(|p| cross(a, b, *p).abs() / chord < 0.01) {
        pts = vec![a, b];
    }
    // Curves: keep only the points needed for 0.1 mm accuracy
    let mut keep = vec![pts[0]];
    let mut from = 0;
    while from < pts.len() - 1 {
        let mut to = from + 1;
        while to + 1 < pts.len() && {
            let (a, b) = (pts[from], pts[to + 1]);
            let chord = (b.x - a.x).hypot(b.y - a.y).max(1e-9);
            pts[from + 1..=to].iter().all(|p| cross(a, b, *p).abs() / chord < 0.1)
        } {
            to += 1;
        }
        keep.push(pts[to]);
        from = to;
    }
    let pts = keep;
    let n = pts.len();
    let edge = |i: usize| -> [Vec2; 2] {
        let (mut nx, mut ny, scale) = polyline_miter_normal_2d(&pts, i);
        let end = if i == 0 { ends[0].map(|e| e.1 + std::f64::consts::PI) } else if i == n - 1 { ends[1].map(|e| e.1) } else { None };
        if let Some(heading) = end {
            (nx, ny) = (-heading.sin(), heading.cos());
        }
        let d = half * scale;
        [Vec2 { x: pts[i].x + nx * d, y: pts[i].y + ny * d }, Vec2 { x: pts[i].x - nx * d, y: pts[i].y - ny * d }]
    };
    for i in 1..n {
        let ([l0, r0], [l1, r1]) = (edge(i - 1), edge(i));
        out.push(convex_hull(vec![l0, r0, r1, l1]));
    }
}

/// Merges convex polygons into parts without overlap plus their common outer contour.
fn merge(polys: Vec<Vec<Vec2>>) -> TrackBed2D {
    let mut polys: Vec<(Aabb, Vec<Vec2>)> = polys
        .into_iter()
        .filter(|p| p.len() >= 3 && area(p) > 1e-3)
        .map(|p| (aabb_of(&p), p))
        .collect();
    // Large pieces first: the small ones of curves then mostly vanish below them
    polys.sort_by(|a, b| area(&b.1).total_cmp(&area(&a.1)));
    const CELL: f64 = 120.0;
    let cells = |b: &Aabb| {
        let (x0, y0, x1, y1) = ((b.0 / CELL).floor() as i64, (b.1 / CELL).floor() as i64, (b.2 / CELL).floor() as i64, (b.3 / CELL).floor() as i64);
        (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
    };
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, (bb, _)) in polys.iter().enumerate() {
        for c in cells(bb) {
            grid.entry(c).or_default().push(i);
        }
    }
    let mut bed = TrackBed2D { parts: Vec::new(), outline: Vec::new() };
    for (i, (bb, poly)) in polys.iter().enumerate() {
        let mut near: Vec<usize> = cells(bb).filter_map(|c| grid.get(&c)).flatten().copied().filter(|&j| j != i).collect();
        near.sort_unstable();
        near.dedup();
        near.retain(|&j| {
            let o = &polys[j].0;
            bb.0 <= o.2 + 0.1 && o.0 <= bb.2 + 0.1 && bb.1 <= o.3 + 0.1 && o.1 <= bb.3 + 0.1
        });

        let mut parts = vec![poly.clone()];
        for &j in near.iter().filter(|&&j| j < i) {
            if parts.is_empty() {
                break;
            }
            let mut next = Vec::with_capacity(parts.len());
            for p in parts {
                subtract(p, &polys[j].1, &mut next);
            }
            parts = next;
        }
        bed.parts.extend(parts.into_iter().map(|p| (aabb_of(&p), p)));

        for (k, &a) in poly.iter().enumerate() {
            let b = poly[(k + 1) % poly.len()];
            let mut hidden: Vec<(f64, f64)> = near.iter().filter_map(|&j| hidden_range(a, b, &polys[j].1, j < i)).collect();
            hidden.sort_by(|x, y| x.0.total_cmp(&y.0));
            let len = (b.x - a.x).hypot(b.y - a.y);
            let mut t = 0.0;
            for (h0, h1) in hidden.into_iter().chain([(1.0, 1.0)]) {
                if (h0 - t) * len > 0.1 {
                    bed.outline.push([lerp(a, b, t), lerp(a, b, h0)]);
                }
                t = h1.max(t);
            }
        }
    }
    bed
}

/// Bed under all tracks in `indices` (the pieces of one layer).
pub(super) fn build_track_bed(
    layout: &Layout,
    catalogs: &[Catalog],
    geoms: &[CachedPieceGeom],
    ids: &HashMap<String, usize>,
    indices: &[usize],
) -> TrackBed2D {
    let mut polys = Vec::new();
    for &pi in indices {
        let (Some(piece), Some(geom)) = (layout.pieces.get(pi), geoms.get(pi)) else {
            continue;
        };
        match &geom.hit_shape {
            PieceHitShape::Circle { cx, cy, radius } => {
                let r = radius + TABLE_PAD_MM;
                polys.push(
                    (0..72)
                        .map(|k| (k as f64 * 5.0).to_radians())
                        .map(|a| Vec2 { x: cx + r * a.cos(), y: cy + r * a.sin() })
                        .collect(),
                );
            }
            PieceHitShape::OrientedRect { .. } => {
                let entry = find_entry(catalogs, &piece.catalog_id);
                let (x0, x1, y0, y1) = crate::turntables_3d::transfer_table_local_bounds(entry);
                let p = TABLE_PAD_MM;
                polys.push(convex_hull(
                    [(x0 - p, y0 - p), (x1 + p, y0 - p), (x1 + p, y1 + p), (x0 - p, y1 + p)]
                        .into_iter()
                        .map(|(x, y)| {
                            let r = rotate(Vec2 { x, y }, piece.transform.rotation);
                            Vec2 { x: piece.transform.x + r.x, y: piece.transform.y + r.y }
                        })
                        .collect(),
                ));
            }
            PieceHitShape::BranchesOnly if piece.connectors.len() >= 2 => {
                for br in geom.branches.iter().filter(|b| b.len() >= 2) {
                    branch_quads(layout, ids, piece, br, &mut polys);
                }
            }
            PieceHitShape::BranchesOnly => {}
        }
    }
    merge(polys)
}

pub(super) fn draw_track_bed(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera2D,
    bed: &TrackBed2D,
    fill: Color32,
    outline: Color32,
    view: Aabb,
) {
    let mut mesh = egui::Mesh::default();
    for (_, part) in bed.parts.iter().filter(|(bb, _)| aabb_intersects(*bb, view.0, view.1, view.2, view.3)) {
        let base = mesh.vertices.len() as u32;
        for p in part {
            mesh.colored_vertex(camera.world_to_screen(rect, p.x, p.y), fill);
        }
        for k in 1..part.len() as u32 - 1 {
            mesh.add_triangle(base, base + k, base + k + 1);
        }
    }
    if !mesh.is_empty() {
        painter.add(egui::Shape::mesh(mesh));
    }
    let stroke = Stroke::new((1.6_f32 * camera.zoom).clamp(1.0, 2.4), outline);
    for seg in &bed.outline {
        if aabb_intersects(aabb_of(seg), view.0, view.1, view.2, view.3) {
            painter.line_segment(seg.map(|p| camera.world_to_screen(rect, p.x, p.y)), stroke);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{builtin_catalogs, create_piece, local_connectors};
    use railbench_core::snapping::update_layout_connections;
    use railbench_core::types::Transform;

    /// Track of catalog pieces, each one attached to connector 1 of the previous one.
    fn chain(ids: &[&str]) -> (Layout, Vec<Catalog>) {
        let catalogs = builtin_catalogs();
        let mut layout = crate::make_empty_layout();
        let mut at = Transform { x: 0.0, y: 0.0, rotation: 0.0 };
        for (k, id) in ids.iter().enumerate() {
            let e = find_entry(&catalogs, id).unwrap();
            assert!(local_connectors(e)[0].x.abs() < 1e-9);
            let p = create_piece(format!("p{k}"), e, at, None);
            at = Transform { x: p.connectors[1].x, y: p.connectors[1].y, rotation: p.connectors[1].angle };
            layout.pieces.push(p);
        }
        update_layout_connections(&mut layout, 0.5, 1.0, 1.0);
        (layout, catalogs)
    }

    fn bed(layout: &Layout, catalogs: &[Catalog]) -> TrackBed2D {
        let mut cache = Canvas2DCache::default();
        cache.ensure_fresh(layout, catalogs, 1);
        let all: Vec<usize> = (0..layout.pieces.len()).collect();
        build_track_bed(layout, catalogs, &cache.pieces, &cache.piece_id_to_idx, &all)
    }

    fn total_area(b: &TrackBed2D) -> f64 {
        b.parts.iter().map(|(_, p)| area(p)).sum()
    }

    /// The contour must be closed: every end of a contour piece meets another one.
    fn assert_closed(b: &TrackBed2D) {
        let ends: Vec<Vec2> = b.outline.iter().flatten().copied().collect();
        for (i, p) in ends.iter().enumerate() {
            let near = ends.iter().enumerate().any(|(j, q)| j != i && (p.x - q.x).hypot(p.y - q.y) < 0.6);
            assert!(near, "contour open at {p:?}");
        }
    }

    #[test]
    fn curve_bed_follows_the_radius_and_joins_the_next_track() {
        // 83101 (166 mm), 2 x 83106 (R 353 / 30 deg), 83101
        let (layout, catalogs) = chain(&["83101", "83106", "83106", "83101"]);
        let b = bed(&layout, &catalogs);
        let length = 2.0 * 166.0 + 353.0 * 60f64.to_radians();
        assert!((total_area(&b) - length * 72.0).abs() < length * 72.0 * 0.002, "{} vs {}", total_area(&b), length * 72.0);
        assert_closed(&b);
        // no edge across the bed at the joints: the only cross edges are the two open ends
        let cross_edges = b.outline.iter().filter(|s| ((s[0].x - s[1].x).hypot(s[0].y - s[1].y) - 72.0).abs() < 0.1).count();
        assert_eq!(cross_edges, 2);
        // the contour of the curve has constant distance to the centre line
        let centre: (f64, f64) = (166.0, if layout.pieces[1].connectors[1].y > 0.0 { 353.0 } else { -353.0 });
        for p in b.outline.iter().flatten() {
            let a = (p.x - centre.0).atan2(centre.1.signum() * (centre.1 - p.y)).to_degrees();
            if a > 1.0 && a < 59.0 {
                let d = ((p.x - centre.0).hypot(p.y - centre.1) - 353.0).abs();
                assert!((d - 36.0).abs() < 0.3, "{d} at {a}");
            }
        }
    }

    #[test]
    fn open_ends_stay_at_a_right_angle_to_the_track() {
        let (layout, catalogs) = chain(&["83106"]);
        let b = bed(&layout, &catalogs);
        for c in &layout.pieces[0].connectors {
            let (s, co) = c.angle.to_radians().sin_cos();
            let found = b.outline.iter().any(|e| {
                e.iter().all(|p| ((p.x - c.x) * co + (p.y - c.y) * s).abs() < 0.01)
                    && ((e[0].x - e[1].x).hypot(e[0].y - e[1].y) - 72.0).abs() < 0.01
            });
            assert!(found, "end at {c:?}");
        }
    }

    #[test]
    fn overlapping_beds_are_merged_once() {
        // turnout: both branches share the bed, no part may be covered twice
        let (layout, catalogs) = chain(&["83322", "83101"]);
        let b = bed(&layout, &catalogs);
        assert_closed(&b);
        let inside = |q: Vec2| b.parts.iter().filter(|(_, p)| (0..p.len()).all(|i| cross(p[i], p[(i + 1) % p.len()], q) > 1e-6)).count();
        let mut covered = 0;
        for i in 0..60 {
            for k in 0..40 {
                let n = inside(Vec2 { x: -20.0 + i as f64 * 5.37, y: -90.0 + k as f64 * 4.13 });
                assert!(n <= 1);
                covered += n;
            }
        }
        assert!((covered as f64 * 5.37 * 4.13 - total_area(&b)).abs() < 0.03 * total_area(&b));
        // two tracks 43 mm apart (beds are 72 mm wide) form one board of 115 mm
        let (mut layout, catalogs) = chain(&["83101"]);
        let e = find_entry(&catalogs, "83101").unwrap();
        layout.pieces.push(create_piece("q".into(), e, Transform { x: 0.0, y: 43.0, rotation: 0.0 }, None));
        let b = bed(&layout, &catalogs);
        assert!((total_area(&b) - 166.0 * 115.0).abs() < 1.0);
        assert_closed(&b);
    }
}
