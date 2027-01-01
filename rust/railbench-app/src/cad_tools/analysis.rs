use super::fan_zone::{Route, TrackGraph};
use super::*;

// ============================================================================
//  3. NEM 102 / 103 / 112 CLEARANCE & COLLISION CHECKER
//
//  Track over track: clear height above the lower rail top vs. NEM 102 (HL4 / HL5).
//  Track beside track: centre distance vs. NEM 112 (straight / curve, car group A).
//  Tracks still diverging from a common turnout / crossing are exempt (see fan_zone.rs).
//  3D objects vs. track: box of the model vs. NEM 102 profile widened by NEM 103.
// ============================================================================

struct SampledPieceGeom {
    id: String,
    gauge: f64,
    has_catenary: bool,
    /// Curve radius of each branch (`None` = straight), e.g. 83363: main R 631, branch R 310.
    branch_radii: Vec<Option<f64>>,
    /// Construction height below this track (bridge girder or layer plate), in mm.
    construction_below: f64,
    /// Longest car group allowed on this track (NEM 103 / 112), default A.
    car_group: CarGroup,
    connected_to: HashSet<String>,
    /// Branches of `(x, y, world_elev_mm)`
    branches: Vec<Vec<(f64, f64, f64)>>,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

pub(super) fn seg_seg_closest_points(
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    cx: f64,
    cy: f64,
    dx: f64,
    dy: f64,
) -> (f64, f64, f64, Vec2) {
    // Parametric closest distance squared between segments AB and CD, returning (dist, s, t, mid)
    let ux = bx - ax;
    let uy = by - ay;
    let vx = dx - cx;
    let vy = dy - cy;
    let wx = ax - cx;
    let wy = ay - cy;

    let a = ux * ux + uy * uy;
    let b = ux * vx + uy * vy;
    let c = vx * vx + vy * vy;
    let d = ux * wx + uy * wy;
    let e = vx * wx + vy * wy;
    let denom = a * c - b * b;

    let (mut s_n, mut s_d);
    let (mut t_n, mut t_d);

    if denom < 1e-8 {
        s_n = 0.0;
        s_d = 1.0;
        t_n = e;
        t_d = c;
    } else {
        s_n = b * e - c * d;
        s_d = denom;
        t_n = a * e - b * d;
        // Non-parallel case: t shares the denominator with s; when s is clamped to an end of AB,
        // t is re-solved for that end point with denominator c. (Before, t always used `c`,
        // which misplaced the closest point of crossing segments and reported a distance > 0.)
        t_d = denom;
        if s_n < 0.0 {
            s_n = 0.0;
            t_n = e;
            t_d = c;
        } else if s_n > s_d {
            s_n = s_d;
            t_n = e + b;
            t_d = c;
        }
    }

    if t_n < 0.0 {
        t_n = 0.0;
        if -d < 0.0 {
            s_n = 0.0;
        } else if -d > a {
            s_n = s_d;
        } else {
            s_n = -d;
            s_d = a;
        }
    } else if t_n > t_d {
        t_n = t_d;
        if (-d + b) < 0.0 {
            s_n = 0.0;
        } else if (-d + b) > a {
            s_n = s_d;
        } else {
            s_n = -d + b;
            s_d = a;
        }
    }

    let sc = if s_d.abs() < 1e-8 { 0.0 } else { (s_n / s_d).clamp(0.0, 1.0) };
    let tc = if t_d.abs() < 1e-8 { 0.0 } else { (t_n / t_d).clamp(0.0, 1.0) };
    let px = ax + sc * ux;
    let py = ay + sc * uy;
    let qx = cx + tc * vx;
    let qy = cy + tc * vy;
    let dist = (px - qx).hypot(py - qy);
    (
        dist,
        sc,
        tc,
        Vec2 {
            x: (px + qx) * 0.5,
            y: (py + qy) * 0.5,
        },
    )
}

/// A shortfall below this many millimetres counts as passed (required - actual < 0.5 mm).
const NEM_TOLERANCE_MM: f64 = 0.5;

/// True when the actual value misses the required one by more than the tolerance allows.
fn violates(actual: f64, required: f64) -> bool {
    required - actual >= NEM_TOLERANCE_MM - 1e-9
}

/// Curve radius of one branch of a piece, `None` when that branch is straight.
fn branch_radius(p: &TrackPiece, entry: Option<&CatalogEntry>, idx: usize, count: usize, pts: &[Vec2]) -> Option<f64> {
    let nominal = p.custom_radius.or_else(|| entry.and_then(|e| e.radius.or(e.branch_radius)));
    let radius = if count < 2 {
        nominal
    } else {
        // turnouts, crossings: straight branches have no radius
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let len = (b.x - a.x).hypot(b.y - a.y).max(1e-9);
        let straight = pts.iter().all(|q| ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)).abs() / len < 0.2);
        match entry {
            _ if straight => None,
            Some(e) if e.radius.is_some() && e.kind.contains("turnout") => {
                let (main, branch) = crate::catalog::curved_turnout_radii(e);
                Some(if idx == 0 { main } else { branch })
            }
            Some(e) => e.branch_radius.or(nominal),
            None => nominal,
        }
    };
    radius.map(f64::abs).filter(|r| *r > 1.0)
}

/// One message per conflict: two tracks running too close side by side are reported once, at
/// their worst point, no matter how many pieces (or branches of a turnout) are involved.
fn merge_track_conflicts(
    geoms: &[SampledPieceGeom],
    conflicts: Vec<(usize, usize, ClearanceViolation)>,
) -> Vec<ClearanceViolation> {
    let index: HashMap<&str, usize> = geoms.iter().enumerate().map(|(i, g)| (g.id.as_str(), i)).collect();
    let neighbours = |i: usize| geoms[i].connected_to.iter().filter_map(|id| index.get(id.as_str()).copied());
    let mut by_pair: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (k, (i, j, _)) in conflicts.iter().enumerate() {
        by_pair.entry((*i, *j)).or_default().push(k);
    }
    // Conflicts of the same or adjoining pieces. Pieces that only share a neighbour (the two legs
    // of a turnout) belong together when the conflicts are at the same spot.
    let related = |k: usize| -> Vec<usize> {
        let (i, j, v) = &conflicts[k];
        let reach = |p: usize| {
            let mut near: HashMap<usize, bool> = HashMap::new(); // piece -> directly adjoining
            for n in neighbours(p) {
                for m in neighbours(n) {
                    near.entry(m).or_insert(false);
                }
            }
            near.extend(neighbours(p).map(|n| (n, true)));
            near.insert(p, true);
            near
        };
        let (near_i, near_j) = (reach(*i), reach(*j));
        let mut out = Vec::new();
        for (&p, &p_direct) in &near_i {
            for (&q, &q_direct) in &near_j {
                for &other in by_pair.get(&(p.min(q), p.max(q))).into_iter().flatten() {
                    let o = &conflicts[other].2;
                    let same_spot = (o.pos.x - v.pos.x).hypot(o.pos.y - v.pos.y) < 2.0 * o.required_mm.max(v.required_mm);
                    if other != k && ((p_direct && q_direct) || same_spot) {
                        out.push(other);
                    }
                }
            }
        }
        out
    };

    // Where one track crosses over another too low, only the height counts: the tracks are
    // necessarily close to each other around that point.
    let dropped: Vec<bool> = (0..conflicts.len())
        .map(|k| {
            let (i, _, v) = &conflicts[k];
            v.kind == ClearanceKind::HorizontalCurve
                && related(k).iter().any(|&o| {
                    let o = &conflicts[o].2;
                    o.kind == ClearanceKind::VerticalHeadroom
                        && (o.pos.x - v.pos.x).hypot(o.pos.y - v.pos.y) < 12.0 * geoms[*i].gauge
                })
        })
        .collect();

    let shortfall = |k: usize| conflicts[k].2.required_mm - conflicts[k].2.actual_mm;
    let mut seen = dropped;
    let mut keep = vec![false; conflicts.len()];
    for start in 0..conflicts.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let (mut stack, mut worst) = (vec![start], start);
        while let Some(k) = stack.pop() {
            if shortfall(k) > shortfall(worst) + 1e-6 || (shortfall(k) > shortfall(worst) - 1e-6 && k < worst) {
                worst = k;
            }
            for o in related(k) {
                if !seen[o] && conflicts[o].2.kind == conflicts[k].2.kind {
                    seen[o] = true;
                    stack.push(o);
                }
            }
        }
        keep[worst] = true;
    }
    conflicts.into_iter().zip(keep).filter(|(_, k)| *k).map(|((_, _, v), _)| v).collect()
}

pub fn check_nem_clearances(layout: &Layout, catalogs: &[Catalog]) -> Vec<ClearanceViolation> {
    let layers = layer_height_map(layout);
    // Per layer: (plate thickness, plate follows the track ("tight" trackbed)) for layers that
    // carry plates (table / trackbed / custom plates)
    let layer_plates: HashMap<&str, (f64, bool)> = layout
        .layers
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter(|l| {
            l.wood_plate_mode.as_deref().is_some_and(|m| m != "none")
                || l.plates.as_ref().is_some_and(|p| !p.is_empty())
        })
        .map(|l| {
            (
                l.id.as_str(),
                (l.wood_plate_thickness_mm.unwrap_or(12.0), l.wood_plate_mode.as_deref() == Some("tight")),
            )
        })
        .collect();
    let mut geoms: Vec<SampledPieceGeom> = Vec::with_capacity(layout.pieces.len());

    for p in &layout.pieces {
        if is_road_id(catalogs, &p.catalog_id) {
            continue;
        }
        let lid = p.layer_id.as_deref().unwrap_or("layer-1");
        let (lh, visible) = layers.get(lid).copied().unwrap_or((0.0, true));
        if !visible {
            continue;
        }
        let entry = find_entry(catalogs, &p.catalog_id);
        let gauge = entry.and_then(|e| e.gauge).unwrap_or(16.5);
        let e0 = lh + p.elevation.map(|e| e.start).unwrap_or(0.0);
        let e1 = lh + p.elevation.map(|e| e.end).unwrap_or(e0 - lh);

        let raw_branches = sample_track_branches_world(p, entry);
        let mut branches = Vec::with_capacity(raw_branches.len());
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);

        let br_count = raw_branches.len();
        let mut branch_radii = Vec::with_capacity(br_count);
        for (br_idx, br) in raw_branches.into_iter().enumerate() {
            if br.len() < 2 {
                continue;
            }
            let n = (br.len() - 1).max(1) as f64;
            let mut pts = Vec::with_capacity(br.len());
            for (k, pt) in br.iter().enumerate() {
                min_x = min_x.min(pt.x);
                max_x = max_x.max(pt.x);
                min_y = min_y.min(pt.y);
                max_y = max_y.max(pt.y);
                let t = k as f64 / n;
                pts.push((pt.x, pt.y, e0 + (e1 - e0) * t));
            }
            branch_radii.push(branch_radius(p, entry, br_idx, br_count, &br));
            branches.push(pts);
        }
        if !min_x.is_finite() {
            continue;
        }

        let mut connected_to = HashSet::new();
        for c in &p.connectors {
            if let Some(ref ct) = c.connected_to {
                connected_to.insert(ct.piece_id.clone());
            }
        }

        // What sits below this track when it passes over another one: the bridge girder
        // (bridges_3d: stringers reach ~15 mm below the track base in H0) or the layer plate.
        // A table/layer plate lies at layer height, so it is only under the track when the
        // track sits on it (no own elevation); a trackbed ("tight") follows the track.
        let raised = p.elevation.map_or(0.0, |e| e.start.max(e.end)) > 1.0;
        let construction_below = if p.has_bridge == Some(true) {
            BRIDGE_GIRDER_DEPTH_H0 * (gauge / 16.5).clamp(0.45, 2.5)
        } else {
            match layer_plates.get(lid) {
                Some(&(thick, follows_track)) if follows_track || !raised => thick,
                _ => 0.0,
            }
        };

        geoms.push(SampledPieceGeom {
            id: p.id.clone(),
            gauge,
            has_catenary: p.has_catenary == Some(true),
            branch_radii,
            construction_below,
            car_group: CarGroup::of_piece(p),
            connected_to,
            branches,
            min_x,
            max_x,
            min_y,
            max_y,
        });
    }

    // (index of piece a, index of piece b, conflict)
    let mut track_conflicts: Vec<(usize, usize, ClearanceViolation)> = Vec::new();
    let transfer_tables: HashSet<&str> = layout
        .pieces
        .iter()
        .filter(|p| find_entry(catalogs, &p.catalog_id).is_some_and(|e| e.kind == "transfer-table"))
        .map(|p| p.id.as_str())
        .collect();
    // Only needed once two tracks come too close to each other
    let graph: std::cell::OnceCell<TrackGraph> = std::cell::OnceCell::new();

    for i in 0..geoms.len() {
        for j in (i + 1)..geoms.len() {
            let a = &geoms[i];
            let b = &geoms[j];
            if a.connected_to.contains(&b.id) || b.connected_to.contains(&a.id) {
                continue;
            }
            // The outlets of a transfer table are parallel by design. All other neighbours of a
            // common piece (turnout, crossing, turntable) are judged by their fan zone below.
            if a.connected_to.iter().any(|n| transfer_tables.contains(n.as_str()) && b.connected_to.contains(n)) {
                continue;
            }

            // NEM 112 minimum centre distance: straight value, or the curve table for the smaller
            // ("inner") radius when at least one of the two branches is curved. Every branch of a
            // turnout counts with its own radius; where they overlap both are checked.
            let gauge = a.gauge.max(b.gauge);
            // both tracks must take the longer cars of either of them
            let group = a.car_group.max(b.car_group);
            let required = |ra: Option<f64>, rb: Option<f64>| {
                let inner = match (ra, rb) {
                    (Some(ra), Some(rb)) => Some(ra.min(rb)),
                    (r, None) | (None, r) => r,
                };
                (inner.map_or_else(|| nem112_straight(gauge), |r| nem112_curve(gauge, r, group)), inner.is_some())
            };
            let max_req_h = a
                .branch_radii
                .iter()
                .flat_map(|ra| b.branch_radii.iter().map(|rb| required(*ra, *rb).0))
                .fold(0.0, f64::max);
            let prof = nem102_profile_for_gauge(gauge);

            if a.max_x + max_req_h < b.min_x
                || b.max_x + max_req_h < a.min_x
                || a.max_y + max_req_h < b.min_y
                || b.max_y + max_req_h < a.min_y
            {
                continue;
            }

            // Vertical: (actual clear height, required, position)
            let mut worst_v: Option<(f64, f64, Vec2)> = None;
            // Horizontal: (distance, required, position, in a curve), largest shortfall
            let mut worst_h: Option<(f64, f64, Vec2, bool)> = None;
            // Track connections between the two pieces, for the fan zone behind turnouts
            let routes: std::cell::OnceCell<Vec<Route>> = std::cell::OnceCell::new();
            let in_fan_zone = |pa: Vec2, pb: Vec2| {
                routes
                    .get_or_init(|| graph.get_or_init(|| TrackGraph::build(layout, catalogs)).routes(&a.id, &b.id, gauge))
                    .iter()
                    .any(|r| r.diverges_to(pa, pb, gauge))
            };

            for (br_a, ra) in a.branches.iter().zip(&a.branch_radii) {
                for sa in br_a.windows(2) {
                    for (br_b, rb) in b.branches.iter().zip(&b.branch_radii) {
                        let (req_h, curved) = required(*ra, *rb);
                        for sb in br_b.windows(2) {
                            let (dist2d, sc, tc, mid) = seg_seg_closest_points(
                                sa[0].0, sa[0].1, sa[1].0, sa[1].1, sb[0].0, sb[0].1, sb[1].0,
                                sb[1].1,
                            );
                            if dist2d > req_h {
                                continue;
                            }
                            let ea = sa[0].2 + (sa[1].2 - sa[0].2) * sc;
                            let eb = sb[0].2 + (sb[1].2 - sb[0].2) * tc;
                            let dz = (ea - eb).abs();
                            let pa = Vec2 { x: sa[0].0 + (sa[1].0 - sa[0].0) * sc, y: sa[0].1 + (sa[1].1 - sa[0].1) * sc };
                            let pb = Vec2 { x: sb[0].0 + (sb[1].0 - sb[0].0) * tc, y: sb[0].1 + (sb[1].1 - sb[0].1) * tc };
                            let (lower, upper) = if ea <= eb { (a, b) } else { (b, a) };
                            // NEM 102: clear height from the lower rail top to the underside of the
                            // structure carrying the upper track; HL5 + catenary construction height
                            // (NEM 102 footnote 5) when the lower track has catenary.
                            let req_v = if lower.has_catenary {
                                prof.hl5 + CATENARY_CONSTRUCTION_H0 * (gauge / 16.5)
                            } else {
                                prof.hl4
                            };
                            let clear = dz - crate::vehicle_sim::RAIL_TOP_Y_MM - upper.construction_below;

                            if dist2d < (a.gauge + b.gauge) * 0.55 {
                                if dz >= 1.5
                                    && violates(clear, req_v)
                                    && worst_v.is_none_or(|(cur, _, _)| clear < cur)
                                    && !in_fan_zone(pa, pb)
                                {
                                    worst_v = Some((clear, req_v, mid));
                                }
                            } else if dz < (req_v + crate::vehicle_sim::RAIL_TOP_Y_MM) * 0.65
                                && violates(dist2d, req_h)
                                && worst_h.is_none_or(|(d, r, _, _)| req_h - dist2d > r - d)
                                && !in_fan_zone(pa, pb)
                            {
                                worst_h = Some((dist2d, req_h, mid, curved));
                            }
                        }
                    }
                }
            }

            if let Some((actual_v, req_v, pos)) = worst_v {
                track_conflicts.push((
                    i,
                    j,
                    ClearanceViolation {
                        kind: ClearanceKind::VerticalHeadroom,
                        pos,
                        piece_a: a.id.clone(),
                        piece_b: b.id.clone(),
                        actual_mm: actual_v,
                        required_mm: req_v,
                        label: format!("NEM 102: Höhe {}", fmt_lt(actual_v.max(0.0), req_v)),
                    },
                ));
            }
            if let Some((actual_h, req_h_v, pos, curved)) = worst_h {
                track_conflicts.push((
                    i,
                    j,
                    ClearanceViolation {
                        kind: ClearanceKind::HorizontalCurve,
                        pos,
                        piece_a: a.id.clone(),
                        piece_b: b.id.clone(),
                        actual_mm: actual_h,
                        required_mm: req_h_v,
                        label: if curved {
                            format!("NEM 112 ({}): {}", group.letter(), fmt_lt(actual_h, req_h_v))
                        } else {
                            format!("NEM 112: {}", fmt_lt(actual_h, req_h_v))
                        },
                    },
                ));
            }
        }
    }

    let mut out = merge_track_conflicts(&geoms, track_conflicts);
    check_object_clearances(layout, &geoms, &mut out);
    out.sort_by(|a, b| a.piece_a.cmp(&b.piece_a).then(a.piece_b.cmp(&b.piece_b)));
    out
}

// ----------------------------------------------------------------------------
//  NEM 102 clearance profile vs. 3D objects (checked against the model's box)
// ----------------------------------------------------------------------------
//
// Values from NEM 102 (Ausgabe 2017, "Umgrenzung des lichten Raumes bei gerader Gleisführung")
// and NEM 103 (Ausgabe 2016, "... bei Gleisführung im Bogen"). All heights are measured from
// the rail top (SO). Profile around the track centre (half widths = B/2):
//
//   SO .. HL1          BL3 / 2       lower part (platform edges, ramps)
//   HL1 .. HL3         BL1 / 2
//   HL3 .. HL4         BL1/2 tapering linearly to BL2/2          (top without catenary = HL4)
//   with catenary:     at least BL4/2 from HL3 up to HL5         (NEM 102 footnote 5)
//
// In curves the profile widens by E (NEM 103) on both sides, except for the pantograph area
// (above HL4).

/// Bogie-car group of NEM 103 / NEM 112 (A: up to 20.0 m body, B: up to 24.2 m, C: up to 27.2 m).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CarGroup {
    A,
    B,
    C,
}

impl CarGroup {
    /// Default when a track has no explicit group.
    pub const DEFAULT: CarGroup = CarGroup::A;
    pub const ALL: [CarGroup; 3] = [CarGroup::A, CarGroup::B, CarGroup::C];

    pub fn of_piece(p: &TrackPiece) -> CarGroup {
        match p.car_group.as_deref() {
            Some("A") => CarGroup::A,
            Some("B") => CarGroup::B,
            Some("C") => CarGroup::C,
            _ => CarGroup::DEFAULT,
        }
    }

    pub fn letter(self) -> &'static str {
        match self {
            CarGroup::A => "A",
            CarGroup::B => "B",
            CarGroup::C => "C",
        }
    }

    /// Value to store on a piece (`None` for the default group, keeps files small).
    pub fn to_piece_value(self) -> Option<String> {
        (self != CarGroup::DEFAULT).then(|| self.letter().to_string())
    }

    fn idx(self) -> usize {
        self as usize
    }

    /// Longest car body in this group as a model length for the track gauge (NEM 103 table:
    /// A 20.0 m, B 24.2 m, C 27.2 m prototype).
    pub fn max_model_length_mm(self, gauge: f64) -> f64 {
        const LEN: [[f64; 8]; 3] = [
            [91.0, 125.0, 167.0, 230.0, 313.0, 460.0, 625.0, 889.0],
            [110.0, 151.0, 202.0, 278.0, 378.0, 556.0, 756.0, 1076.0],
            [124.0, 170.0, 227.0, 313.0, 425.0, 625.0, 850.0, 1209.0],
        ];
        LEN[self.idx()][nem_row_for_gauge(gauge)]
    }
}

/// Depth of the bridge girders below the track base in H0 (bridges_3d: stringers end at ~14.7 mm).
const BRIDGE_GIRDER_DEPTH_H0: f64 = 15.0;
/// Construction height of the catenary above the contact wire in H0 (the app's catenary:
/// contact wire 72 mm, messenger 85 mm above the track base). NEM 102 footnote 5 adds it to HL5.
const CATENARY_CONSTRUCTION_H0: f64 = 13.0;

/// NEM 112 (Ausgabe 2016) straight track centre distance "auf freier Strecke", per NEM 102 row
/// (Z, N, TT, H0, S, 0, I, II). ("In Bahnhöfen" would be 21/28/38/52/71/103/141/200.)
const NEM112_STRAIGHT: [f64; 8] = [19.0, 25.0, 34.0, 46.0, 63.0, 89.0, 125.0, 178.0];

/// NEM 112 straight-track centre distance (free line) for a gauge.
pub(super) fn nem112_straight(gauge: f64) -> f64 {
    NEM112_STRAIGHT[nem_row_for_gauge(gauge)]
}

/// NEM 112 curve centre distance for the inner radius and car group, linearly interpolated
/// (extrapolated below the table) and never below the straight value.
pub(super) fn nem112_curve(gauge: f64, inner_radius: f64, group: CarGroup) -> f64 {
    let row = nem_row_for_gauge(gauge);
    interpolate_radius_table(&NEM112_CURVE[group.idx()][row], inner_radius)
        .unwrap_or(NEM112_STRAIGHT[row])
        .max(NEM112_STRAIGHT[row])
}

/// Linear interpolation over `NEM103_RADII` for a table row (`None` cells skipped).
fn interpolate_radius_table(row: &[Option<u8>; 26], radius: f64) -> Option<f64> {
    let pts: Vec<(f64, f64)> = NEM103_RADII
        .iter()
        .zip(row.iter())
        .filter_map(|(&r, e)| e.map(|e| (r, e as f64)))
        .collect();
    let (&first, &last) = (pts.first()?, pts.last()?);
    if radius <= first.0 {
        // Below the table (radius under the NEM 111 minimum for this group): continue the
        // trend of the first two table values instead of under-estimating with the first one.
        return Some(match pts.get(1) {
            Some(&(r1, v1)) if r1 > first.0 => first.1 + (first.1 - v1) * (first.0 - radius) / (r1 - first.0),
            _ => first.1,
        });
    }
    if radius >= last.0 {
        return Some(last.1);
    }
    for w in pts.windows(2) {
        let ((r0, v0), (r1, v1)) = (w[0], w[1]);
        if radius <= r1 {
            return Some(v0 + (v1 - v0) * (radius - r0) / (r1 - r0));
        }
    }
    Some(last.1)
}

/// One row of the NEM 102 table (mm).
#[derive(Debug, Clone, Copy)]
pub(super) struct Nem102Profile {
    #[allow(dead_code)]
    pub name: &'static str,
    pub gauge: f64,
    pub bl1: f64,
    pub bl2: f64,
    pub bl3: f64,
    pub hl1: f64,
    pub hl3: f64,
    pub hl4: f64,
    pub bl4: f64,
    pub hl5: f64,
}

/// NEM 102 Maßtabelle (BL5, and HL2 = goods-ramp tracks only, are not used).
const NEM102: [Nem102Profile; 8] = [
    Nem102Profile { name: "Z", gauge: 6.5, bl1: 20.0, bl2: 14.0, bl3: 18.0, hl1: 4.5, hl3: 18.0, hl4: 24.0, bl4: 16.0, hl5: 27.0 },
    Nem102Profile { name: "N", gauge: 9.0, bl1: 27.0, bl2: 18.0, bl3: 25.0, hl1: 6.0, hl3: 25.0, hl4: 33.0, bl4: 22.0, hl5: 37.0 },
    Nem102Profile { name: "TT", gauge: 12.0, bl1: 36.0, bl2: 24.0, bl3: 32.0, hl1: 8.0, hl3: 33.0, hl4: 43.0, bl4: 28.0, hl5: 48.0 },
    Nem102Profile { name: "H0", gauge: 16.5, bl1: 48.0, bl2: 32.0, bl3: 42.0, hl1: 11.0, hl3: 45.0, hl4: 59.0, bl4: 38.0, hl5: 65.0 },
    Nem102Profile { name: "S", gauge: 22.5, bl1: 66.0, bl2: 44.0, bl3: 57.0, hl1: 15.0, hl3: 60.0, hl4: 78.0, bl4: 50.0, hl5: 87.0 },
    Nem102Profile { name: "0", gauge: 32.0, bl1: 94.0, bl2: 63.0, bl3: 82.0, hl1: 21.0, hl3: 85.0, hl4: 109.0, bl4: 68.0, hl5: 120.0 },
    Nem102Profile { name: "I", gauge: 45.0, bl1: 130.0, bl2: 87.0, bl3: 114.0, hl1: 30.0, hl3: 118.0, hl4: 150.0, bl4: 93.0, hl5: 165.0 },
    Nem102Profile { name: "II", gauge: 64.0, bl1: 184.0, bl2: 124.0, bl3: 154.0, hl1: 43.0, hl3: 168.0, hl4: 214.0, bl4: 140.0, hl5: 235.0 },
];

/// NEM 103 radii (mm) of the E table.
const NEM103_RADII: [f64; 26] = [
    175.0, 200.0, 225.0, 250.0, 275.0, 300.0, 325.0, 350.0, 400.0, 450.0, 500.0, 550.0, 600.0,
    700.0, 800.0, 900.0, 1000.0, 1200.0, 1400.0, 1600.0, 1800.0, 2000.0, 2500.0, 3000.0, 3500.0, 4000.0,
];

/// NEM 103 (Ausgabe 2016) widening E in mm per car group, scale and curve radius.
/// Index: [car group A/B/C][scale Z..II][radius as in `NEM103_RADII`]; `None` = no value.
const NEM103_E: [[[Option<u8>; 26]; 8]; 3] = {
    const N: Option<u8> = None;
    const fn s(v: u8) -> Option<u8> {
        Some(v)
    }
    [
        // Wagengruppe A
        [
            // Z
            [s(2), s(2), s(2), s(1), s(1), s(1), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // N
            [s(4), s(4), s(3), s(3), s(3), s(2), s(2), s(2), s(1), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // TT
            [N, N, N, s(6), s(5), s(5), s(4), s(4), s(3), s(3), s(2), s(2), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // H0
            [N, N, N, N, N, N, N, s(8), s(7), s(6), s(5), s(4), s(4), s(3), s(3), s(2), s(2), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // S
            [N, N, N, N, N, N, N, N, N, s(12), s(10), s(9), s(8), s(7), s(6), s(5), s(4), s(3), s(2), s(2), s(1), s(1), s(0), s(0), s(0), s(0)],
            // 0
            [N, N, N, N, N, N, N, N, N, N, N, N, s(19), s(16), s(14), s(12), s(10), s(8), s(7), s(6), s(5), s(4), s(3), s(2), s(1), s(0)],
            // I
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(23), s(20), s(16), s(13), s(11), s(9), s(7), s(5), s(3), s(2), s(1)],
            // II
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(37), s(31), s(26), s(23), s(20), s(15), s(11), s(9), s(6)],
        ],
        // Wagengruppe B
        [
            // Z
            [s(3), s(3), s(2), s(2), s(2), s(2), s(1), s(1), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // N
            [N, N, s(5), s(5), s(4), s(4), s(3), s(3), s(2), s(2), s(1), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // TT
            [N, N, N, N, N, s(7), s(6), s(6), s(5), s(4), s(4), s(3), s(3), s(2), s(2), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // H0
            [N, N, N, N, N, N, N, N, s(11), s(9), s(8), s(7), s(6), s(5), s(4), s(3), s(3), s(2), s(2), s(1), s(1), s(0), s(0), s(0), s(0), s(0)],
            // S
            [N, N, N, N, N, N, N, N, N, N, N, s(14), s(13), s(11), s(9), s(8), s(7), s(5), s(4), s(3), s(2), s(2), s(1), s(1), s(0), s(0)],
            // 0
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(22), s(19), s(17), s(14), s(11), s(9), s(8), s(7), s(5), s(3), s(2), s(1)],
            // I
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(31), s(25), s(21), s(18), s(15), s(13), s(10), s(7), s(5), s(4)],
            // II
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(41), s(36), s(32), s(24), s(19), s(16), s(13)],
        ],
        // Wagengruppe C
        [
            // Z
            [s(5), s(4), s(4), s(3), s(3), s(3), s(2), s(2), s(2), s(1), s(1), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // N
            [N, N, N, s(6), s(6), s(5), s(5), s(4), s(4), s(3), s(3), s(2), s(2), s(2), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0), s(0)],
            // TT
            [N, N, N, N, N, N, N, s(8), s(7), s(6), s(5), s(4), s(4), s(3), s(3), s(2), s(2), s(1), s(1), s(1), s(0), s(0), s(0), s(0), s(0), s(0)],
            // H0
            [N, N, N, N, N, N, N, N, N, s(12), s(11), s(10), s(9), s(7), s(6), s(5), s(4), s(3), s(2), s(2), s(1), s(1), s(0), s(0), s(0), s(0)],
            // S
            [N, N, N, N, N, N, N, N, N, N, N, N, s(17), s(15), s(13), s(11), s(9), s(7), s(6), s(5), s(4), s(3), s(2), s(1), s(1), s(0)],
            // 0
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(25), s(22), s(18), s(15), s(13), s(11), s(9), s(7), s(5), s(4), s(3)],
            // I
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(34), s(28), s(24), s(21), s(18), s(13), s(10), s(8), s(6)],
            // II
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(47), s(42), s(32), s(26), s(21), s(18)],
        ],
    ]
};

/// NEM 112 (Ausgabe 2016) minimum track centre distance in curves (mm) per car group, scale and radius of the inner curve.
/// Index: [car group A/B/C][scale Z..II][radius as in `NEM103_RADII`]; `None` = no value.
const NEM112_CURVE: [[[Option<u8>; 26]; 8]; 3] = {
    const N: Option<u8> = None;
    const fn s(v: u8) -> Option<u8> {
        Some(v)
    }
    [
        // Wagengruppe A
        [
            // Z
            [s(21), s(20), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19)],
            // N
            [s(31), s(30), s(29), s(28), s(27), s(27), s(26), s(26), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25)],
            // TT
            [N, N, N, N, s(39), s(38), s(37), s(36), s(35), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34)],
            // H0
            [N, N, N, N, N, N, N, s(55), s(53), s(51), s(50), s(49), s(48), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46)],
            // S
            [N, N, N, N, N, N, N, N, N, s(76), s(74), s(72), s(70), s(67), s(65), s(64), s(63), s(63), s(63), s(63), s(63), s(63), s(63), s(63), s(63), s(63)],
            // 0
            [N, N, N, N, N, N, N, N, N, N, N, N, s(116), s(110), s(106), s(103), s(100), s(96), s(93), s(91), s(89), s(89), s(89), s(89), s(89), s(89)],
            // I
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(154), s(149), s(142), s(136), s(132), s(129), s(126), s(125), s(125), s(125), s(125)],
            // II
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(218), s(208), s(201), s(195), s(190), s(181), s(178), s(178), s(178)],
        ],
        // Wagengruppe B
        [
            // Z
            [s(23), s(22), s(21), s(20), s(20), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19)],
            // N
            [N, N, s(32), s(31), s(30), s(29), s(28), s(28), s(27), s(26), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25)],
            // TT
            [N, N, N, N, N, s(42), s(41), s(40), s(38), s(37), s(36), s(35), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34)],
            // H0
            [N, N, N, N, N, N, N, N, s(59), s(57), s(55), s(53), s(52), s(50), s(48), s(47), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46)],
            // S
            [N, N, N, N, N, N, N, N, N, N, N, s(80), s(78), s(74), s(71), s(68), s(66), s(64), s(63), s(63), s(63), s(63), s(63), s(63), s(63), s(63)],
            // 0
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(119), s(114), s(110), s(104), s(99), s(96), s(93), s(91), s(89), s(89), s(89), s(89)],
            // I
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(166), s(155), s(147), s(141), s(137), s(133), s(126), s(125), s(125), s(125)],
            // II
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(225), s(216), s(208), s(195), s(185), s(178), s(178)],
        ],
        // Wagengruppe C
        [
            // Z
            [s(25), s(24), s(23), s(22), s(21), s(21), s(20), s(20), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19), s(19)],
            // N
            [N, N, N, s(40), s(32), s(31), s(30), s(29), s(28), s(27), s(26), s(26), s(26), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25), s(25)],
            // TT
            [N, N, N, N, N, N, N, s(43), s(41), s(40), s(38), s(37), s(36), s(35), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34), s(34)],
            // H0
            [N, N, N, N, N, N, N, N, N, s(61), s(59), s(57), s(55), s(52), s(50), s(48), s(47), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46), s(46)],
            // S
            [N, N, N, N, N, N, N, N, N, N, N, N, s(84), s(80), s(76), s(73), s(70), s(67), s(64), s(63), s(63), s(63), s(63), s(63), s(63), s(63)],
            // 0
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(123), s(118), s(111), s(105), s(101), s(98), s(95), s(90), s(89), s(89), s(89)],
            // I
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(169), s(159), s(151), s(145), s(140), s(132), s(126), s(125), s(125)],
            // II
            [N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, s(234), s(224), s(207), s(195), s(187), s(181)],
        ],
    ]
};

/// Index of the NEM 102/103 table row whose gauge is closest to `gauge`.
fn nem_row_for_gauge(gauge: f64) -> usize {
    (0..NEM102.len())
        .min_by(|&a, &b| (NEM102[a].gauge - gauge).abs().total_cmp(&(NEM102[b].gauge - gauge).abs()))
        .unwrap_or(3)
}

pub(super) fn nem102_profile_for_gauge(gauge: f64) -> Nem102Profile {
    NEM102[nem_row_for_gauge(gauge)]
}

/// NEM 103 widening E (mm) for a curve radius and car group, linearly interpolated between the
/// table radii (extrapolated below the first one), above 4000 mm the last value.
pub(super) fn nem103_widening(gauge: f64, radius: f64, group: CarGroup) -> f64 {
    interpolate_radius_table(&NEM103_E[group.idx()][nem_row_for_gauge(gauge)], radius).unwrap_or(0.0)
}

/// Allowed half width (mm from the track centre) at height `h` above the rail top, including the
/// NEM 103 curve widening `e`. Returns `None` above the profile.
pub(super) fn nem102_half_width_at(p: &Nem102Profile, catenary: bool, e: f64, h: f64) -> Option<f64> {
    if h < 0.0 {
        return None;
    }
    let top = if catenary { p.hl5 } else { p.hl4 };
    if h > top {
        return None;
    }
    let taper = |h: f64| -> f64 {
        if h <= p.hl3 {
            p.bl1 * 0.5
        } else if h <= p.hl4 {
            let t = (h - p.hl3) / (p.hl4 - p.hl3);
            (p.bl1 + (p.bl2 - p.bl1) * t) * 0.5
        } else {
            0.0
        }
    };
    let half = if h < p.hl1 {
        p.bl3 * 0.5 + e
    } else if !catenary || h <= p.hl3 {
        taper(h) + e
    } else if h <= p.hl4 {
        (taper(h) + e).max(p.bl4 * 0.5)
    } else {
        // pantograph / catenary area above HL4: not widened in curves (NEM 103)
        p.bl4 * 0.5
    };
    Some(half)
}

/// Largest allowed half width over the height range [h0, h1] above the rail top (the box blocks
/// the whole range, so the widest part of the profile in that range decides).
pub(super) fn nem102_max_half_width(p: &Nem102Profile, catenary: bool, e: f64, h0: f64, h1: f64) -> Option<f64> {
    let top = if catenary { p.hl5 } else { p.hl4 };
    let (lo, hi) = (h0.max(0.0), h1.min(top));
    if lo > hi {
        return None;
    }
    // The profile only changes at these heights; check them plus the range ends.
    let eps = 1e-6;
    [lo, hi, p.hl1, p.hl1 - eps, p.hl3, p.hl4]
        .into_iter()
        .filter(|&h| h >= lo && h <= hi)
        .filter_map(|h| nem102_half_width_at(p, catenary, e, h))
        .reduce(f64::max)
}

/// Models that are not checked against the clearance profile: terrain, vehicles standing on the
/// track, buffer stops (sit on the track end on purpose) and halls trains drive into (the box
/// is solid, the real building is hollow).
fn model_exempt_from_clearance(m: &railbench_core::types::Model3D) -> bool {
    if crate::terrain_tools::is_terrain_model(m) {
        return true;
    }
    matches!(
        m.builtin_id.as_deref(),
        Some(
            "buffer-stop"
                | "engine-shed"
                | "turntable-trainhall"
                | "loco-br243"
                | "loco-br96"
                | "loco-v60"
                | "wagon-passenger"
                | "wagon-freight"
                | "car-sedan"
                | "car-truck"
                | "car-bus"
        )
    )
}

/// Distance from segment p0-p1 to the axis-aligned rectangle [-hw,hw] x [-hd,hd] (0 when they
/// touch or intersect) and the segment parameter of the closest point.
pub(super) fn segment_rect_distance(p0: Vec2, p1: Vec2, hw: f64, hd: f64) -> (f64, f64) {
    let inside = |p: Vec2| p.x.abs() <= hw && p.y.abs() <= hd;
    let point_rect = |p: Vec2| -> f64 {
        let dx = (p.x.abs() - hw).max(0.0);
        let dy = (p.y.abs() - hd).max(0.0);
        dx.hypot(dy)
    };
    let (ux, uy) = (p1.x - p0.x, p1.y - p0.y);
    let len_sq = ux * ux + uy * uy;
    let project = |q: Vec2| -> f64 {
        if len_sq < 1e-12 {
            0.0
        } else {
            (((q.x - p0.x) * ux + (q.y - p0.y) * uy) / len_sq).clamp(0.0, 1.0)
        }
    };
    if inside(p0) {
        return (0.0, 0.0);
    }
    if inside(p1) {
        return (0.0, 1.0);
    }
    // Segment crossing the rectangle with both ends outside: clip it (Liang-Barsky); a
    // non-empty clipped interval means the track runs through the box.
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let mut crosses = true;
    for (pk, qk) in [(-ux, p0.x + hw), (ux, hw - p0.x), (-uy, p0.y + hd), (uy, hd - p0.y)] {
        if pk.abs() < 1e-12 {
            if qk < 0.0 {
                crosses = false;
                break;
            }
        } else {
            let r = qk / pk;
            if pk < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                crosses = false;
                break;
            }
        }
    }
    if crosses {
        return (0.0, (t0 + t1) * 0.5);
    }
    let corners = [
        Vec2 { x: -hw, y: -hd },
        Vec2 { x: hw, y: -hd },
        Vec2 { x: hw, y: hd },
        Vec2 { x: -hw, y: hd },
    ];
    let mut best = (point_rect(p0), 0.0);
    let d1 = point_rect(p1);
    if d1 < best.0 {
        best = (d1, 1.0);
    }
    for c in corners {
        let t = project(c);
        let q = Vec2 { x: p0.x + ux * t, y: p0.y + uy * t };
        let d = (q.x - c.x).hypot(q.y - c.y);
        if d < best.0 {
            best = (d, t);
        }
    }
    best
}

fn check_object_clearances(
    layout: &Layout,
    geoms: &[SampledPieceGeom],
    out: &mut Vec<ClearanceViolation>,
) {
    let Some(models) = layout.models.as_ref() else {
        return;
    };
    let layers = layer_height_map(layout);

    for m in models {
        if model_exempt_from_clearance(m) {
            continue;
        }
        let lid = m.layer_id.as_deref().unwrap_or("layer-1");
        let (lh, visible) = layers.get(lid).copied().unwrap_or((0.0, true));
        if !visible {
            continue;
        }
        let scale = m.scale.unwrap_or(1.0);
        let (hw, hd) = (m.width * scale * 0.5, m.depth * scale * 0.5);
        let z_bottom = lh + m.elevation.unwrap_or(0.0);
        let z_top = z_bottom + m.height * scale;
        let (cx, cy, rot) = (m.transform.x, m.transform.y, m.transform.rotation);
        let to_local = |x: f64, y: f64| rotate(Vec2 { x: x - cx, y: y - cy }, -rot);
        let reach = hw.hypot(hd);
        // Worst point of this model over all tracks: (shortfall, track id, actual, required, pos).
        // One conflict per object keeps the plan readable when it stands beside several pieces.
        let mut worst_overall: Option<(f64, String, f64, f64, Vec2, f64, CarGroup)> = None;

        for g in geoms {
            let prof = nem102_profile_for_gauge(g.gauge);
            // NEM 103 widening, for every branch with its own radius
            let widening = |r: Option<f64>| r.map_or(0.0, |r| nem103_widening(g.gauge, r, g.car_group));
            let max_e = g.branch_radii.iter().map(|r| widening(*r)).fold(0.0, f64::max);
            let catenary = g.has_catenary;
            let height = if catenary { prof.hl5 } else { prof.hl4 };
            // widest point of the profile = cheap pre-filter distance
            let half_w = (prof.bl1 * 0.5 + max_e).max(prof.bl4 * 0.5);

            // Cheap reject: model's bounding circle vs. the track's bounding box
            if cx + reach + half_w < g.min_x
                || cx - reach - half_w > g.max_x
                || cy + reach + half_w < g.min_y
                || cy - reach - half_w > g.max_y
            {
                continue;
            }

            // Worst point of this track/model pair: (shortfall, actual, required, world pos, widening)
            let mut worst: Option<(f64, f64, f64, Vec2, f64)> = None;
            for (br, radius) in g.branches.iter().zip(&g.branch_radii) {
                let e = widening(*radius);
                for seg in br.windows(2) {
                    let (a, b) = (seg[0], seg[1]);
                    let (dist, t) = segment_rect_distance(to_local(a.0, a.1), to_local(b.0, b.1), hw, hd);
                    if dist >= half_w {
                        continue;
                    }
                    // Heights in NEM 102 are measured from the rail top (SO)
                    let so = a.2 + (b.2 - a.2) * t + crate::vehicle_sim::RAIL_TOP_Y_MM;
                    // Object completely below the rail top (e.g. under a bridge) or above the profile
                    if z_top <= so + 0.5 || z_bottom >= so + height {
                        continue;
                    }
                    let Some(required) = nem102_max_half_width(&prof, catenary, e, z_bottom - so, z_top - so) else {
                        continue;
                    };
                    if !violates(dist, required) {
                        continue;
                    }
                    let shortfall = required - dist;
                    if worst.is_none_or(|(cur, ..)| shortfall > cur) {
                        let pos = Vec2 {
                            x: a.0 + (b.0 - a.0) * t,
                            y: a.1 + (b.1 - a.1) * t,
                        };
                        worst = Some((shortfall, dist, required, pos, e));
                    }
                }
            }

            if let Some((shortfall, actual, required, pos, e)) = worst {
                if worst_overall.as_ref().is_none_or(|(cur, ..)| shortfall > *cur) {
                    worst_overall = Some((shortfall, g.id.clone(), actual, required, pos, e, g.car_group));
                }
            }
        }

        if let Some((_, track_id, actual, required, pos, e, group)) = worst_overall {
            let name = short_model_name(&m.name);
            // "NEM 102/103 (C)" when the curve widening of NEM 103 is part of the requirement
            let norm = if e > 0.0 {
                format!("NEM 102/103 ({})", group.letter())
            } else {
                "NEM 102".to_string()
            };
            out.push(ClearanceViolation {
                kind: ClearanceKind::ObjectClearance,
                pos,
                piece_a: track_id,
                piece_b: m.id.clone(),
                actual_mm: actual,
                required_mm: required,
                label: format!("{norm}: {name} {}", fmt_lt(actual, required)),
            });
        }
    }
}

/// "actual<required mm" for conflict tags: whole millimetres, or one decimal when both would
/// round to the same number (e.g. "64.4<64.6mm" instead of "64<65mm").
fn fmt_lt(actual: f64, required: f64) -> String {
    if actual.round() >= required.round() {
        format!("{actual:.1}<{required:.1}mm")
    } else {
        format!("{actual:.0}<{required:.0}mm")
    }
}

/// Model name for the conflict tag: without a trailing "(...)" note, at most 20 characters.
fn short_model_name(name: &str) -> String {
    let base = name.split(" (").next().unwrap_or(name).trim();
    if base.chars().count() > 20 {
        let cut: String = base.chars().take(19).collect();
        format!("{}…", cut.trim_end())
    } else {
        base.to_string()
    }
}

pub fn draw_nem_clearance_overlay_2d(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera2D,
    violations: &[ClearanceViolation],
    is_de: bool,
) {
    if violations.is_empty() {
        return;
    }
    for v in violations {
        let sp = camera.world_to_screen(rect, v.pos.x, v.pos.y);
        if !rect.expand(48.0).contains(sp) {
            continue;
        }
        let col = match v.kind {
            ClearanceKind::VerticalHeadroom => Color32::from_rgb(239, 68, 68),
            ClearanceKind::HorizontalCurve => Color32::from_rgb(245, 158, 11),
            ClearanceKind::ObjectClearance => Color32::from_rgb(168, 85, 247),
        };
        let bg = Color32::from_rgba_unmultiplied(15, 23, 42, 230);
        painter.circle_stroke(sp, 14.0, Stroke::new(2.2_f32, col));
        painter.circle_filled(sp, 4.5, col);
        let tag_pos = Pos2::new(sp.x, sp.y - 22.0);
        // Tag grows with the text (object conflicts carry the model name)
        let text_w = painter
            .layout_no_wrap(v.label.clone(), FontId::proportional(9.5), Color32::WHITE)
            .size()
            .x;
        let tag_r = Rect::from_center_size(tag_pos, EguiVec2::new((text_w + 14.0).max(112.0), 17.0));
        painter.rect_filled(tag_r, 4.0, bg);
        painter.rect_stroke(tag_r, 4.0, Stroke::new(1.1_f32, col), egui::StrokeKind::Inside);
        painter.text(
            tag_pos,
            egui::Align2::CENTER_CENTER,
            &v.label,
            FontId::proportional(9.5),
            Color32::WHITE,
        );
    }

    let banner = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.min.y + 68.0),
        EguiVec2::new(360.0, 24.0),
    );
    painter.rect_filled(banner, 6.0, Color32::from_rgba_unmultiplied(120, 53, 15, 235));
    painter.rect_stroke(
        banner,
        6.0,
        Stroke::new(1.2_f32, Color32::from_rgb(251, 191, 36)),
        egui::StrokeKind::Inside,
    );
    let msg = if is_de {
        format!("Lichtraum / Gleisabstand NEM 102/103/112: {} Konflikt(e)", violations.len())
    } else {
        format!("NEM 102/103/112 Clearance: {} conflict(s)", violations.len())
    };
    painter.text(
        banner.center(),
        egui::Align2::CENTER_CENTER,
        msg,
        FontId::proportional(11.0),
        Color32::from_rgb(254, 243, 199),
    );
}

// ============================================================================
//  4. REACHABILITY HEATMAP (Arm-Reach Analysis)
// ============================================================================

fn point_in_polygon(pt: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let xi = poly[i].x;
        let yi = poly[i].y;
        let xj = poly[j].x;
        let yj = poly[j].y;
        let intersect = ((yi > pt.y) != (yj > pt.y))
            && (pt.x < (xj - xi) * (pt.y - yi) / ((yj - yi).abs().max(1e-9) * (yj - yi).signum()) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn min_dist_to_polygon_edges(pt: Vec2, poly: &[Vec2]) -> f64 {
    let n = poly.len();
    if n < 2 {
        return f64::INFINITY;
    }
    let mut best = f64::INFINITY;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let vx = b.x - a.x;
        let vy = b.y - a.y;
        let len_sq = vx * vx + vy * vy;
        let t = if len_sq < 1e-6 {
            0.0
        } else {
            (((pt.x - a.x) * vx + (pt.y - a.y) * vy) / len_sq).clamp(0.0, 1.0)
        };
        let dx = pt.x - (a.x + t * vx);
        let dy = pt.y - (a.y + t * vy);
        best = best.min(dx.hypot(dy));
    }
    best
}

#[cfg(test)]
pub fn compute_unreachable_area_pct(layout: &Layout, max_reach_mm: f64) -> f32 {
    let boards = get_baseboards_slice(layout);
    let mut total = 0usize;
    let mut unreachable = 0usize;
    let step = 65.0_f64;

    for b in boards {
        if !b.enabled {
            continue;
        }
        let poly = get_baseboard_polygon(&b);
        if poly.len() < 3 {
            continue;
        }
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &poly {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        let mut x = min_x + step * 0.5;
        while x < max_x {
            let mut y = min_y + step * 0.5;
            while y < max_y {
                let pt = Vec2 { x, y };
                if point_in_polygon(pt, &poly) {
                    total += 1;
                    if min_dist_to_polygon_edges(pt, &poly) > max_reach_mm {
                        unreachable += 1;
                    }
                }
                y += step;
            }
            x += step;
        }
    }
    if total == 0 {
        0.0
    } else {
        (unreachable as f32 / total as f32) * 100.0
    }
}

pub fn draw_reachability_heatmap_2d(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera2D,
    layout: &Layout,
    max_reach_mm: f64,
    is_de: bool,
) -> f32 {
    let boards = get_baseboards_slice(layout);
    let step = 65.0_f64;
    let mut total = 0usize;
    let mut unreachable = 0usize;

    for b in boards {
        if !b.enabled {
            continue;
        }
        let poly = get_baseboard_polygon(&b);
        if poly.len() < 3 {
            continue;
        }
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &poly {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        let mut x = min_x + step * 0.5;
        while x < max_x {
            let mut y = min_y + step * 0.5;
            while y < max_y {
                let pt = Vec2 { x, y };
                if point_in_polygon(pt, &poly) {
                    total += 1;
                    let d = min_dist_to_polygon_edges(pt, &poly);
                    if d > max_reach_mm {
                        unreachable += 1;
                    }
                    let col = if d <= max_reach_mm * 0.72 {
                        Color32::from_rgba_unmultiplied(34, 197, 94, 42)
                    } else if d <= max_reach_mm {
                        Color32::from_rgba_unmultiplied(245, 158, 11, 56)
                    } else {
                        Color32::from_rgba_unmultiplied(239, 68, 68, 78)
                    };
                    let p0 = camera.world_to_screen(rect, x - step * 0.5, y - step * 0.5);
                    let p1 = camera.world_to_screen(rect, x + step * 0.5, y + step * 0.5);
                    let cell_r = Rect::from_two_pos(p0, p1);
                    if cell_r.intersects(rect) {
                        painter.rect_filled(cell_r, 0.0, col);
                    }
                }
                y += step;
            }
            x += step;
        }
    }

    let pct = if total == 0 {
        0.0
    } else {
        (unreachable as f32 / total as f32) * 100.0
    };

    // Legend card bottom-left
    let leg_r = Rect::from_min_size(Pos2::new(rect.min.x + 18.0, rect.max.y - 44.0), EguiVec2::new(310.0, 26.0));
    painter.rect_filled(leg_r, 6.0, Color32::from_rgba_unmultiplied(15, 23, 42, 220));
    painter.rect_stroke(
        leg_r,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)),
        egui::StrokeKind::Inside,
    );
    let txt = if is_de {
        format!(
            "Greifweite <= {:.0} cm  |  {:.0}% nicht erreichbar",
            max_reach_mm / 10.0,
            pct
        )
    } else {
        format!(
            "Reachability <= {:.0} cm  |  {:.0}% out of reach",
            max_reach_mm / 10.0,
            pct
        )
    };
    painter.text(
        leg_r.center(),
        egui::Align2::CENTER_CENTER,
        txt,
        FontId::proportional(11.0),
        Color32::WHITE,
    );

    pct
}


#[cfg(test)]
mod seg_seg_tests {
    #[test]
    fn crossing_segments_have_zero_distance_at_the_crossing_point() {
        let cases = [
            ((-50.0, 0.0, 50.0, 0.0), (10.0, -5.0, 10.0, 5.0), 0.6, 0.5),
            ((0.0, 0.0, 188.0, 0.0), (94.0, -94.0, 94.0, 94.0), 0.5, 0.5),
            ((0.0, 0.0, 10.0, 10.0), (0.0, 10.0, 10.0, 0.0), 0.5, 0.5),
        ];
        for (a, b, s_exp, t_exp) in cases {
            let (d, s, t, _) = super::seg_seg_closest_points(a.0, a.1, a.2, a.3, b.0, b.1, b.2, b.3);
            assert!(d < 1e-9, "{a:?} x {b:?}: dist {d}");
            assert!((s - s_exp).abs() < 1e-9 && (t - t_exp).abs() < 1e-9, "s={s} t={t}");
        }
        // Non-crossing: parallel offset and skew segments keep their true distance
        let (d, _, _, _) = super::seg_seg_closest_points(0.0, 0.0, 10.0, 0.0, 0.0, 3.0, 10.0, 3.0);
        assert!((d - 3.0).abs() < 1e-9);
        let (d, _, _, _) = super::seg_seg_closest_points(0.0, 0.0, 10.0, 0.0, 12.0, -5.0, 12.0, 5.0);
        assert!((d - 2.0).abs() < 1e-9, "{d}");
    }
}
