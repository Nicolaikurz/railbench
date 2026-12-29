use std::collections::{BTreeMap, HashMap, HashSet};

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchematicKind {
    Straight,
    Curve,
    TurnoutLeft,
    TurnoutRight,
    ThreeWay,
    Crossing,
    DoubleSlip,
    Buffer,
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
    // Chosen around half a standard straight piece so parallel tracks (e.g. 64–77 mm in H0)
    // separate cleanly onto adjacent schematic grid rows while keeping layouts compact.
    match scale.trim().to_ascii_uppercase().as_str() {
        "Z" => 40.0,
        "N" => 55.0,
        "TT" => 75.0,
        "0" | "O" => 135.0,
        "G" => 170.0,
        _ => 90.0, // H0 default
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    )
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

/// Appends a clean 45° diagonal (alternating 1 step X, 1 step Y) for `min(|dx|, |dy|)`
/// followed by a straight orthogonal run to `target`.
/// Automatically flips X-first vs Y-first when the preferred elbow cell is already occupied
/// so parallel 45° diagonals stay continuous and never collide.
fn append_diag45_then_straight(
    path: &mut Vec<(i32, i32)>,
    target: (i32, i32),
    prefer_x_first: bool,
    occupied: &HashSet<(i32, i32)>,
) {
    let Some(&(mut cx, mut cy)) = path.last() else {
        path.push(target);
        return;
    };
    let mut rem_x = (target.0 - cx).abs();
    let mut rem_y = (target.1 - cy).abs();
    let sx = (target.0 - cx).signum();
    let sy = (target.1 - cy).signum();
    let diag_steps = rem_x.min(rem_y);

    // Pick a consistent elbow side (X-first vs Y-first) for the whole 45° diagonal
    // by counting collisions on both sides.
    let mut x_first = prefer_x_first;
    if diag_steps > 0 {
        let mut coll_x = 0usize;
        let mut coll_y = 0usize;
        for step in 0..diag_steps {
            let bx = cx + sx * step;
            let by = cy + sy * step;
            if occupied.contains(&(bx + sx, by)) {
                coll_x += 1;
            }
            if occupied.contains(&(bx, by + sy)) {
                coll_y += 1;
            }
        }
        if coll_x != coll_y {
            x_first = coll_x < coll_y;
        }
    }

    for _ in 0..diag_steps {
        if x_first {
            cx += sx;
            path.push((cx, cy));
            cy += sy;
            path.push((cx, cy));
        } else {
            cy += sy;
            path.push((cx, cy));
            cx += sx;
            path.push((cx, cy));
        }
        rem_x -= 1;
        rem_y -= 1;
    }
    while rem_x > 0 {
        cx += sx;
        path.push((cx, cy));
        rem_x -= 1;
    }
    while rem_y > 0 {
        cy += sy;
        path.push((cx, cy));
        rem_y -= 1;
    }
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
    // Walk 1-to-3 piece dead-end stubs hanging directly off a turntable and ending at a buffer/open end.
    let mut skip_ids: HashSet<&str> = turntable_ids.clone();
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

        let n = layer_pieces.len();
        let mut id_to_idx: HashMap<&str, usize> = HashMap::with_capacity(n);
        for (i, (p, _)) in layer_pieces.iter().enumerate() {
            id_to_idx.insert(p.id.as_str(), i);
        }

        // Build same-layer adjacency: adj[u] = Vec<(connector_idx_on_u, neighbor_idx)>
        let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
        for (u, (piece, _)) in layer_pieces.iter().enumerate() {
            for (ci, conn) in piece.connectors.iter().enumerate() {
                if let Some(ref cref) = conn.connected_to {
                    if let Some(&v) = id_to_idx.get(cref.piece_id.as_str()) {
                        if v != u {
                            adj[u].push((ci, v));
                        }
                    }
                }
            }
        }

        let mut occupied_3d: HashSet<(i32, i32, i32)> = HashSet::new();
        let mut occupied_2d: HashSet<(i32, i32)> = HashSet::new();
        let mut grid_cells: HashMap<(i32, i32), SchematicCell> = HashMap::new();
        let mut anchor_pos: HashMap<usize, (i32, i32)> = HashMap::new();

        // 1. Place all fixed anchor nodes (switches, crossings, buffers) first.
        for (u, &(piece, kind)) in layer_pieces.iter().enumerate() {
            if !is_fixed_anchor_kind(kind) {
                continue;
            }
            let (cx, cy) = piece_center_world(piece);
            let (rx, ry) = world_to_grid(cx, cy);
            let (gx, gy) = find_free_cell(&occupied_3d, rx, ry, z);
            occupied_3d.insert((gx, gy, z));
            occupied_2d.insert((gx, gy));
            anchor_pos.insert(u, (gx, gy));

            let (eff_kind, rot_90, inverted) = resolve_anchor_kind_rot_inv(piece, kind);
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

        // Helper to rasterize a traced chain of track pieces onto the 4-connected grid.
        // Curves are simplified into clean rectangular 90°/180° corners (1 curve tile per corner)
        // and diagonal track sections use clean 45° diagonals.
        let rasterize_chain = |chain: &[(usize, Option<usize>)],
                               start_anchor: Option<(i32, i32)>,
                               end_anchor: Option<(i32, i32)>,
                               is_closed: bool,
                               grid_cells: &mut HashMap<(i32, i32), SchematicCell>,
                               occupied_2d: &mut HashSet<(i32, i32)>,
                               occupied_3d: &mut HashSet<(i32, i32, i32)>,
                               tk_counter: &mut u32| {
            if chain.is_empty() {
                return;
            }

            // Build clean schematic path by grouping consecutive Curve vs Straight runs.
            let mut path: Vec<(i32, i32)> = Vec::new();
            if let Some(sp) = start_anchor {
                path.push(sp);
            }

            let mut idx = 0usize;
            while idx < chain.len() {
                let run_kind = layer_pieces[chain[idx].0].1;
                let run_start = idx;
                while idx < chain.len() && layer_pieces[chain[idx].0].1 == run_kind {
                    idx += 1;
                }
                let run = &chain[run_start..idx];

                let first_piece = layer_pieces[run[0].0].0;
                let last_piece = layer_pieces[run[run.len() - 1].0].0;

                let (start_pt, dir_in) = if first_piece.connectors.len() >= 2 {
                    let ci = run[0].1.unwrap_or(0).min(1);
                    let c_in = &first_piece.connectors[ci];
                    // Connector angle points outward from the piece; traveling INTO the piece is +180°.
                    (world_to_grid(c_in.x, c_in.y), angle_to_dir(c_in.angle + 180.0))
                } else {
                    let (cx, cy) = piece_center_world(first_piece);
                    (world_to_grid(cx, cy), angle_to_dir(first_piece.transform.rotation))
                };

                let (end_pt, dir_out) = if last_piece.connectors.len() >= 2 {
                    let ci = run[run.len() - 1].1.unwrap_or(0).min(1);
                    let co = 1 - ci;
                    let c_out = &last_piece.connectors[co];
                    (world_to_grid(c_out.x, c_out.y), angle_to_dir(c_out.angle))
                } else {
                    let (cx, cy) = piece_center_world(last_piece);
                    (world_to_grid(cx, cy), angle_to_dir(last_piece.transform.rotation))
                };

                if path.is_empty() {
                    path.push(start_pt);
                } else if path.last() != Some(&start_pt) {
                    let prefer_x = matches!(dir_in, Dir::E | Dir::W);
                    append_diag45_then_straight(&mut path, start_pt, prefer_x, occupied_2d);
                }
                let cur_start = *path.last().unwrap_or(&start_pt);

                if run_kind == SchematicKind::Curve {
                    // Compute bounding box of all pieces in this curve run to find the loop apex.
                    let mut min_gx = cur_start.0.min(end_pt.0);
                    let mut max_gx = cur_start.0.max(end_pt.0);
                    let mut min_gy = cur_start.1.min(end_pt.1);
                    let mut max_gy = cur_start.1.max(end_pt.1);
                    for &(u, _) in run {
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

                    let is_180 = matches!(
                        (dir_in, dir_out),
                        (Dir::E, Dir::W) | (Dir::W, Dir::E) | (Dir::N, Dir::S) | (Dir::S, Dir::N)
                    );
                    let is_90 = matches!(
                        (dir_in, dir_out),
                        (Dir::E | Dir::W, Dir::N | Dir::S) | (Dir::N | Dir::S, Dir::E | Dir::W)
                    );

                    if is_180 {
                        // Clean rectangular U-turn: 2 sharp 90° corners at the outer apex.
                        let (c1, c2) = match dir_in {
                            Dir::E => ((max_gx, cur_start.1), (max_gx, end_pt.1)),
                            Dir::W => ((min_gx, cur_start.1), (min_gx, end_pt.1)),
                            Dir::S => ((cur_start.0, max_gy), (end_pt.0, max_gy)),
                            Dir::N => ((cur_start.0, min_gy), (end_pt.0, min_gy)),
                        };
                        append_manhattan_steps(&mut path, c1, occupied_2d);
                        append_manhattan_steps(&mut path, c2, occupied_2d);
                        append_manhattan_steps(&mut path, end_pt, occupied_2d);
                    } else if is_90 {
                        // Clean rectangular 90° corner: 1 curve tile at the corner.
                        let corner = if matches!(dir_in, Dir::E | Dir::W) {
                            (end_pt.0, cur_start.1)
                        } else {
                            (cur_start.0, end_pt.1)
                        };
                        append_manhattan_steps(&mut path, corner, occupied_2d);
                        append_manhattan_steps(&mut path, end_pt, occupied_2d);
                    } else {
                        // Same entry & exit direction (S-curve / parallel jog): clean 45° diagonal.
                        let prefer_x = matches!(dir_in, Dir::E | Dir::W);
                        append_diag45_then_straight(&mut path, end_pt, prefer_x, occupied_2d);
                    }
                } else {
                    // Straight run: either pure horizontal/vertical or clean 45° diagonal.
                    let dx = (end_pt.0 - cur_start.0).abs();
                    let dy = (end_pt.1 - cur_start.1).abs();
                    if dx == 0 || dy == 0 {
                        append_manhattan_steps(&mut path, end_pt, occupied_2d);
                    } else {
                        let prefer_x = matches!(dir_in, Dir::E | Dir::W);
                        append_diag45_then_straight(&mut path, end_pt, prefer_x, occupied_2d);
                    }
                }
            }

            if let Some(ep) = end_anchor {
                if path.last() != Some(&ep) {
                    let cur = *path.last().unwrap_or(&ep);
                    let prefer_x = (ep.0 - cur.0).abs() >= (ep.1 - cur.1).abs();
                    append_diag45_then_straight(&mut path, ep, prefer_x, occupied_2d);
                }
            }
            if is_closed && path.len() >= 2 {
                let first = path[0];
                append_manhattan_steps(&mut path, first, occupied_2d);
            }
            let path = simplify_grid_path(path, is_closed);
            let m = path.len();
            if m == 0 {
                return;
            }

            let rep_piece = layer_pieces[chain[0].0].0;
            let rep_kind = layer_pieces[chain[0].0].1;
            let any_tunnel = chain.iter().any(|&(u, _)| layer_pieces[u].0.has_tunnel == Some(true));
            let any_bridge = chain.iter().any(|&(u, _)| layer_pieces[u].0.has_bridge == Some(true));

            for i in 0..m {
                let pt = path[i];
                if grid_cells.contains_key(&pt) {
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

                let (kind, rot_90) = match (d_in, d_out) {
                    (Some(a), Some(b)) => ports_to_track_kind_rot(a, b),
                    (Some(a), None) | (None, Some(a)) => {
                        let rot = if matches!(a, Dir::E | Dir::W) { 0 } else { 1 };
                        (SchematicKind::Straight, rot)
                    }
                    (None, None) => (rep_kind, normalize_rot_90(rep_piece.transform.rotation)),
                };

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

        // 2. Trace open track chains (starting at fixed anchors or open ends).
        let mut visited_track: Vec<bool> = vec![false; n];

        // 2a. Chains starting directly from a fixed anchor port.
        for u in 0..n {
            if !is_fixed_anchor_kind(layer_pieces[u].1) {
                continue;
            }
            let Some(&start_xy) = anchor_pos.get(&u) else {
                continue;
            };
            for &(_, first_v) in &adj[u] {
                if is_fixed_anchor_kind(layer_pieces[first_v].1) || visited_track[first_v] {
                    continue;
                }
                let mut chain: Vec<(usize, Option<usize>)> = Vec::new();
                let mut prev = u;
                let mut curr = first_v;
                let mut end_xy: Option<(i32, i32)> = None;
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
                        Some(nxt) if is_fixed_anchor_kind(layer_pieces[nxt].1) => {
                            end_xy = anchor_pos.get(&nxt).copied();
                            break;
                        }
                        Some(nxt) if !visited_track[nxt] => {
                            prev = curr;
                            curr = nxt;
                        }
                        _ => break,
                    }
                }
                rasterize_chain(
                    &chain,
                    Some(start_xy),
                    end_xy,
                    false,
                    &mut grid_cells,
                    &mut occupied_2d,
                    &mut occupied_3d,
                    &mut tk_counter,
                );
            }
        }

        // 2b. Chains starting at open ends (degree < 2 among same-layer neighbors).
        for u in 0..n {
            if is_fixed_anchor_kind(layer_pieces[u].1) || visited_track[u] {
                continue;
            }
            if adj[u].len() >= 2 {
                continue;
            }
            let mut chain: Vec<(usize, Option<usize>)> = Vec::new();
            let mut prev: Option<usize> = None;
            let mut curr = u;
            let mut end_xy: Option<(i32, i32)> = None;
            loop {
                if visited_track[curr] {
                    break;
                }
                visited_track[curr] = true;
                let entry_ci = prev.and_then(|p| {
                    adj[curr].iter().find(|&&(_, nb)| nb == p).map(|&(ci, _)| ci)
                });
                // For the very first piece of an open end, exit through its only connected port.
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
                    Some(nxt) if is_fixed_anchor_kind(layer_pieces[nxt].1) => {
                        end_xy = anchor_pos.get(&nxt).copied();
                        break;
                    }
                    Some(nxt) if !visited_track[nxt] => {
                        prev = Some(curr);
                        curr = nxt;
                    }
                    _ => break,
                }
            }
            rasterize_chain(
                &chain,
                None,
                end_xy,
                false,
                &mut grid_cells,
                &mut occupied_2d,
                &mut occupied_3d,
                &mut tk_counter,
            );
        }

        // 2c. Remaining unvisited track pieces form closed loops (no switches/ends).
        for u in 0..n {
            if is_fixed_anchor_kind(layer_pieces[u].1) || visited_track[u] {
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
                    .find(|&&(_, nb)| Some(nb) != prev && !is_fixed_anchor_kind(layer_pieces[nb].1))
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
            rasterize_chain(
                &chain,
                None,
                None,
                is_closed,
                &mut grid_cells,
                &mut occupied_2d,
                &mut occupied_3d,
                &mut tk_counter,
            );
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
            SchematicKind::Straight | SchematicKind::Signal | SchematicKind::Feedback => "straight",
            SchematicKind::Curve => "curve",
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
