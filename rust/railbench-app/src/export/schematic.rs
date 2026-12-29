use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchematicKind {
    Straight,
    Curve,
    DoubleCurve,
    Link,
    TurnoutLeft,
    TurnoutRight,
    ThreeWay,
    Crossing,
    DoubleSlip,
    Buffer,
    Turntable,
    TransferTable,
    Signal,
    Feedback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchematicLayer {
    pub z: i32,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchematicCell {
    pub id: String,
    pub name: String,
    pub kind: SchematicKind,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Rotation in 90-degree clockwise steps: 0 = East/0°, 1 = South/90°, 2 = West/180°, 3 = North/270°.
    pub rot_90: u8,
    pub address: Option<u16>,
    pub protocol: Option<String>,
    pub inverted: bool,
    pub has_tunnel: bool,
    pub has_bridge: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchematicPlan {
    pub title: String,
    pub scale: String,
    pub layers: Vec<SchematicLayer>,
    pub cells: Vec<SchematicCell>,
}

fn default_cell_mm_for_scale(scale: &str) -> f64 {
    // Matched to parallel track spacing (e.g. 64–77.5 mm in H0) so yard ladders
    // and parallel tracks separate cleanly onto distinct schematic grid rows.
    match scale.trim().to_ascii_uppercase().as_str() {
        "Z" => 35.0,
        "N" => 48.0,
        "TT" => 62.0,
        "0" | "O" => 120.0,
        "G" => 150.0,
        _ => 75.0, // H0 default
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Dir {
    N,
    E,
    S,
    W,
}

impl Dir {
    fn from_delta(dx: i32, dy: i32) -> Option<Self> {
        match (dx, dy) {
            (0, -1) => Some(Dir::N),
            (1, 0) => Some(Dir::E),
            (0, 1) => Some(Dir::S),
            (-1, 0) => Some(Dir::W),
            _ => None,
        }
    }

    fn delta(self) -> (i32, i32) {
        match self {
            Dir::N => (0, -1),
            Dir::E => (1, 0),
            Dir::S => (0, 1),
            Dir::W => (-1, 0),
        }
    }

    fn step(self, pt: (i32, i32)) -> (i32, i32) {
        let (dx, dy) = self.delta();
        (pt.0 + dx, pt.1 + dy)
    }

    fn opposite(self) -> Self {
        match self {
            Dir::N => Dir::S,
            Dir::E => Dir::W,
            Dir::S => Dir::N,
            Dir::W => Dir::E,
        }
    }

    fn rotate_cw(self, steps: u8) -> Self {
        let idx = match self {
            Dir::N => 0,
            Dir::E => 1,
            Dir::S => 2,
            Dir::W => 3,
        };
        match (idx + (steps % 4)) % 4 {
            0 => Dir::N,
            1 => Dir::E,
            2 => Dir::S,
            _ => Dir::W,
        }
    }

    fn is_horizontal(self) -> bool {
        matches!(self, Dir::E | Dir::W)
    }
}

/// Returns the exact cardinal exit direction on the schematic grid for connector `conn_idx`
/// of a fixed anchor (switch or buffer), matching RailControl's `HtmlTagSwitch` / `HtmlTagTrack`.
fn anchor_port_dir(
    kind: SchematicKind,
    rot_90: u8,
    swapped_c1_c2: bool,
    conn_idx: usize,
) -> Option<Dir> {
    // Base directions at rot_90 == 0 (heading East, RC Rotation90, ori="west"):
    let base = match kind {
        SchematicKind::Buffer => match conn_idx {
            0 => Some(Dir::W),
            _ => None,
        },
        SchematicKind::TurnoutLeft => match (conn_idx, swapped_c1_c2) {
            (0, _) => Some(Dir::W),
            (1, false) | (2, true) => Some(Dir::E),
            (2, false) | (1, true) => Some(Dir::N),
            _ => None,
        },
        SchematicKind::TurnoutRight => match (conn_idx, swapped_c1_c2) {
            (0, _) => Some(Dir::W),
            (1, false) | (2, true) => Some(Dir::E),
            (2, false) | (1, true) => Some(Dir::S),
            _ => None,
        },
        SchematicKind::ThreeWay => match conn_idx {
            0 => Some(Dir::W),
            1 => Some(Dir::E),
            2 => Some(Dir::N),
            3 => Some(Dir::S),
            _ => None,
        },
        _ => None,
    }?;
    Some(base.rotate_cw(rot_90))
}

/// Returns the two cardinal port directions connected by a `Curve` tile of rotation `rot_90`.
fn curve_ports(rot_90: u8) -> (Dir, Dir) {
    match rot_90 % 4 {
        0 => (Dir::N, Dir::W),
        1 => (Dir::E, Dir::N),
        2 => (Dir::S, Dir::E),
        _ => (Dir::W, Dir::S),
    }
}

/// Checks if a proposed `Curve` rotation is strictly complementary to an existing `Curve` rotation
/// (i.e., the two curves share no edges and combine cleanly into a `DoubleCurve`).
fn curves_are_complementary(r1: u8, r2: u8) -> bool {
    let pair = (r1 % 4, r2 % 4);
    matches!(pair, (3, 1) | (1, 3) | (0, 2) | (2, 0))
}

/// Collision-aware 4-connected A* router between `start` and `goal` on the schematic grid.
/// Never steps through fixed anchors (switches/buffers), `Link` cells, or foreign reserved
/// anchor port cells. Prefers empty cells and straight segments, and allows perpendicular
/// crossings (`Crossing90`) or complementary 45° corners (`DoubleCurve`) when needed.
fn route_grid_segment(
    start: (i32, i32),
    goal: (i32, i32),
    initial_dir: Option<Dir>,
    grid_cells: &HashMap<(i32, i32), SchematicCell>,
    reserved_port_cells: &HashSet<(i32, i32)>,
    blocked_2d: &HashSet<(i32, i32)>,
    bounds: (i32, i32, i32, i32),
) -> Vec<(i32, i32)> {
    if start == goal {
        return vec![start];
    }
    let (min_x, max_x, min_y, max_y) = bounds;

    let cell_enter_cost = |pt: (i32, i32), step_dir: Dir| -> Option<i32> {
        if pt.0 < min_x || pt.0 > max_x || pt.1 < min_y || pt.1 > max_y {
            return None;
        }
        if blocked_2d.contains(&pt) {
            return None;
        }
        if reserved_port_cells.contains(&pt) && pt != start && pt != goal {
            return None;
        }
        let Some(cell) = grid_cells.get(&pt) else {
            return Some(10);
        };
        if is_fixed_anchor_kind(cell.kind) || cell.kind == SchematicKind::Link {
            return None;
        }
        match cell.kind {
            SchematicKind::Straight => {
                // Allow perpendicular crossing only (becomes TrackTypeCrossing90).
                let cell_horiz = (cell.rot_90 % 2) == 0;
                if cell_horiz != step_dir.is_horizontal() {
                    Some(250)
                } else {
                    None
                }
            }
            SchematicKind::Curve => {
                // Allow entering only through one of the two unused edges of the existing curve.
                let (p1, p2) = curve_ports(cell.rot_90);
                let enter_edge = step_dir.opposite();
                if enter_edge != p1 && enter_edge != p2 {
                    Some(55)
                } else {
                    None
                }
            }
            _ => None,
        }
    };

    // State: (pt, last_dir)
    let mut best_g: HashMap<((i32, i32), Option<Dir>), i32> = HashMap::new();
    let mut came_from: HashMap<((i32, i32), Option<Dir>), ((i32, i32), Option<Dir>)> =
        HashMap::new();
    let mut open: BinaryHeap<Reverse<(i32, i32, (i32, i32), Option<Dir>)>> = BinaryHeap::new();

    let h = |p: (i32, i32)| ((p.0 - goal.0).abs() + (p.1 - goal.1).abs()) * 10;
    best_g.insert((start, initial_dir), 0);
    open.push(Reverse((h(start), 0, start, initial_dir)));

    let mut found_state: Option<((i32, i32), Option<Dir>)> = None;
    let mut expansions = 0usize;

    while let Some(Reverse((_f, g, cur, cur_dir))) = open.pop() {
        if cur == goal {
            found_state = Some((cur, cur_dir));
            break;
        }
        if best_g.get(&(cur, cur_dir)).copied().unwrap_or(i32::MAX) < g {
            continue;
        }
        expansions += 1;
        if expansions > 8000 {
            break;
        }

        // If we are currently standing on an existing Curve tile, we MUST exit through the
        // other unused edge so the combined tile forms a valid complementary DoubleCurve.
        let required_exit = grid_cells.get(&cur).and_then(|c| {
            if c.kind == SchematicKind::Curve {
                let cd = cur_dir?;
                let enter_edge = cd.opposite();
                let (p1, p2) = curve_ports(c.rot_90);
                let mut unused = [Dir::N, Dir::E, Dir::S, Dir::W]
                    .into_iter()
                    .filter(|&d| d != p1 && d != p2 && d != enter_edge);
                unused.next()
            } else {
                None
            }
        });

        for dir in [Dir::N, Dir::E, Dir::S, Dir::W] {
            if let Some(req) = required_exit {
                if dir != req {
                    continue;
                }
            }
            if let Some(cd) = cur_dir {
                if dir == cd.opposite() {
                    continue;
                }
            }
            // If standing on a Straight cell we crossed perpendicularly, we must go straight.
            if let Some(c) = grid_cells.get(&cur) {
                if c.kind == SchematicKind::Straight {
                    if let Some(cd) = cur_dir {
                        if dir != cd {
                            continue;
                        }
                    }
                }
            }
            let nxt = dir.step(cur);
            let step_cost = if nxt == goal {
                if blocked_2d.contains(&nxt) {
                    None
                } else {
                    match grid_cells.get(&nxt) {
                        Some(c) if is_fixed_anchor_kind(c.kind) || c.kind == SchematicKind::Link => None,
                        Some(c) if c.kind == SchematicKind::Straight => {
                            let cell_horiz = (c.rot_90 % 2) == 0;
                            if cell_horiz != dir.is_horizontal() { Some(250) } else { None }
                        }
                        Some(c) if c.kind == SchematicKind::Curve => {
                            let (p1, p2) = curve_ports(c.rot_90);
                            let enter_edge = dir.opposite();
                            if enter_edge != p1 && enter_edge != p2 { Some(55) } else { None }
                        }
                        Some(_) => Some(20),
                        None => Some(10),
                    }
                }
            } else {
                cell_enter_cost(nxt, dir)
            };
            let Some(sc) = step_cost else {
                continue;
            };
            let turn_pen = match cur_dir {
                Some(cd) if cd != dir => 3,
                _ => 0,
            };
            let ng = g + sc + turn_pen;
            let key = (nxt, Some(dir));
            if ng < best_g.get(&key).copied().unwrap_or(i32::MAX) {
                best_g.insert(key, ng);
                came_from.insert(key, (cur, cur_dir));
                open.push(Reverse((ng + h(nxt), ng, nxt, Some(dir))));
            }
        }
    }

    if let Some(mut st) = found_state {
        let mut rev = vec![st.0];
        while let Some(&prev) = came_from.get(&st) {
            rev.push(prev.0);
            st = prev;
        }
        rev.reverse();
        return rev;
    }

    // Fallback: simple Manhattan path if completely blocked.
    let mut fb = vec![start];
    let empty: HashSet<(i32, i32)> = HashSet::new();
    append_manhattan_steps(&mut fb, goal, &empty);
    fb
}

/// Maps the two cardinal neighbor directions of a track cell to its exact
/// `SchematicKind` (`Straight` or `Curve`) and clockwise `rot_90` (0..3).
/// Matches RailControl's `TrackTypeStraight` and `TrackTypeTurn`:
/// - `rot_90 = 0` ("west",  RC Rot90):  Straight E↔W, Curve N↔W
/// - `rot_90 = 1` ("south", RC Rot180): Straight N↔S, Curve E↔N
/// - `rot_90 = 2` ("east",  RC Rot270): Straight E↔W, Curve S↔E
/// - `rot_90 = 3` ("north", RC Rot0):   Straight N↔S, Curve W↔S
fn ports_to_track_kind_rot(d1: Dir, d2: Dir) -> (SchematicKind, u8) {
    match (d1, d2) {
        (Dir::W, Dir::E) | (Dir::E, Dir::W) => (SchematicKind::Straight, 0),
        (Dir::N, Dir::S) | (Dir::S, Dir::N) => (SchematicKind::Straight, 1),
        (Dir::N, Dir::W) | (Dir::W, Dir::N) => (SchematicKind::Curve, 0),
        (Dir::E, Dir::N) | (Dir::N, Dir::E) => (SchematicKind::Curve, 1),
        (Dir::S, Dir::E) | (Dir::E, Dir::S) => (SchematicKind::Curve, 2),
        (Dir::W, Dir::S) | (Dir::S, Dir::W) => (SchematicKind::Curve, 3),
        (Dir::E, Dir::E) | (Dir::W, Dir::W) => (SchematicKind::Straight, 0),
        (Dir::N, Dir::N) | (Dir::S, Dir::S) => (SchematicKind::Straight, 1),
    }
}

fn is_fixed_anchor_kind(kind: SchematicKind) -> bool {
    matches!(
        kind,
        SchematicKind::TurnoutLeft
            | SchematicKind::TurnoutRight
            | SchematicKind::ThreeWay
            | SchematicKind::Crossing
            | SchematicKind::DoubleSlip
            | SchematicKind::Buffer
            | SchematicKind::Turntable
            | SchematicKind::TransferTable
    )
}

fn is_large_table_kind(kind: SchematicKind) -> bool {
    matches!(kind, SchematicKind::Turntable | SchematicKind::TransferTable)
}

/// Distance in degrees (0..=45) from the nearest cardinal axis (0°, 90°, 180°, 270°).
fn cardinal_deviation_deg(deg: f64) -> f64 {
    let mut a = deg % 90.0;
    if a < 0.0 {
        a += 90.0;
    }
    a.min(90.0 - a)
}

/// Resolves a fixed anchor's schematic kind, clockwise `rot_90`, and whether its drive
/// should be inverted.
///
/// For turnouts sitting at an angle to the main track (e.g. a yard ladder where the
/// diverging branch `c[2]` runs straight along a cardinal axis while the straight leg
/// `c[1]` runs at ±24°/±30°), this swaps `TurnoutLeft <-> TurnoutRight`, aligns the
/// switch along the cardinal branch, and sets `inverted = true`.
fn resolve_anchor_kind_rot_inv(piece: &TrackPiece, kind: SchematicKind) -> (SchematicKind, u8, bool) {
    if kind == SchematicKind::Buffer {
        let rot = piece
            .connectors
            .first()
            .map(|c0| normalize_rot_90(c0.angle + 180.0))
            .unwrap_or_else(|| normalize_rot_90(piece.transform.rotation));
        return (kind, rot, false);
    }

    // For switches, entry direction is opposite to root connector c[0].angle.
    let base_rot = piece
        .connectors
        .first()
        .map(|c0| normalize_rot_90(c0.angle + 180.0))
        .unwrap_or_else(|| normalize_rot_90(piece.transform.rotation));

    if matches!(kind, SchematicKind::TurnoutLeft | SchematicKind::TurnoutRight)
        && piece.connectors.len() >= 3
    {
        let straight_ang = piece.connectors[1].angle;
        let branch_ang = piece.connectors[2].angle;
        let dev_straight = cardinal_deviation_deg(straight_ang);
        let dev_branch = cardinal_deviation_deg(branch_ang);
        // Only swap when branch is genuinely closer to a cardinal axis than the straight leg
        // (curved turnouts have identical exit angles so dev_branch == dev_straight).
        if dev_branch + 5.0 < dev_straight {
            let swapped = match kind {
                SchematicKind::TurnoutLeft => SchematicKind::TurnoutRight,
                SchematicKind::TurnoutRight => SchematicKind::TurnoutLeft,
                other => other,
            };
            return (swapped, normalize_rot_90(branch_ang), true);
        }
    }

    (kind, base_rot, false)
}

/// Converts a world angle in degrees (0°=East, 90°=South, 180°=West, 270°=North)
/// to its nearest cardinal direction.
fn angle_to_dir(deg: f64) -> Dir {
    match normalize_rot_90(deg) {
        0 => Dir::E,
        1 => Dir::S,
        2 => Dir::W,
        _ => Dir::N,
    }
}

/// Appends 4-connected orthogonal grid steps from `start` to `target` (excluding `start`, including `target`).
fn append_manhattan_steps(
    path: &mut Vec<(i32, i32)>,
    target: (i32, i32),
    occupied: &HashSet<(i32, i32)>,
) {
    let Some(&(mut cx, mut cy)) = path.last() else {
        path.push(target);
        return;
    };
    while (cx, cy) != target {
        let dx = target.0 - cx;
        let dy = target.1 - cy;
        let sx = dx.signum();
        let sy = dy.signum();
        if sx != 0 && sy != 0 {
            let opt_x = (cx + sx, cy);
            let opt_y = (cx, cy + sy);
            let x_free = !occupied.contains(&opt_x);
            let y_free = !occupied.contains(&opt_y);
            let step_x = if x_free != y_free {
                x_free
            } else if path.len() >= 2 {
                // Prefer continuing along the previous axis for smoother corners.
                let prev = path[path.len() - 2];
                (cx - prev.0).abs() >= (cy - prev.1).abs()
            } else {
                dx.abs() >= dy.abs()
            };
            if step_x {
                cx += sx;
            } else {
                cy += sy;
            }
        } else if sx != 0 {
            cx += sx;
        } else {
            cy += sy;
        }
        path.push((cx, cy));
    }
}

/// Removes immediate backtracks (`A -> B -> A`) and consecutive duplicates from a grid path.
fn simplify_grid_path(raw: Vec<(i32, i32)>, is_closed: bool) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = Vec::with_capacity(raw.len());
    for pt in raw {
        if out.last() == Some(&pt) {
            continue;
        }
        if out.len() >= 2 && out[out.len() - 2] == pt {
            out.pop();
            continue;
        }
        out.push(pt);
    }
    if is_closed {
        while out.len() > 2 && out.first() == out.last() {
            out.pop();
        }
        while out.len() > 3 && out[out.len() - 2] == out[0] {
            out.pop();
        }
    }
    out
}

fn normalize_rot_90(deg: f64) -> u8 {
    let mut a = deg % 360.0;
    if a < 0.0 {
        a += 360.0;
    }
    (((a + 45.0) / 90.0).floor() as i32).rem_euclid(4) as u8
}

fn piece_center_world(piece: &TrackPiece) -> (f64, f64) {
    if piece.connectors.is_empty() {
        return (piece.transform.x, piece.transform.y);
    }
    let mut sx = 0.0;
    let mut sy = 0.0;
    for c in &piece.connectors {
        sx += c.x;
        sy += c.y;
    }
    let n = piece.connectors.len() as f64;
    (sx / n, sy / n)
}

fn catalog_kind_to_schematic(kind: &str) -> Option<SchematicKind> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "straight" | "flex" | "feeder" | "uncoupler" | "isolating" | "isolator" => {
            Some(SchematicKind::Straight)
        }
        "curve" => Some(SchematicKind::Curve),
        "turnout-left" | "curved-turnout-left" => Some(SchematicKind::TurnoutLeft),
        "turnout-right" | "curved-turnout-right" => Some(SchematicKind::TurnoutRight),
        "three-way" => Some(SchematicKind::ThreeWay),
        "crossing" => Some(SchematicKind::Crossing),
        "double-slip" => Some(SchematicKind::DoubleSlip),
        "buffer" | "buffer-stop" => Some(SchematicKind::Buffer),
        "turntable" => Some(SchematicKind::Turntable),
        "transfertable" | "transfer-table" | "traverser" => Some(SchematicKind::TransferTable),
        _ => None,
    }
}

fn find_free_cell(occupied: &HashSet<(i32, i32, i32)>, x0: i32, y0: i32, z: i32) -> (i32, i32) {
    if !occupied.contains(&(x0, y0, z)) {
        return (x0, y0);
    }
    for radius in 1_i32..=24 {
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                if dx.abs() != radius && dy.abs() != radius {
                    continue;
                }
                let nx = x0 + dx;
                let ny = y0 + dy;
                if nx >= 0 && ny >= 0 && !occupied.contains(&(nx, ny, z)) {
                    return (nx, ny);
                }
            }
        }
    }
    (x0.max(0), y0.max(0))
}

/// Converts a RailBench geometric `Layout` into a neutral integer-grid `SchematicPlan`
/// suitable for control software exporters (Rocrail `plan.xml`, Maerklin `.cs2`, etc.).
///
/// Uses the piece connector topology to trace 4-connected orthogonal grid paths between
/// switches/buffers and around closed loops so every curve tile is guaranteed to connect
/// cleanly to its exact cardinal neighbor cells.
pub fn layout_to_schematic(
    layout: &Layout,
    catalogs: &[Catalog],
    cell_mm_override: Option<f64>,
) -> SchematicPlan {
    let cell_mm = cell_mm_override
        .filter(|v| *v > 10.0)
        .unwrap_or_else(|| default_cell_mm_for_scale(&layout.scale));

    let mut layers: Vec<SchematicLayer> = Vec::new();
    let mut layer_id_to_z: HashMap<String, i32> = HashMap::new();
    if let Some(ref raw_layers) = layout.layers {
        for (idx, l) in raw_layers.iter().enumerate() {
            let z = idx as i32;
            layer_id_to_z.insert(l.id.clone(), z);
            layers.push(SchematicLayer {
                z,
                id: l.id.clone(),
                name: if l.name.trim().is_empty() {
                    format!("Ebene {}", idx + 1)
                } else {
                    l.name.clone()
                },
            });
        }
    }
    if layers.is_empty() {
        layer_id_to_z.insert("layer-1".into(), 0);
        layers.push(SchematicLayer {
            z: 0,
            id: "layer-1".into(),
            name: "Ebene 1".into(),
        });
    }

    // Identify turntables (catalog kind "turntable" or >4 connectors) and their dead-end
    // roundhouse stub tracks so they are omitted cleanly from the schematic plan.
    let mut turntable_ids: HashSet<&str> = HashSet::new();
    let piece_by_id: HashMap<&str, &TrackPiece> = layout
        .pieces
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect();
    for piece in &layout.pieces {
        let kind_str = find_entry(catalogs, &piece.catalog_id)
            .map(|e| e.kind.as_str())
            .unwrap_or("");
        if kind_str.eq_ignore_ascii_case("turntable") || piece.connectors.len() > 4 {
            turntable_ids.insert(piece.id.as_str());
        }
    }
    // Walk 1-to-3 piece dead-end stubs hanging directly off a turntable/transfer table
    // and ending at a buffer/open end. Keep the turntable/transfer table itself so it can
    // be placed as a compact 3x3 symbol on the schematic grid.
    let mut skip_ids: HashSet<&str> = HashSet::new();
    for &tt_id in &turntable_ids {
        let Some(&tt_piece) = piece_by_id.get(tt_id) else {
            continue;
        };
        for c in &tt_piece.connectors {
            let Some(ref cref) = c.connected_to else {
                continue;
            };
            let mut stub: Vec<&str> = Vec::new();
            let mut prev = tt_id;
            let mut curr = cref.piece_id.as_str();
            let mut is_dead_end_stub = false;
            for _ in 0..4 {
                let Some(&p) = piece_by_id.get(curr) else {
                    break;
                };
                if turntable_ids.contains(curr) {
                    break;
                }
                let kstr = find_entry(catalogs, &p.catalog_id)
                    .map(|e| e.kind.as_str())
                    .unwrap_or("straight");
                let Some(sk) = catalog_kind_to_schematic(kstr) else {
                    break;
                };
                if matches!(
                    sk,
                    SchematicKind::TurnoutLeft
                        | SchematicKind::TurnoutRight
                        | SchematicKind::ThreeWay
                        | SchematicKind::Crossing
                        | SchematicKind::DoubleSlip
                ) {
                    // Connected to the main layout via a switch: NOT a dead-end stub!
                    break;
                }
                stub.push(curr);
                if p.connectors.len() <= 1 || sk == SchematicKind::Buffer {
                    is_dead_end_stub = true;
                    break;
                }
                let next_id = p
                    .connectors
                    .iter()
                    .filter_map(|pc| pc.connected_to.as_ref().map(|r| r.piece_id.as_str()))
                    .find(|&nb| nb != prev);
                match next_id {
                    Some(nid) => {
                        prev = curr;
                        curr = nid;
                    }
                    None => {
                        is_dead_end_stub = true;
                        break;
                    }
                }
            }
            if is_dead_end_stub {
                for sid in stub {
                    skip_ids.insert(sid);
                }
            }
        }
    }

    // Build map of piece_id -> layer z across the whole layout to detect cross-layer ramps/links.
    let mut piece_layer_z: HashMap<&str, i32> = HashMap::new();
    for piece in &layout.pieces {
        let pz = piece
            .layer_id
            .as_deref()
            .and_then(|lid| layer_id_to_z.get(lid).copied())
            .unwrap_or(0);
        piece_layer_z.insert(piece.id.as_str(), pz);
    }

    // Group non-road track pieces by layer z.
    let mut by_layer: BTreeMap<i32, Vec<(&TrackPiece, SchematicKind)>> = BTreeMap::new();
    for piece in &layout.pieces {
        if is_road_id(catalogs, &piece.catalog_id) || skip_ids.contains(piece.id.as_str()) {
            continue;
        }
        let kind_str = find_entry(catalogs, &piece.catalog_id)
            .map(|e| e.kind.as_str())
            .unwrap_or("straight");
        let Some(mut kind) = catalog_kind_to_schematic(kind_str) else {
            continue;
        };
        if turntable_ids.contains(piece.id.as_str()) && !is_large_table_kind(kind) {
            kind = SchematicKind::Turntable;
        }
        // Single-connector straight catalog entries (e.g. Maerklin 24977/24978) are buffer stops.
        if kind == SchematicKind::Straight && piece.connectors.len() == 1 {
            kind = SchematicKind::Buffer;
        }
        let z = piece
            .layer_id
            .as_deref()
            .and_then(|lid| layer_id_to_z.get(lid).copied())
            .unwrap_or(0);
        by_layer.entry(z).or_default().push((piece, kind));
    }

    let mut cells: Vec<SchematicCell> = Vec::new();
    let mut sw_counter: u16 = 0;
    let mut tk_counter: u32 = 0;
    let mut sg_counter: u16 = 0;
    let mut fb_counter: u16 = 0;

    for (z, layer_pieces) in by_layer {
        if layer_pieces.is_empty() {
            continue;
        }

        // Compute per-layer world bounds across centers and connectors.
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        for (piece, _) in &layer_pieces {
            let (cx, cy) = piece_center_world(piece);
            min_x = min_x.min(cx);
            min_y = min_y.min(cy);
            for c in &piece.connectors {
                min_x = min_x.min(c.x);
                min_y = min_y.min(c.y);
            }
        }
        if !min_x.is_finite() {
            min_x = 0.0;
            min_y = 0.0;
        }

        let world_to_grid = |wx: f64, wy: f64| -> (i32, i32) {
            let gx = ((wx - min_x) / cell_mm).round() as i32 + 1;
            let gy = ((wy - min_y) / cell_mm).round() as i32 + 1;
            (gx.max(0), gy.max(0))
        };

        let mut max_gx = 1i32;
        let mut max_gy = 1i32;
        for (piece, _) in &layer_pieces {
            let (cx, cy) = piece_center_world(piece);
            let (gx, gy) = world_to_grid(cx, cy);
            max_gx = max_gx.max(gx);
            max_gy = max_gy.max(gy);
            for c in &piece.connectors {
                let (cgx, cgy) = world_to_grid(c.x, c.y);
                max_gx = max_gx.max(cgx);
                max_gy = max_gy.max(cgy);
            }
        }
        let route_bounds = (0, max_gx + 4, 0, max_gy + 4);

        let n = layer_pieces.len();
        let mut id_to_idx: HashMap<&str, usize> = HashMap::with_capacity(n);
        for (i, (p, _)) in layer_pieces.iter().enumerate() {
            id_to_idx.insert(p.id.as_str(), i);
        }

        // Build same-layer adjacency: adj[u] = Vec<(connector_idx_on_u, neighbor_idx)>
        // Omit turntable/transfer table edges from standard chain tracing; we handle their
        // approaching tracks as clean Link arrows below.
        let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
        let mut connects_to_table: Vec<Option<usize>> = vec![None; n];
        for (u, (piece, u_kind)) in layer_pieces.iter().enumerate() {
            if is_large_table_kind(*u_kind) {
                continue;
            }
            for (ci, conn) in piece.connectors.iter().enumerate() {
                if let Some(ref cref) = conn.connected_to {
                    if let Some(&v) = id_to_idx.get(cref.piece_id.as_str()) {
                        if v != u {
                            if is_large_table_kind(layer_pieces[v].1) {
                                connects_to_table[u] = Some(v);
                            } else {
                                adj[u].push((ci, v));
                            }
                        }
                    }
                }
            }
        }

        let mut occupied_3d: HashSet<(i32, i32, i32)> = HashSet::new();
        let mut occupied_2d: HashSet<(i32, i32)> = HashSet::new();
        let mut blocked_2d: HashSet<(i32, i32)> = HashSet::new();
        let mut grid_cells: HashMap<(i32, i32), SchematicCell> = HashMap::new();
        let mut anchor_info: HashMap<usize, ((i32, i32), SchematicKind, u8, bool)> = HashMap::new();
        let mut table_ports: HashMap<usize, Vec<((i32, i32), Dir)>> = HashMap::new();

        // 1a. Place large 3x3 elements (turntables / transfer tables) first and reserve all 9 cells.
        for (u, &(piece, kind)) in layer_pieces.iter().enumerate() {
            if !is_large_table_kind(kind) {
                continue;
            }
            let (cx, cy) = piece_center_world(piece);
            let (rx, ry) = world_to_grid(cx, cy);
            let tx = (rx - 1).max(1);
            let ty = (ry - 1).max(1);
            for dx in 0..3 {
                for dy in 0..3 {
                    let bx = tx + dx;
                    let by = ty + dy;
                    occupied_3d.insert((bx, by, z));
                    occupied_2d.insert((bx, by));
                    blocked_2d.insert((bx, by));
                }
            }
            let ports = if kind == SchematicKind::Turntable {
                vec![
                    ((tx + 1, ty), Dir::N),
                    ((tx + 2, ty + 1), Dir::E),
                    ((tx + 1, ty + 2), Dir::S),
                    ((tx, ty + 1), Dir::W),
                ]
            } else {
                vec![
                    ((tx, ty), Dir::W),
                    ((tx, ty + 1), Dir::W),
                    ((tx, ty + 2), Dir::W),
                    ((tx + 2, ty), Dir::E),
                    ((tx + 2, ty + 1), Dir::E),
                    ((tx + 2, ty + 2), Dir::E),
                ]
            };
            table_ports.insert(u, ports);
            tk_counter += 1;
            let display_name = piece
                .custom_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| {
                    if kind == SchematicKind::Turntable {
                        format!("DS{tk_counter}")
                    } else {
                        format!("SB{tk_counter}")
                    }
                });
            grid_cells.insert(
                (tx, ty),
                SchematicCell {
                    id: piece.id.clone(),
                    name: display_name,
                    kind,
                    x: tx,
                    y: ty,
                    z,
                    rot_90: 0,
                    address: piece.decoder_address,
                    protocol: piece.decoder_protocol.clone(),
                    inverted: false,
                    has_tunnel: false,
                    has_bridge: false,
                },
            );
        }

        // 1b. Place all fixed anchor nodes (switches, crossings, buffers).
        for (u, &(piece, kind)) in layer_pieces.iter().enumerate() {
            if !is_fixed_anchor_kind(kind) || is_large_table_kind(kind) {
                continue;
            }
            let (cx, cy) = piece_center_world(piece);
            let (rx, ry) = world_to_grid(cx, cy);
            let (gx, gy) = find_free_cell(&occupied_3d, rx, ry, z);
            occupied_3d.insert((gx, gy, z));
            occupied_2d.insert((gx, gy));
            blocked_2d.insert((gx, gy));

            let (eff_kind, rot_90, inverted) = resolve_anchor_kind_rot_inv(piece, kind);
            let raw_cat_kind = find_entry(catalogs, &piece.catalog_id)
                .map(|e| e.kind.as_str())
                .unwrap_or("");
            let is_curved_turnout = matches!(
                raw_cat_kind.trim().to_ascii_lowercase().as_str(),
                "curved-turnout-left" | "curved-turnout-right"
            );
            let swapped_c1_c2 = inverted || is_curved_turnout;
            anchor_info.insert(u, ((gx, gy), eff_kind, rot_90, swapped_c1_c2));

            let is_switch = eff_kind != SchematicKind::Buffer;
            if is_switch {
                sw_counter += 1;
            } else {
                tk_counter += 1;
            }
            let display_name = piece
                .custom_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| {
                    if is_switch {
                        format!("W{sw_counter}")
                    } else {
                        format!("T{tk_counter}")
                    }
                });

            grid_cells.insert(
                (gx, gy),
                SchematicCell {
                    id: piece.id.clone(),
                    name: display_name,
                    kind: eff_kind,
                    x: gx,
                    y: gy,
                    z,
                    rot_90,
                    address: piece.decoder_address,
                    protocol: piece.decoder_protocol.clone(),
                    inverted,
                    has_tunnel: piece.has_tunnel == Some(true),
                    has_bridge: piece.has_bridge == Some(true),
                },
            );
        }

        // Reserve the immediate cardinal neighbor cell outside every connected anchor port
        // so unrelated tracks never block or hijack a switch/buffer entry cell.
        let mut reserved_port_cells: HashSet<(i32, i32)> = HashSet::new();
        for (&u, &(axy, akind, arot, aswap)) in &anchor_info {
            for &(ci, _nb) in &adj[u] {
                if let Some(pdir) = anchor_port_dir(akind, arot, aswap, ci) {
                    let pcell = pdir.step(axy);
                    if !blocked_2d.contains(&pcell) {
                        reserved_port_cells.insert(pcell);
                    }
                }
            }
        }

        // Helper to rasterize a traced chain of track pieces onto the 4-connected grid
        // using port-accurate start/end cells and collision-aware A* routing.
        let rasterize_chain = |chain: &[(usize, Option<usize>)],
                               start_anchor: Option<((i32, i32), Dir)>,
                               end_anchor: Option<((i32, i32), Dir)>,
                               is_closed: bool,
                               ends_at_table: bool,
                               grid_cells: &mut HashMap<(i32, i32), SchematicCell>,
                               occupied_2d: &mut HashSet<(i32, i32)>,
                               occupied_3d: &mut HashSet<(i32, i32, i32)>,
                               tk_counter: &mut u32| {
            let start_port = start_anchor.map(|(axy, sdir)| sdir.step(axy));
            let end_port = end_anchor.map(|(bxy, edir)| edir.step(bxy));

            // Direct anchor-to-anchor touching cells: nothing to emit between them.
            if chain.is_empty() {
                if let (Some((axy, _)), Some((bxy, _)), Some(sp), Some(ep)) =
                    (start_anchor, end_anchor, start_port, end_port)
                {
                    if sp == bxy && ep == axy {
                        return;
                    }
                }
            }

            // Simplified loop-clean waypoints: direct A* between start and end by default,
            // only inserting outer rectangle apex corners for genuine 180°/outer loops
            // protruding at least 3 grid cells beyond both endpoints.
            let start_dir = start_anchor.map(|(_, sdir)| sdir);
            let p_start_opt = start_port.or_else(|| {
                let &(u, entry_ci) = chain.first()?;
                let p = layer_pieces[u].0;
                if p.connectors.len() >= 2 {
                    let ci = entry_ci.unwrap_or(0).min(1);
                    let c = &p.connectors[ci];
                    Some(world_to_grid(c.x, c.y))
                } else {
                    let (cx, cy) = piece_center_world(p);
                    Some(world_to_grid(cx, cy))
                }
            });
            let p_end_opt = end_port.or_else(|| {
                let &(u, entry_ci) = chain.last()?;
                let p = layer_pieces[u].0;
                if p.connectors.len() >= 2 {
                    let ci = entry_ci.unwrap_or(0).min(1);
                    let co = 1 - ci;
                    let c = &p.connectors[co];
                    Some(world_to_grid(c.x, c.y))
                } else {
                    let (cx, cy) = piece_center_world(p);
                    Some(world_to_grid(cx, cy))
                }
            });

            let mut waypoints: Vec<(i32, i32)> = Vec::new();
            if let (Some(p_start), Some(p_end)) = (p_start_opt, p_end_opt) {
                waypoints.push(p_start);
                if !chain.is_empty() {
                    let mut min_gx = p_start.0.min(p_end.0);
                    let mut max_gx = p_start.0.max(p_end.0);
                    let mut min_gy = p_start.1.min(p_end.1);
                    let mut max_gy = p_start.1.max(p_end.1);
                    for &(u, _) in chain {
                        let p = layer_pieces[u].0;
                        let (cx, cy) = piece_center_world(p);
                        let g = world_to_grid(cx, cy);
                        min_gx = min_gx.min(g.0);
                        max_gx = max_gx.max(g.0);
                        min_gy = min_gy.min(g.1);
                        max_gy = max_gy.max(g.1);
                        for c in &p.connectors {
                            let gc = world_to_grid(c.x, c.y);
                            min_gx = min_gx.min(gc.0);
                            max_gx = max_gx.max(gc.0);
                            min_gy = min_gy.min(gc.1);
                            max_gy = max_gy.max(gc.1);
                        }
                    }

                    if min_gx <= p_start.0.min(p_end.0) - 3
                        && start_dir != Some(Dir::E)
                        && p_start.1 != p_end.1
                    {
                        // Left outer loop
                        waypoints.push((min_gx, p_start.1));
                        waypoints.push((min_gx, p_end.1));
                    } else if max_gx >= p_start.0.max(p_end.0) + 3
                        && start_dir == Some(Dir::E)
                        && p_start.1 != p_end.1
                    {
                        // Right outer loop
                        waypoints.push((max_gx, p_start.1));
                        waypoints.push((max_gx, p_end.1));
                    } else if min_gy <= p_start.1.min(p_end.1) - 3
                        && start_dir != Some(Dir::S)
                        && p_start.0 != p_end.0
                    {
                        // Top outer loop
                        waypoints.push((p_start.0, min_gy));
                        waypoints.push((p_end.0, min_gy));
                    } else if max_gy >= p_start.1.max(p_end.1) + 3
                        && start_dir == Some(Dir::S)
                        && p_start.0 != p_end.0
                    {
                        // Bottom outer loop
                        waypoints.push((p_start.0, max_gy));
                        waypoints.push((p_end.0, max_gy));
                    }
                }
                if waypoints.last() != Some(&p_end) {
                    waypoints.push(p_end);
                }
            }

            // Filter out intermediate waypoints that land on blocked anchor/table cells or foreign reserved ports.
            let allowed_end = |p: (i32, i32)| -> bool {
                Some(p) == start_port || Some(p) == end_port
            };
            let mut clean_wps: Vec<(i32, i32)> = Vec::new();
            if let Some(sp) = start_port {
                clean_wps.push(sp);
            }
            for wp in waypoints {
                if clean_wps.last() == Some(&wp) {
                    continue;
                }
                if blocked_2d.contains(&wp) || (reserved_port_cells.contains(&wp) && !allowed_end(wp)) {
                    continue;
                }
                if let Some(c) = grid_cells.get(&wp) {
                    if is_fixed_anchor_kind(c.kind) || c.kind == SchematicKind::Link {
                        continue;
                    }
                }
                clean_wps.push(wp);
            }
            if let Some(ep) = end_port {
                if clean_wps.last() != Some(&ep) {
                    clean_wps.push(ep);
                }
            }
            if clean_wps.is_empty() {
                return;
            }

            // Route between consecutive waypoints with our collision-aware A* router,
            // tracking cells already used by this chain so a chain never loops onto itself.
            let mut chain_cells = grid_cells.clone();
            let mut routed: Vec<(i32, i32)> = vec![clean_wps[0]];
            let mut last_dir: Option<Dir> = start_anchor.map(|(_, sdir)| sdir);
            for win in clean_wps.windows(2) {
                let seg_start = win[0];
                let seg_goal = win[1];
                if seg_start == seg_goal {
                    continue;
                }
                let seg = route_grid_segment(
                    seg_start,
                    seg_goal,
                    last_dir,
                    &chain_cells,
                    &reserved_port_cells,
                    &blocked_2d,
                    route_bounds,
                );
                if seg.len() >= 2 {
                    for k in 1..seg.len() {
                        let pt = seg[k];
                        let prev = seg[k - 1];
                        if let Some(d) = Dir::from_delta(pt.0 - prev.0, pt.1 - prev.1) {
                            // Record intermediate cell as occupied so later segments don't cross it.
                            if k >= 2 && !chain_cells.contains_key(&prev) {
                                let pprev = seg[k - 2];
                                if let Some(d_in) = Dir::from_delta(pprev.0 - prev.0, pprev.1 - prev.1) {
                                    let (pk, pr) = ports_to_track_kind_rot(d_in, d);
                                    chain_cells.insert(prev, SchematicCell {
                                        id: String::new(),
                                        name: String::new(),
                                        kind: pk,
                                        x: prev.0,
                                        y: prev.1,
                                        z,
                                        rot_90: pr,
                                        address: None,
                                        protocol: None,
                                        inverted: false,
                                        has_tunnel: false,
                                        has_bridge: false,
                                    });
                                }
                            }
                            last_dir = Some(d);
                        }
                        routed.push(pt);
                    }
                }
            }
            if is_closed && routed.len() >= 2 {
                let first = routed[0];
                let last = *routed.last().unwrap();
                if first != last {
                    let close_seg = route_grid_segment(
                        last,
                        first,
                        last_dir,
                        grid_cells,
                        &reserved_port_cells,
                        &blocked_2d,
                        route_bounds,
                    );
                    if close_seg.len() >= 2 {
                        for &pt in &close_seg[1..] {
                            routed.push(pt);
                        }
                    }
                }
            }

            // Wrap with anchor cells so port tiles see their exact anchor as prev_pt / next_pt.
            let mut full_path: Vec<(i32, i32)> = Vec::with_capacity(routed.len() + 2);
            if let Some((axy, _)) = start_anchor {
                full_path.push(axy);
            }
            full_path.extend(routed);
            if let Some((bxy, _)) = end_anchor {
                full_path.push(bxy);
            }
            let path = simplify_grid_path(full_path, is_closed);
            let m = path.len();
            if m == 0 {
                return;
            }

            let rep_piece = chain.first().map(|&(u, _)| layer_pieces[u].0);
            let rep_kind = chain.first().map(|&(u, _)| layer_pieces[u].1).unwrap_or(SchematicKind::Straight);
            let any_tunnel = chain.iter().any(|&(u, _)| layer_pieces[u].0.has_tunnel == Some(true));
            let any_bridge = chain.iter().any(|&(u, _)| layer_pieces[u].0.has_bridge == Some(true));

            for i in 0..m {
                let pt = path[i];
                if blocked_2d.contains(&pt) {
                    continue;
                }
                let prev_pt = if is_closed {
                    Some(path[(i + m - 1) % m])
                } else if i > 0 {
                    Some(path[i - 1])
                } else {
                    None
                };
                let next_pt = if is_closed {
                    Some(path[(i + 1) % m])
                } else if i + 1 < m {
                    Some(path[i + 1])
                } else {
                    None
                };

                let d_in = prev_pt.and_then(|p| Dir::from_delta(p.0 - pt.0, p.1 - pt.1));
                let d_out = next_pt.and_then(|p| Dir::from_delta(p.0 - pt.0, p.1 - pt.1));

                let (mut kind, mut rot_90) = match (d_in, d_out) {
                    (Some(a), Some(b)) => ports_to_track_kind_rot(a, b),
                    (Some(a), None) | (None, Some(a)) => {
                        let rot = if matches!(a, Dir::E | Dir::W) { 0 } else { 1 };
                        (SchematicKind::Straight, rot)
                    }
                    (None, None) => {
                        let r = rep_piece.map(|p| normalize_rot_90(p.transform.rotation)).unwrap_or(0);
                        (rep_kind, r)
                    }
                };

                // Cap open ends that originally connected to a turntable/transfer table with a Link arrow.
                // Link base (RC Rotation0, ori="north", rot_90=3) has port S (arrow points N).
                if ends_at_table && !is_closed && i == m - 1 && end_anchor.is_none() {
                    if let Some(a) = d_in {
                        kind = SchematicKind::Link;
                        rot_90 = match a {
                            Dir::S => 3, // RC Rotation0 -> port S
                            Dir::W => 0, // RC Rotation90 -> port W
                            Dir::N => 1, // RC Rotation180 -> port N
                            Dir::E => 2, // RC Rotation270 -> port E
                        };
                    }
                }

                if let Some(existing) = grid_cells.get_mut(&pt) {
                    if is_fixed_anchor_kind(existing.kind) {
                        continue;
                    }
                    if existing.kind == SchematicKind::Curve && kind == SchematicKind::Curve {
                        if curves_are_complementary(existing.rot_90, rot_90) {
                            let pair = (existing.rot_90 % 4, rot_90 % 4);
                            existing.kind = SchematicKind::DoubleCurve;
                            existing.rot_90 = if pair == (3, 1) || pair == (1, 3) { 3 } else { 0 };
                        }
                    } else if existing.kind == SchematicKind::Straight && kind == SchematicKind::Straight {
                        let e_horiz = (existing.rot_90 % 2) == 0;
                        let n_horiz = (rot_90 % 2) == 0;
                        if e_horiz != n_horiz {
                            existing.kind = SchematicKind::Crossing;
                            existing.rot_90 = 0;
                        }
                    }
                    continue;
                }

                *tk_counter += 1;
                occupied_2d.insert(pt);
                occupied_3d.insert((pt.0, pt.1, z));
                grid_cells.insert(
                    pt,
                    SchematicCell {
                        id: format!("tk_{z}_{}", *tk_counter),
                        name: format!("T{}", *tk_counter),
                        kind,
                        x: pt.0,
                        y: pt.1,
                        z,
                        rot_90,
                        address: None,
                        protocol: None,
                        inverted: false,
                        has_tunnel: any_tunnel,
                        has_bridge: any_bridge,
                    },
                );
            }
        };

        // 2. Collect all track chains first, then sort shortest-first before routing
        // so direct switch links and yard tracks claim clean paths before long outer loops.
        struct TracedChain {
            chain: Vec<(usize, Option<usize>)>,
            start_anchor: Option<((i32, i32), Dir)>,
            end_anchor: Option<((i32, i32), Dir)>,
            is_closed: bool,
            ends_at_table: bool,
            dist: i32,
        }

        let chain_manhattan = |chain: &[(usize, Option<usize>)],
                               sa: Option<((i32, i32), Dir)>,
                               ea: Option<((i32, i32), Dir)>|
         -> i32 {
            let p0 = sa.map(|(xy, d)| d.step(xy)).or_else(|| {
                let &(u, _) = chain.first()?;
                let (cx, cy) = piece_center_world(layer_pieces[u].0);
                Some(world_to_grid(cx, cy))
            });
            let p1 = ea.map(|(xy, d)| d.step(xy)).or_else(|| {
                let &(u, _) = chain.last()?;
                let (cx, cy) = piece_center_world(layer_pieces[u].0);
                Some(world_to_grid(cx, cy))
            });
            match (p0, p1) {
                (Some(a), Some(b)) => (a.0 - b.0).abs() + (a.1 - b.1).abs(),
                _ => 0,
            }
        };

        let pick_table_port = |tv: usize, near_piece: usize| -> Option<((i32, i32), Dir)> {
            let ports = table_ports.get(&tv)?;
            let (cx, cy) = piece_center_world(layer_pieces[near_piece].0);
            let (gx, gy) = world_to_grid(cx, cy);
            ports
                .iter()
                .copied()
                .min_by_key(|&(rim, dir)| {
                    let p = dir.step(rim);
                    (p.0 - gx).abs() + (p.1 - gy).abs()
                })
        };

        let mut traced_chains: Vec<TracedChain> = Vec::new();
        let mut visited_track: Vec<bool> = vec![false; n];
        let mut done_direct_pairs: HashSet<(usize, usize)> = HashSet::new();

        // 2a. Chains starting directly from a fixed anchor port (including direct anchor-to-anchor edges!).
        for u in 0..n {
            let Some(&(start_xy, s_kind, s_rot, s_swap)) = anchor_info.get(&u) else {
                continue;
            };
            for &(start_ci, first_v) in &adj[u] {
                let Some(start_dir) = anchor_port_dir(s_kind, s_rot, s_swap, start_ci) else {
                    continue;
                };
                if let Some(&(end_xy, e_kind, e_rot, e_swap)) = anchor_info.get(&first_v) {
                    let key = (u.min(first_v), u.max(first_v));
                    if done_direct_pairs.insert(key) {
                        let end_ci = adj[first_v]
                            .iter()
                            .find(|&&(_, nb)| nb == u)
                            .map(|&(ci, _)| ci)
                            .unwrap_or(0);
                        let end_anchor = anchor_port_dir(e_kind, e_rot, e_swap, end_ci)
                            .map(|d| (end_xy, d));
                        let sa = Some((start_xy, start_dir));
                        let dist = chain_manhattan(&[], sa, end_anchor);
                        traced_chains.push(TracedChain {
                            chain: Vec::new(),
                            start_anchor: sa,
                            end_anchor,
                            is_closed: false,
                            ends_at_table: false,
                            dist,
                        });
                    }
                    continue;
                }
                if visited_track[first_v] {
                    continue;
                }
                let mut chain: Vec<(usize, Option<usize>)> = Vec::new();
                let mut prev = u;
                let mut curr = first_v;
                let mut end_anchor: Option<((i32, i32), Dir)> = None;
                let mut ends_at_table = false;
                loop {
                    if visited_track[curr] {
                        break;
                    }
                    visited_track[curr] = true;
                    let entry_ci = adj[curr]
                        .iter()
                        .find(|&&(_, nb)| nb == prev)
                        .map(|&(ci, _)| ci);
                    chain.push((curr, entry_ci));

                    let next_opt = adj[curr]
                        .iter()
                        .find(|&&(ci, nb)| Some(ci) != entry_ci && nb != prev)
                        .map(|&(_, nb)| nb);
                    match next_opt {
                        Some(nxt) if anchor_info.contains_key(&nxt) => {
                            let &(exy, ek, er, es) = &anchor_info[&nxt];
                            let end_ci = adj[nxt]
                                .iter()
                                .find(|&&(_, nb)| nb == curr)
                                .map(|&(ci, _)| ci)
                                .unwrap_or(0);
                            end_anchor = anchor_port_dir(ek, er, es, end_ci).map(|d| (exy, d));
                            break;
                        }
                        Some(nxt) if !visited_track[nxt] => {
                            prev = curr;
                            curr = nxt;
                        }
                        _ => {
                            if let Some(tv) = connects_to_table[curr] {
                                if let Some(tp) = pick_table_port(tv, curr) {
                                    end_anchor = Some(tp);
                                } else {
                                    ends_at_table = true;
                                }
                            }
                            break;
                        }
                    }
                }
                let sa = Some((start_xy, start_dir));
                let dist = chain_manhattan(&chain, sa, end_anchor);
                traced_chains.push(TracedChain {
                    chain,
                    start_anchor: sa,
                    end_anchor,
                    is_closed: false,
                    ends_at_table,
                    dist,
                });
            }
        }

        // 2b. Chains starting at open ends (degree < 2 among same-layer neighbors).
        for u in 0..n {
            if anchor_info.contains_key(&u) || is_large_table_kind(layer_pieces[u].1) || visited_track[u] {
                continue;
            }
            if adj[u].len() >= 2 {
                continue;
            }
            let mut chain: Vec<(usize, Option<usize>)> = Vec::new();
            let mut prev: Option<usize> = None;
            let mut curr = u;
            let mut end_anchor: Option<((i32, i32), Dir)> = None;
            let mut ends_at_table = false;
            loop {
                if visited_track[curr] {
                    break;
                }
                visited_track[curr] = true;
                let entry_ci = prev.and_then(|p| {
                    adj[curr].iter().find(|&&(_, nb)| nb == p).map(|&(ci, _)| ci)
                });
                let eff_entry_ci = if prev.is_none() && adj[curr].len() == 1 {
                    let exit_ci = adj[curr][0].0;
                    Some(if exit_ci == 0 { 1 } else { 0 })
                } else {
                    entry_ci
                };
                chain.push((curr, eff_entry_ci));

                let next_opt = adj[curr]
                    .iter()
                    .find(|&&(_, nb)| Some(nb) != prev)
                    .map(|&(_, nb)| nb);
                match next_opt {
                    Some(nxt) if anchor_info.contains_key(&nxt) => {
                        let &(exy, ek, er, es) = &anchor_info[&nxt];
                        let end_ci = adj[nxt]
                            .iter()
                            .find(|&&(_, nb)| nb == curr)
                            .map(|&(ci, _)| ci)
                            .unwrap_or(0);
                        end_anchor = anchor_port_dir(ek, er, es, end_ci).map(|d| (exy, d));
                        break;
                    }
                    Some(nxt) if !visited_track[nxt] => {
                        prev = Some(curr);
                        curr = nxt;
                    }
                    _ => {
                        if let Some(tv) = connects_to_table[curr] {
                            if let Some(tp) = pick_table_port(tv, curr) {
                                end_anchor = Some(tp);
                            } else {
                                ends_at_table = true;
                            }
                        }
                        break;
                    }
                }
            }
            let dist = chain_manhattan(&chain, None, end_anchor);
            traced_chains.push(TracedChain {
                chain,
                start_anchor: None,
                end_anchor,
                is_closed: false,
                ends_at_table,
                dist,
            });
        }

        // 2c. Remaining unvisited track pieces form closed loops (no switches/ends).
        for u in 0..n {
            if anchor_info.contains_key(&u) || is_large_table_kind(layer_pieces[u].1) || visited_track[u] {
                continue;
            }
            let mut chain: Vec<(usize, Option<usize>)> = Vec::new();
            let mut prev: Option<usize> = None;
            let mut curr = u;
            loop {
                if visited_track[curr] {
                    break;
                }
                visited_track[curr] = true;
                let entry_ci = prev.and_then(|p| {
                    adj[curr].iter().find(|&&(_, nb)| nb == p).map(|&(ci, _)| ci)
                });
                chain.push((curr, entry_ci));

                let next_opt = adj[curr]
                    .iter()
                    .find(|&&(_, nb)| Some(nb) != prev && !anchor_info.contains_key(&nb))
                    .map(|&(_, nb)| nb);
                match next_opt {
                    Some(nxt) if !visited_track[nxt] => {
                        prev = Some(curr);
                        curr = nxt;
                    }
                    _ => break,
                }
            }
            let is_closed = chain.len() >= 3
                && adj[curr].iter().any(|&(_, nb)| nb == u);
            let dist = chain_manhattan(&chain, None, None);
            traced_chains.push(TracedChain {
                chain,
                start_anchor: None,
                end_anchor: None,
                is_closed,
                ends_at_table: false,
                dist,
            });
        }

        traced_chains.sort_by_key(|tc| (tc.chain.len(), tc.dist));
        for tc in &traced_chains {
            rasterize_chain(
                &tc.chain,
                tc.start_anchor,
                tc.end_anchor,
                tc.is_closed,
                tc.ends_at_table,
                &mut grid_cells,
                &mut occupied_2d,
                &mut occupied_3d,
                &mut tk_counter,
            );
        }

        // 2d. Mark cross-layer ramp/link connectors (pieces connected to another layer z2 != z).
        for &(piece, _) in &layer_pieces {
            for conn in &piece.connectors {
                if let Some(ref cref) = conn.connected_to {
                    if let Some(&other_z) = piece_layer_z.get(cref.piece_id.as_str()) {
                        if other_z != z {
                            let pt = world_to_grid(conn.x, conn.y);
                            let back_dir = angle_to_dir(conn.angle + 180.0);
                            let link_rot_for_dir = |d: Dir| match d {
                                Dir::S => 3, // RC Rotation0 -> port S
                                Dir::W => 0, // RC Rotation90 -> port W
                                Dir::N => 1, // RC Rotation180 -> port N
                                Dir::E => 2, // RC Rotation270 -> port E
                            };
                            let nb_dir = [Dir::N, Dir::E, Dir::S, Dir::W]
                                .into_iter()
                                .find(|&d| {
                                    let np = d.step(pt);
                                    grid_cells.get(&np).map(|c| {
                                        if c.kind == SchematicKind::Straight {
                                            (c.rot_90 % 2 == 0) == d.is_horizontal()
                                        } else if c.kind == SchematicKind::Curve {
                                            let (p1, p2) = curve_ports(c.rot_90);
                                            p1 == d.opposite() || p2 == d.opposite()
                                        } else {
                                            false
                                        }
                                    }).unwrap_or(false)
                                });
                            let eff_rot = link_rot_for_dir(nb_dir.unwrap_or(back_dir));
                            if let Some(cell) = grid_cells.get_mut(&pt) {
                                if cell.kind == SchematicKind::Straight {
                                    cell.kind = SchematicKind::Link;
                                    cell.rot_90 = eff_rot;
                                }
                            } else {
                                tk_counter += 1;
                                occupied_2d.insert(pt);
                                occupied_3d.insert((pt.0, pt.1, z));
                                grid_cells.insert(
                                    pt,
                                    SchematicCell {
                                        id: format!("lk_{z}_{tk_counter}"),
                                        name: format!("L{tk_counter}"),
                                        kind: SchematicKind::Link,
                                        x: pt.0,
                                        y: pt.1,
                                        z,
                                        rot_90: eff_rot,
                                        address: None,
                                        protocol: None,
                                        inverted: false,
                                        has_tunnel: false,
                                        has_bridge: false,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }

        // Deterministic ordering of emitted cells for this layer.
        let mut sorted_cells: Vec<SchematicCell> = grid_cells.into_values().collect();
        sorted_cells.sort_by_key(|c| (c.y, c.x));
        cells.extend(sorted_cells);

        // 3. Emit companion signal / feedback cells for pieces marked with them.
        for &(piece, _) in &layer_pieces {
            let (cx, cy) = piece_center_world(piece);
            let (gx, gy) = world_to_grid(cx, cy);
            let rot_90 = normalize_rot_90(piece.transform.rotation);

            if piece.has_signal == Some(true) {
                sg_counter += 1;
                let (sx, sy) = find_free_cell(&occupied_3d, gx, (gy - 1).max(0), z);
                occupied_3d.insert((sx, sy, z));
                cells.push(SchematicCell {
                    id: format!("sg_{sg_counter}"),
                    name: format!("S{sg_counter}"),
                    kind: SchematicKind::Signal,
                    x: sx,
                    y: sy,
                    z,
                    rot_90,
                    address: None,
                    protocol: piece.decoder_protocol.clone(),
                    inverted: false,
                    has_tunnel: false,
                    has_bridge: false,
                });
            }

            if piece.is_isolator == Some(true) {
                fb_counter += 1;
                let (fx, fy) = find_free_cell(&occupied_3d, gx, gy + 1, z);
                occupied_3d.insert((fx, fy, z));
                cells.push(SchematicCell {
                    id: format!("fb_{fb_counter}"),
                    name: format!("RM{fb_counter}"),
                    kind: SchematicKind::Feedback,
                    x: fx,
                    y: fy,
                    z,
                    rot_90,
                    address: None,
                    protocol: None,
                    inverted: false,
                    has_tunnel: false,
                    has_bridge: false,
                });
            }
        }
    }

    SchematicPlan {
        title: if layout.name.trim().is_empty() {
            "RailBench Layout".into()
        } else {
            layout.name.clone()
        },
        scale: if layout.scale.trim().is_empty() {
            "H0".into()
        } else {
            layout.scale.clone()
        },
        layers,
        cells,
    }
}

fn find_catalog_entry_for_kind<'a>(
    catalogs: &'a [Catalog],
    scale: &str,
    target_kind: &str,
) -> Option<&'a CatalogEntry> {
    // Prefer a catalog matching the target scale, then fall back to any catalog.
    let scale_upper = scale.trim().to_ascii_uppercase();
    for pass in 0..2 {
        for cat in catalogs {
            if pass == 0 && cat.scale.trim().to_ascii_uppercase() != scale_upper {
                continue;
            }
            if let Some(entry) = cat
                .entries
                .iter()
                .find(|e| e.kind.eq_ignore_ascii_case(target_kind) && !is_road_id(catalogs, &e.id))
            {
                return Some(entry);
            }
        }
    }
    None
}

/// Converts a neutral `SchematicPlan` (e.g. imported from Rocrail `plan.xml` or Maerklin `.cs2`)
/// into a RailBench `Layout` using catalog pieces for the requested scale.
pub fn schematic_to_layout(plan: &SchematicPlan, catalogs: &[Catalog], scale: &str) -> Layout {
    let eff_scale = if scale.trim().is_empty() {
        if plan.scale.trim().is_empty() {
            "H0"
        } else {
            plan.scale.as_str()
        }
    } else {
        scale
    };

    let straight_entry = find_catalog_entry_for_kind(catalogs, eff_scale, "straight");
    let step_mm = straight_entry
        .and_then(|e| e.length)
        .filter(|l| *l > 20.0)
        .unwrap_or_else(|| default_cell_mm_for_scale(eff_scale));

    let mut z_to_layer_id: BTreeMap<i32, String> = BTreeMap::new();
    let mut layers: Vec<Layer> = Vec::new();
    for (idx, sl) in plan.layers.iter().enumerate() {
        let lid = if sl.id.trim().is_empty() {
            format!("layer-{}", idx + 1)
        } else {
            sl.id.clone()
        };
        z_to_layer_id.insert(sl.z, lid.clone());
        layers.push(Layer {
            id: lid,
            name: sl.name.clone(),
            color: None,
            visible: true,
            locked: false,
            height_mm: Some((sl.z as f64) * 90.0),
            wood_plate_mode: None,
            wood_plate_thickness_mm: None,
            wood_plate_style: None,
            plates: None,
            terrain_field: None,
        });
    }
    if layers.is_empty() {
        z_to_layer_id.insert(0, "layer-1".into());
        layers.push(Layer {
            id: "layer-1".into(),
            name: "Ebene 1".into(),
            color: None,
            visible: true,
            locked: false,
            height_mm: Some(0.0),
            wood_plate_mode: None,
            wood_plate_thickness_mm: None,
            wood_plate_style: None,
            plates: None,
            terrain_field: None,
        });
    }

    let mut pieces: Vec<TrackPiece> = Vec::new();
    for (idx, cell) in plan.cells.iter().enumerate() {
        let kind_key = match cell.kind {
            SchematicKind::Straight | SchematicKind::Link | SchematicKind::Signal | SchematicKind::Feedback | SchematicKind::Turntable | SchematicKind::TransferTable => "straight",
            SchematicKind::Curve | SchematicKind::DoubleCurve => "curve",
            SchematicKind::TurnoutLeft => "turnout-left",
            SchematicKind::TurnoutRight => "turnout-right",
            SchematicKind::ThreeWay => "three-way",
            SchematicKind::Crossing => "crossing",
            SchematicKind::DoubleSlip => "double-slip",
            SchematicKind::Buffer => "buffer",
        };
        let entry = find_catalog_entry_for_kind(catalogs, eff_scale, kind_key)
            .or(straight_entry);
        let Some(entry) = entry else {
            continue;
        };

        let lid = z_to_layer_id
            .get(&cell.z)
            .cloned()
            .unwrap_or_else(|| layers[0].id.clone());
        let tr = Transform {
            x: (cell.x as f64) * step_mm,
            y: (cell.y as f64) * step_mm,
            rotation: ((cell.rot_90 % 4) as f64) * 90.0,
        };
        let pid = if cell.id.trim().is_empty() {
            format!("imp-{}", idx + 1)
        } else {
            cell.id.clone()
        };
        let mut piece = create_piece(pid, entry, tr, Some(lid));
        if !cell.name.trim().is_empty() {
            piece.custom_name = Some(cell.name.clone());
        }
        if let Some(addr) = cell.address {
            piece.has_decoder = Some(true);
            piece.decoder_address = Some(addr);
        }
        if cell.protocol.is_some() {
            piece.decoder_protocol = cell.protocol.clone();
        }
        if cell.kind == SchematicKind::Signal {
            piece.has_signal = Some(true);
        }
        if cell.kind == SchematicKind::Feedback {
            piece.is_isolator = Some(true);
        }
        if cell.has_tunnel {
            piece.has_tunnel = Some(true);
        }
        if cell.has_bridge {
            piece.has_bridge = Some(true);
        }
        pieces.push(piece);
    }

    let active_layer_id = layers.first().map(|l| l.id.clone());
    let mut layout = Layout {
        name: plan.title.clone(),
        scale: eff_scale.to_string(),
        pieces,
        models: None,
        feed_voltage: Some(16.0),
        catenary_feed_voltage: None,
        catenary_circuit_mode: None,
        loco_current_ma: None,
        loco_count: None,
        train_current_amps: None,
        turnout_lantern_current_ma: None,
        turnout_decoder_current_ma: None,
        layers: Some(layers),
        active_layer_id,
        baseboard: None,
        baseboards: None,
        terrain_field: None,
        simulation: None,
        background_image: None,
    };
    update_layout_connections(&mut layout, 4.0, 35.0, 1.0);
    layout
}
