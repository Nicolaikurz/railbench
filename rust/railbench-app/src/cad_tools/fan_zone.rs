use super::*;

// ============================================================================
//  Fan zones: tracks that diverge from a common turnout / crossing / turntable
//
//  Behind a turnout the two tracks necessarily start closer together than NEM 112 allows.
//  That is no conflict as long as they keep diverging. Whether a point still lies in this
//  zone is decided along the connected track (arc lengths), so the result does not depend on
//  how many pieces the same geometry is built from (1 x 83 mm = 2 x 41.5 mm).
//  Once the tracks run parallel, the zone ends and the normal check applies.
// ============================================================================

/// Longest arm from the fork, in track gauges: the flattest catalog turnouts (~4.75 deg)
/// need about 48 gauges to reach the NEM 112 distance.
const MAX_ARM_GAUGES: f64 = 50.0;
/// Longest gap (in gauges) between two points of one continuous track without a fork.
const MAX_THROUGH_GAUGES: f64 = 8.0;
/// Tracks count as diverging while their distance grows by at least this much per mm (~1.1 deg).
const MIN_OPENING_RATE: f64 = 0.02;
/// Length over which the opening is measured, in gauges.
const OPENING_WINDOW_GAUGES: f64 = 1.5;

struct NodePiece {
    branches: Vec<Vec<Vec2>>,
    /// Connector index at the start / end of each branch.
    ends: Vec<[Option<usize>; 2]>,
    /// Per connector: linked (piece, connector).
    links: Vec<Option<(usize, usize)>>,
    /// Points where one can change from branch `.0` to `.2` (arc length on each branch).
    forks: Vec<(usize, f64, usize, f64)>,
}

/// Connected track of the layout, for walking along it across piece boundaries.
pub(super) struct TrackGraph {
    index: HashMap<String, usize>,
    pieces: Vec<NodePiece>,
}

/// A walk along the track from piece A to piece B.
pub(super) struct Route {
    pts: Vec<Vec2>,
    arcs: Vec<f64>,
    /// Arc length of the fork where the walk reverses (`None` = one continuous track).
    fork: Option<f64>,
    /// Arc length where piece A ends / piece B begins.
    a_end: f64,
    b_start: f64,
    /// Walks with a fork: how far the tracks keep diverging on the A / B side (computed once).
    open_len: std::cell::OnceCell<(f64, f64)>,
}

struct Walk {
    pts: Vec<Vec2>,
    len: f64,
    fork: Option<f64>,
    a_end: f64,
}

fn dist(a: Vec2, b: Vec2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn arc_lengths(pts: &[Vec2]) -> Vec<f64> {
    let mut out = Vec::with_capacity(pts.len());
    let mut s = 0.0;
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            s += dist(pts[i - 1], *p);
        }
        out.push(s);
    }
    out
}

fn point_at(pts: &[Vec2], arcs: &[f64], s: f64) -> Vec2 {
    let i = arcs.partition_point(|&a| a < s).clamp(1, pts.len() - 1);
    let t = ((s - arcs[i - 1]) / (arcs[i] - arcs[i - 1]).max(1e-9)).clamp(0.0, 1.0);
    let (a, b) = (pts[i - 1], pts[i]);
    Vec2 { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }
}

/// Straight branches need only their end points.
fn simplify_straight(pts: Vec<Vec2>) -> Vec<Vec2> {
    let chord = [pts[0], pts[pts.len() - 1]];
    if pts.iter().all(|p| project(*p, &chord).0 < 0.01) {
        chord.to_vec()
    } else {
        pts
    }
}

/// Part of a polyline between two arc lengths (reversed when `from > to`).
fn slice(pts: &[Vec2], arcs: &[f64], from: f64, to: f64) -> Vec<Vec2> {
    let (lo, hi) = (from.min(to), from.max(to));
    let mut out = vec![point_at(pts, arcs, lo)];
    out.extend(pts.iter().zip(arcs).filter(|(_, &a)| a > lo + 1e-6 && a < hi - 1e-6).map(|(p, _)| *p));
    out.push(point_at(pts, arcs, hi));
    if from > to {
        out.reverse();
    }
    out
}

/// Nearest point on a polyline: (distance, arc length from its start).
fn project(p: Vec2, pts: &[Vec2]) -> (f64, f64) {
    let mut best = (f64::INFINITY, 0.0);
    let mut s = 0.0;
    for w in pts.windows(2) {
        let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 < 1e-12 { 0.0 } else { (((p.x - w[0].x) * dx + (p.y - w[0].y) * dy) / l2).clamp(0.0, 1.0) };
        let d = dist(p, Vec2 { x: w[0].x + dx * t, y: w[0].y + dy * t });
        let l = l2.sqrt();
        if d < best.0 {
            best = (d, s + l * t);
        }
        s += l;
    }
    best
}

/// Intersection of two polylines as arc lengths on both.
fn crossing_arcs(a: &[Vec2], b: &[Vec2]) -> Option<(f64, f64)> {
    let mut sa = 0.0;
    for u in a.windows(2) {
        let la = dist(u[0], u[1]);
        let mut sb = 0.0;
        for v in b.windows(2) {
            let lb = dist(v[0], v[1]);
            let (d, s, t, _) = super::analysis::seg_seg_closest_points(
                u[0].x, u[0].y, u[1].x, u[1].y, v[0].x, v[0].y, v[1].x, v[1].y,
            );
            if d < 0.1 {
                return Some((sa + la * s, sb + lb * t));
            }
            sb += lb;
        }
        sa += la;
    }
    None
}

impl TrackGraph {
    pub(super) fn build(layout: &Layout, catalogs: &[Catalog]) -> Self {
        let tracks: Vec<&TrackPiece> = layout.pieces.iter().filter(|p| !is_road_id(catalogs, &p.catalog_id)).collect();
        let index: HashMap<String, usize> = tracks.iter().enumerate().map(|(i, p)| (p.id.clone(), i)).collect();
        let pieces = tracks
            .iter()
            .map(|p| {
                let entry = find_entry(catalogs, &p.catalog_id);
                let conn = |i: usize| Vec2 { x: p.connectors[i].x, y: p.connectors[i].y };
                let branches: Vec<Vec<Vec2>> = if entry.is_some_and(|e| e.kind == "turntable") && !p.connectors.is_empty() {
                    // all tracks of a turntable fan out from its centre
                    let n = p.connectors.len() as f64;
                    let centre = Vec2 {
                        x: p.connectors.iter().map(|c| c.x).sum::<f64>() / n,
                        y: p.connectors.iter().map(|c| c.y).sum::<f64>() / n,
                    };
                    (0..p.connectors.len()).map(|i| vec![centre, conn(i)]).collect()
                } else {
                    sample_track_branches_world(p, entry).into_iter().filter(|b| b.len() >= 2).map(simplify_straight).collect()
                };
                let connector_at = |pt: Vec2| {
                    (0..p.connectors.len())
                        .map(|i| (i, dist(conn(i), pt)))
                        .filter(|(_, d)| *d < 1.0)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(i, _)| i)
                };
                let ends = branches.iter().map(|b| [connector_at(b[0]), connector_at(b[b.len() - 1])]).collect();
                let links = p
                    .connectors
                    .iter()
                    .map(|c| c.connected_to.as_ref().and_then(|r| Some((*index.get(&r.piece_id)?, r.connector_index))))
                    .collect();
                let mut forks = Vec::new();
                for i in 0..branches.len() {
                    for j in (i + 1)..branches.len() {
                        let (a, b) = (&branches[i], &branches[j]);
                        let (la, lb) = (arc_lengths(a)[a.len() - 1], arc_lengths(b)[b.len() - 1]);
                        let mut shared = false;
                        for (sa, pa) in [(0.0, a[0]), (la, a[a.len() - 1])] {
                            for (sb, pb) in [(0.0, b[0]), (lb, b[b.len() - 1])] {
                                if dist(pa, pb) < 0.1 {
                                    shared = true;
                                    forks.push((i, sa, j, sb));
                                    forks.push((j, sb, i, sa));
                                }
                            }
                        }
                        if !shared {
                            if let Some((sa, sb)) = crossing_arcs(a, b) {
                                forks.push((i, sa, j, sb));
                                forks.push((j, sb, i, sa));
                            }
                        }
                    }
                }
                NodePiece { branches, ends, links, forks }
            })
            .collect();
        Self { index, pieces }
    }

    /// All walks from piece `a` to piece `b` with at most one fork that are short enough to
    /// matter for the fan zone.
    pub(super) fn routes(&self, a: &str, b: &str, gauge: f64) -> Vec<Route> {
        let mut out = Vec::new();
        let (Some(&ia), Some(&ib)) = (self.index.get(a), self.index.get(b)) else {
            return out;
        };
        for (br, pts) in self.pieces[ia].branches.iter().enumerate() {
            let len = arc_lengths(pts)[pts.len() - 1];
            for (from, to) in [(0.0, len), (len, 0.0)] {
                let start = Walk { pts: Vec::new(), len: 0.0, fork: None, a_end: f64::NAN };
                self.walk(ia, br, from, to, start, ib, gauge, &mut out);
            }
        }
        out
    }

    fn walk(&self, piece: usize, br: usize, from: f64, to: f64, mut w: Walk, target: usize, gauge: f64, out: &mut Vec<Route>) {
        let node = &self.pieces[piece];
        let pts = &node.branches[br];
        let arcs = arc_lengths(pts);
        let run = (to - from).abs();
        if run < 1e-6 {
            return;
        }
        // Prune: arms from the fork have about the same length on both sides
        let gap = if w.a_end.is_nan() { 0.0 } else { w.len - w.a_end };
        let too_long = match w.fork {
            Some(f) => w.len - f > f + MAX_THROUGH_GAUGES * gauge,
            None => gap > MAX_ARM_GAUGES * gauge,
        };
        if too_long {
            return;
        }

        // Change to another branch at a fork on the way (only once per walk)
        if w.fork.is_none() {
            for &(_, s, other, so) in node.forks.iter().filter(|f| f.0 == br) {
                let ahead = (s - from) * (to - from).signum();
                if ahead < 1e-6 || ahead > run + 1e-6 {
                    continue;
                }
                let mut p = w.pts.clone();
                p.extend(slice(pts, &arcs, from, s));
                let len = w.len + ahead;
                let a_end = if w.a_end.is_nan() { len } else { w.a_end };
                let other_pts = &node.branches[other];
                let other_len = arc_lengths(other_pts)[other_pts.len() - 1];
                for end in [0.0, other_len] {
                    let next = Walk { pts: p.clone(), len, fork: Some(len), a_end };
                    self.walk(piece, other, so, end, next, target, gauge, out);
                }
            }
        }

        let start_len = w.len;
        w.pts.extend(slice(pts, &arcs, from, to));
        w.len += run;
        if w.a_end.is_nan() {
            w.a_end = w.len;
        } else if piece == target && (w.fork.is_some() || gap <= MAX_THROUGH_GAUGES * gauge) {
            out.push(Route {
                pts: w.pts.clone(),
                arcs: arc_lengths(&w.pts),
                fork: w.fork,
                a_end: w.a_end,
                b_start: start_len,
                open_len: std::cell::OnceCell::new(),
            });
        }
        let end = if to > from { 1 } else { 0 };
        let Some((next, nc)) = node.ends[br][end].and_then(|c| node.links.get(c).copied().flatten()) else {
            return;
        };
        for (nb, e) in self.pieces[next].ends.iter().enumerate() {
            let nl = self.pieces[next].branches[nb].windows(2).map(|s| dist(s[0], s[1])).sum::<f64>();
            for (k, (f, t)) in [(0.0, nl), (nl, 0.0)].into_iter().enumerate() {
                if e[k] == Some(nc) {
                    let copy = Walk { pts: w.pts.clone(), len: w.len, fork: w.fork, a_end: w.a_end };
                    self.walk(next, nb, f, t, copy, target, gauge, out);
                }
            }
        }
    }
}

impl Route {
    /// True when the tracks diverge all the way from their fork to `pa` (on piece A) and `pb`
    /// (on piece B), i.e. a small distance between the two points is unavoidable.
    pub(super) fn diverges_to(&self, pa: Vec2, pb: Vec2, gauge: f64) -> bool {
        let total = self.arcs[self.arcs.len() - 1];
        let (da, sa) = project(pa, &slice(&self.pts, &self.arcs, 0.0, self.a_end));
        let (db, sb) = project(pb, &slice(&self.pts, &self.arcs, self.b_start, total));
        if da > 0.5 || db > 0.5 {
            return false; // the points lie on other branches of the two pieces
        }
        let sb = sb + self.b_start;
        let fork = self.fork.unwrap_or((sa + sb) * 0.5);
        if sa > fork + 1e-6 || sb < fork - 1e-6 {
            return false;
        }
        let max_arm = MAX_ARM_GAUGES * gauge;
        if fork - sa > max_arm || sb - fork > max_arm {
            return false;
        }
        let open = |max: f64| {
            let arm_a = slice(&self.pts, &self.arcs, fork, 0.0);
            let arm_b = slice(&self.pts, &self.arcs, fork, total);
            (opening_length(&arm_a, &arm_b, max, gauge), opening_length(&arm_b, &arm_a, max, gauge))
        };
        let (open_a, open_b) = match self.fork {
            Some(_) => *self.open_len.get_or_init(|| open(max_arm)),
            None => open((sb - sa) * 0.5),
        };
        fork - sa <= open_a + 1e-6 && sb - fork <= open_b + 1e-6
    }
}

/// Arc length on `arm` (at most `max`) up to which its distance to `other` keeps growing.
fn opening_length(arm: &[Vec2], other: &[Vec2], max: f64, gauge: f64) -> f64 {
    let window = OPENING_WINDOW_GAUGES * gauge;
    let arcs = arc_lengths(arm);
    let max = max.min(arcs[arcs.len() - 1]);
    let sep = |s: f64| project(point_at(arm, &arcs, s), other).0;
    let mut open = window;
    while open < max {
        let at = (open + window * 0.5).min(max);
        let before = sep(at - window);
        // the first bit of a turnout, where both tracks still share the rails, may be parallel
        if before > gauge * 0.5 && sep(at) - before < MIN_OPENING_RATE * window {
            return open;
        }
        open = at;
    }
    max
}
