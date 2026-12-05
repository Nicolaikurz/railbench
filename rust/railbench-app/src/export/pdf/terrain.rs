use std::collections::HashMap;
use std::fmt::Write as _;

use railbench_core::types::{BaseboardConfig, Layout, Vec2};

use crate::board_tools::get_baseboards_slice;
use crate::canvas2d::{
    build_ground_map_2d, build_heightfield_map_2d, build_mountain_map_2d, CachedGroundMap2D,
    CachedHeightfieldMap2D, CachedMountainMap2D,
};
use crate::export::BlueprintExportOptions;

pub(super) struct PdfTerrainMaps {
    has_layers: bool,
    layer_visible: HashMap<String, bool>,
    layout_heightfield: Option<CachedHeightfieldMap2D>,
    layer_heightfields: Vec<(String, bool, CachedHeightfieldMap2D)>,
    ground_maps: Vec<(String, String, CachedGroundMap2D)>,
    mountain_maps: Vec<(String, String, CachedMountainMap2D)>,
}

impl PdfTerrainMaps {
    pub(super) fn build(layout: &Layout) -> Self {
        let enabled_boards: Vec<BaseboardConfig> = get_baseboards_slice(layout)
            .into_iter()
            .filter(|b| b.enabled)
            .collect();

        let has_layers = layout.layers.as_ref().is_some_and(|ls| !ls.is_empty());
        let mut layer_visible = HashMap::new();
        let mut layer_heightfields = Vec::new();

        if let Some(layers) = &layout.layers {
            let mut sorted: Vec<_> = layers.iter().collect();
            sorted.sort_by(|a, b| {
                a.height_mm
                    .unwrap_or(0.0)
                    .partial_cmp(&b.height_mm.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for lay in sorted {
                layer_visible.insert(lay.id.clone(), lay.visible);
                if let Some(ref hf) = lay.terrain_field {
                    let support_polys = crate::terrain_tools::collect_terrain_support_polygons(
                        layout,
                        Some(lay.id.as_str()),
                        &enabled_boards,
                    );
                    layer_heightfields.push((
                        lay.id.clone(),
                        lay.visible,
                        build_heightfield_map_2d(hf, &support_polys),
                    ));
                }
            }
        }

        let layout_heightfield = layout.terrain_field.as_ref().map(|hf| {
            let support_polys = crate::terrain_tools::collect_terrain_support_polygons(
                layout,
                None,
                &enabled_boards,
            );
            build_heightfield_map_2d(hf, &support_polys)
        });

        let mut ground_maps = Vec::new();
        let mut mountain_maps = Vec::new();
        if let Some(models) = &layout.models {
            for m in models {
                let bid = m.builtin_id.as_deref();
                if bid != Some("ground-terrain") && bid != Some("mountain") {
                    continue;
                }
                let lid = m.layer_id.as_deref().unwrap_or("layer-1").to_string();
                let support_polys = crate::terrain_tools::collect_terrain_support_polygons(
                    layout,
                    m.layer_id.as_deref(),
                    &enabled_boards,
                );
                if bid == Some("ground-terrain") {
                    let gtype = m
                        .ground_terrain_type
                        .as_deref()
                        .unwrap_or("hill")
                        .to_string();
                    ground_maps.push((lid, gtype, build_ground_map_2d(m, &support_polys)));
                } else {
                    let style = m.mountain_style.as_deref().unwrap_or("alpine").to_string();
                    mountain_maps.push((lid, style, build_mountain_map_2d(m, &support_polys)));
                }
            }
        }

        Self {
            has_layers,
            layer_visible,
            layout_heightfield,
            layer_heightfields,
            ground_maps,
            mountain_maps,
        }
    }

    fn should_draw_layer(&self, layer_id: &str, filter_layer_id: Option<&str>) -> bool {
        if let Some(flid) = filter_layer_id {
            flid == layer_id
        } else {
            self.layer_visible.get(layer_id).copied().unwrap_or(true)
        }
    }

    /// Returns `(feature_count, max_peak_mm, top_peaks_mm)` across visible terrain layers.
    pub(super) fn summary(&self) -> (usize, f64, Vec<f64>) {
        let mut count = self.ground_maps.len() + self.mountain_maps.len();
        if !self.has_layers && self.layout_heightfield.is_some() {
            count += 1;
        }
        count += self.layer_heightfields.iter().filter(|(_, vis, _)| *vis).count();
        let mut peaks: Vec<f64> = self
            .mountain_maps
            .iter()
            .flat_map(|(_, _, mm)| mm.peaks.iter().map(|&(_, ph)| ph))
            .collect();
        peaks.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let max_peak = peaks.first().copied().unwrap_or(0.0);
        (count, max_peak, peaks)
    }
}

fn blend_over_white(r: u8, g: u8, b: u8, alpha: f64, monochrome: bool) -> (f64, f64, f64) {
    let a = alpha.clamp(0.0, 1.0);
    let or = 1.0 - a + a * (r as f64 / 255.0);
    let og = 1.0 - a + a * (g as f64 / 255.0);
    let ob = 1.0 - a + a * (b as f64 / 255.0);
    if monochrome {
        let lum = (0.299 * or + 0.587 * og + 0.114 * ob).clamp(0.08, 0.98);
        (lum, lum, lum)
    } else {
        (or, og, ob)
    }
}

fn quad_in_view(pts: &[Vec2; 4], vb: (f64, f64, f64, f64)) -> bool {
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for p in pts {
        x0 = x0.min(p.x);
        x1 = x1.max(p.x);
        y0 = y0.min(p.y);
        y1 = y1.max(p.y);
    }
    x1 >= vb.0 && x0 <= vb.1 && y1 >= vb.2 && y0 <= vb.3
}

fn seg_in_view(a: Vec2, b: Vec2, vb: (f64, f64, f64, f64)) -> bool {
    a.x.max(b.x) >= vb.0
        && a.x.min(b.x) <= vb.1
        && a.y.max(b.y) >= vb.2
        && a.y.min(b.y) <= vb.3
}

fn flush_quads(
    s: &mut String,
    quads: &[&[Vec2; 4]],
    rgb: (f64, f64, f64),
    to_pdf: &impl Fn(f64, f64) -> (f64, f64),
) {
    if quads.is_empty() {
        return;
    }
    let _ = writeln!(s, "{:.3} {:.3} {:.3} rg", rgb.0, rgb.1, rgb.2);
    for pts in quads {
        let p0 = to_pdf(pts[0].x, pts[0].y);
        let p1 = to_pdf(pts[1].x, pts[1].y);
        let p2 = to_pdf(pts[2].x, pts[2].y);
        let p3 = to_pdf(pts[3].x, pts[3].y);
        let _ = writeln!(
            s,
            "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l {:.2} {:.2} l h",
            p0.0, p0.1, p1.0, p1.1, p2.0, p2.1, p3.0, p3.1
        );
    }
    let _ = writeln!(s, "f");
}

fn flush_segments(
    s: &mut String,
    segs: &[(Vec2, Vec2)],
    rgb: (f64, f64, f64),
    line_w: f64,
    to_pdf: &impl Fn(f64, f64) -> (f64, f64),
) {
    if segs.is_empty() {
        return;
    }
    let _ = writeln!(
        s,
        "1 J {:.3} {:.3} {:.3} RG {line_w:.2} w",
        rgb.0, rgb.1, rgb.2
    );
    for &(a, b) in segs {
        let pa = to_pdf(a.x, a.y);
        let pb = to_pdf(b.x, b.y);
        let _ = writeln!(s, "{:.2} {:.2} m {:.2} {:.2} l", pa.0, pa.1, pb.0, pb.1);
    }
    let _ = writeln!(s, "S");
}

fn write_heightfield_map(
    s: &mut String,
    hf_map: &CachedHeightfieldMap2D,
    monochrome: bool,
    view_bounds: (f64, f64, f64, f64),
    to_pdf: &impl Fn(f64, f64) -> (f64, f64),
) {
    let mut color_buckets: HashMap<(u8, u8, u8, u8), Vec<[Vec2; 4]>> = HashMap::new();
    for &(pts, col) in &hf_map.quads {
        if !quad_in_view(&pts, view_bounds) {
            continue;
        }
        // Color32 in build_heightfield_map_2d uses from_rgba_unmultiplied -> reconstruct unmultiplied RGBA
        let [r, g, b, a] = col.to_srgba_unmultiplied();
        color_buckets
            .entry((r, g, b, a))
            .or_default()
            .push(pts);
    }
    // Sort bucket keys deterministically so PDF output is stable across runs
    let mut keys: Vec<_> = color_buckets.keys().copied().collect();
    keys.sort_unstable();
    for k in keys {
        let list = &color_buckets[&k];
        let alpha = (k.3 as f64 / 255.0 * 1.45).clamp(0.10, 0.42);
        let rgb = blend_over_white(k.0, k.1, k.2, alpha, monochrome);
        let refs: Vec<&[Vec2; 4]> = list.iter().collect();
        flush_quads(s, &refs, rgb, to_pdf);
    }

    let ripples: Vec<(Vec2, Vec2)> = hf_map
        .water_ripples
        .iter()
        .copied()
        .filter(|&(a, b)| seg_in_view(a, b, view_bounds))
        .collect();
    let rip_col = blend_over_white(56, 189, 248, 0.72, monochrome);
    flush_segments(s, &ripples, rip_col, 0.55, to_pdf);

    let mut sub_segs = Vec::new();
    let mut idx_segs = Vec::new();
    for &(a, b, is_idx) in &hf_map.contour_segs {
        if !seg_in_view(a, b, view_bounds) {
            continue;
        }
        if is_idx {
            idx_segs.push((a, b));
        } else {
            sub_segs.push((a, b));
        }
    }
    let sub_col = blend_over_white(146, 108, 56, 0.52, monochrome);
    let idx_col = blend_over_white(120, 82, 38, 0.85, monochrome);
    flush_segments(s, &sub_segs, sub_col, 0.42, to_pdf);
    flush_segments(s, &idx_segs, idx_col, 0.78, to_pdf);
}

fn ground_palette_for_pdf(
    gtype: &str,
    monochrome: bool,
) -> ([(f64, f64, f64); 3], (f64, f64, f64)) {
    let (bands_rgba, edge_rgba) = match gtype {
        "water" => (
            [
                (14, 165, 233, 0.20),
                (2, 132, 199, 0.25),
                (3, 105, 161, 0.30),
            ],
            (2, 132, 199, 0.85),
        ),
        "sand" => (
            [
                (214, 185, 124, 0.24),
                (226, 202, 148, 0.28),
                (237, 219, 173, 0.32),
            ],
            (161, 130, 74, 0.85),
        ),
        "dirt" => (
            [
                (107, 76, 48, 0.22),
                (124, 89, 57, 0.26),
                (142, 103, 68, 0.30),
            ],
            (92, 64, 40, 0.85),
        ),
        _ => (
            [
                (77, 124, 15, 0.18),
                (92, 148, 18, 0.22),
                (112, 174, 24, 0.26),
            ],
            (77, 124, 15, 0.85),
        ),
    };
    (
        bands_rgba.map(|(r, g, b, a)| blend_over_white(r, g, b, a, monochrome)),
        blend_over_white(edge_rgba.0, edge_rgba.1, edge_rgba.2, edge_rgba.3, monochrome),
    )
}

fn write_ground_map(
    s: &mut String,
    gm: &CachedGroundMap2D,
    gtype: &str,
    monochrome: bool,
    view_bounds: (f64, f64, f64, f64),
    to_pdf: &impl Fn(f64, f64) -> (f64, f64),
) {
    let (bands, edge_col) = ground_palette_for_pdf(gtype, monochrome);

    for (band_idx, &rgb) in bands.iter().enumerate() {
        let refs: Vec<&[Vec2; 4]> = gm
            .quads
            .iter()
            .filter(|(pts, bd)| *bd as usize == band_idx && quad_in_view(pts, view_bounds))
            .map(|(pts, _)| pts)
            .collect();
        flush_quads(s, &refs, rgb, to_pdf);
    }

    let edges: Vec<(Vec2, Vec2)> = gm
        .contour_segs
        .iter()
        .copied()
        .filter(|&(a, b)| seg_in_view(a, b, view_bounds))
        .collect();
    flush_segments(s, &edges, edge_col, 0.72, to_pdf);

    if gtype == "water" && !gm.ripple_segs.is_empty() {
        let ripples: Vec<(Vec2, Vec2)> = gm
            .ripple_segs
            .iter()
            .copied()
            .filter(|&(a, b)| seg_in_view(a, b, view_bounds))
            .collect();
        let rip_col = blend_over_white(56, 189, 248, 0.75, monochrome);
        flush_segments(s, &ripples, rip_col, 0.60, to_pdf);
    }
}

fn mountain_palette_for_pdf(
    style: &str,
    monochrome: bool,
) -> ([(f64, f64, f64); 4], (f64, f64, f64), (f64, f64, f64), (f64, f64, f64)) {
    let scale_alpha = |raw_a: u8| -> f64 { (raw_a as f64 / 255.0 * 2.1).clamp(0.10, 0.40) };
    let (raw_bands, idx_rgba, sub_rgba, hach_rgba) = match style {
        "forest" => (
            [
                (34, 139, 68, scale_alpha(22)),
                (46, 152, 78, scale_alpha(30)),
                (116, 138, 92, scale_alpha(36)),
                (186, 178, 158, scale_alpha(44)),
            ],
            (120, 92, 56, 0.88),
            (120, 92, 56, 0.55),
            (110, 84, 52, 0.68),
        ),
        "meadow" => (
            [
                (101, 163, 13, scale_alpha(20)),
                (132, 184, 42, scale_alpha(28)),
                (168, 198, 76, scale_alpha(34)),
                (214, 218, 126, scale_alpha(40)),
            ],
            (146, 108, 52, 0.88),
            (146, 108, 52, 0.54),
            (138, 100, 48, 0.66),
        ),
        "rocky" => (
            [
                (120, 113, 108, scale_alpha(22)),
                (148, 140, 134, scale_alpha(30)),
                (180, 174, 168, scale_alpha(38)),
                (210, 206, 202, scale_alpha(46)),
            ],
            (138, 122, 106, 0.88),
            (146, 132, 118, 0.56),
            (138, 124, 110, 0.68),
        ),
        _ => (
            // Alpine: classic Swisstopo sepia-ochre contours with cool slate-ice summit wash
            [
                (161, 132, 92, scale_alpha(20)),
                (148, 126, 98, scale_alpha(28)),
                (148, 163, 184, scale_alpha(36)),
                (196, 212, 230, 0.36),
            ],
            (168, 114, 62, 0.90),
            (168, 116, 66, 0.56),
            (158, 108, 60, 0.68),
        ),
    };
    let bands = raw_bands.map(|(r, g, b, a)| blend_over_white(r, g, b, a, monochrome));
    let idx_col = blend_over_white(idx_rgba.0, idx_rgba.1, idx_rgba.2, idx_rgba.3, monochrome);
    let sub_col = blend_over_white(sub_rgba.0, sub_rgba.1, sub_rgba.2, sub_rgba.3, monochrome);
    let hach_col = blend_over_white(hach_rgba.0, hach_rgba.1, hach_rgba.2, hach_rgba.3, monochrome);
    (bands, idx_col, sub_col, hach_col)
}

fn write_mountain_map(
    s: &mut String,
    map: &CachedMountainMap2D,
    style: &str,
    opts: &BlueprintExportOptions,
    view_bounds: (f64, f64, f64, f64),
    to_pdf: &impl Fn(f64, f64) -> (f64, f64),
) {
    let (bands, idx_col, sub_col, hach_col) = mountain_palette_for_pdf(style, opts.monochrome);

    // 1. Clipped hypsometric elevation tint quads (bands 0..=3)
    for (band_idx, &rgb) in bands.iter().enumerate() {
        let refs: Vec<&[Vec2; 4]> = map
            .tint_quads
            .iter()
            .filter(|(pts, bd)| *bd as usize == band_idx && quad_in_view(pts, view_bounds))
            .map(|(pts, _)| pts)
            .collect();
        flush_quads(s, &refs, rgb, to_pdf);
    }

    // 2. Cartographic downhill slope hachures (Schraffen)
    let hach_segs: Vec<(Vec2, Vec2)> = map
        .hachures
        .iter()
        .copied()
        .filter(|&(a, b)| seg_in_view(a, b, view_bounds))
        .collect();
    flush_segments(s, &hach_segs, hach_col, 0.42, to_pdf);

    // 3. Topographic iso-contour lines (intermediate + index Hoehlinien)
    let mut sub_segs = Vec::new();
    let mut idx_segs = Vec::new();
    for &(a, b, is_idx) in &map.contour_segs {
        if !seg_in_view(a, b, view_bounds) {
            continue;
        }
        if is_idx {
            idx_segs.push((a, b));
        } else {
            sub_segs.push((a, b));
        }
    }
    flush_segments(s, &sub_segs, sub_col, 0.40, to_pdf);
    flush_segments(s, &idx_segs, idx_col, 0.78, to_pdf);
}

fn write_mountain_summit_labels(
    s: &mut String,
    map: &CachedMountainMap2D,
    style: &str,
    opts: &BlueprintExportOptions,
    view_bounds: (f64, f64, f64, f64),
    scale: f64,
    to_pdf: &impl Fn(f64, f64) -> (f64, f64),
) {
    let (_, idx_col, _, _) = mountain_palette_for_pdf(style, opts.monochrome);
    let tri_r = (3.6_f64).max((4.2 * scale.sqrt()).clamp(3.0, 5.6));
    let txt_r = (idx_col.0 * 0.52).min(0.24);
    let txt_g = (idx_col.1 * 0.52).min(0.24);
    let txt_b = (idx_col.2 * 0.52).min(0.24);

    for &(pk, ph) in &map.peaks {
        if pk.x < view_bounds.0
            || pk.x > view_bounds.1
            || pk.y < view_bounds.2
            || pk.y > view_bounds.3
        {
            continue;
        }
        let (px, py) = to_pdf(pk.x, pk.y);
        if opts.show_labels && scale >= 0.04 {
            let lbl = format!("{ph:.0} mm");
            let pill_x = px - tri_r - 2.4;
            let pill_y = py - tri_r.max(4.4) - 1.2;
            let pill_w = tri_r * 2.0 + 6.5 + (lbl.len() as f64) * 3.55;
            let pill_h = (tri_r * 2.0 + 2.4).max(10.0);
            // Crisp opaque white halo pill so ghost/active tracks never cut through peak elevations
            let _ = writeln!(
                s,
                "1 1 1 rg {:.3} {:.3} {:.3} RG 0.45 w {pill_x:.2} {pill_y:.2} {pill_w:.2} {pill_h:.2} re B",
                idx_col.0, idx_col.1, idx_col.2
            );
            let ax = px;
            let ay = py + tri_r * 0.85;
            let bx = px + tri_r * 0.82;
            let by = py - tri_r * 0.62;
            let cx = px - tri_r * 0.82;
            let cy = py - tri_r * 0.62;
            let _ = writeln!(
                s,
                "0.98 0.98 0.99 rg {:.3} {:.3} {:.3} RG 0.85 w {ax:.2} {ay:.2} m {bx:.2} {by:.2} l {cx:.2} {cy:.2} l h B",
                idx_col.0, idx_col.1, idx_col.2
            );
            let _ = writeln!(
                s,
                "{txt_r:.3} {txt_g:.3} {txt_b:.3} rg BT /F2 6.0 Tf {:.2} {:.2} Td ({lbl}) Tj ET",
                px + tri_r + 2.4,
                py - 2.0
            );
        } else {
            let ax = px;
            let ay = py + tri_r;
            let bx = px + tri_r * 0.88;
            let by = py - tri_r * 0.65;
            let cx = px - tri_r * 0.88;
            let cy = py - tri_r * 0.65;
            let _ = writeln!(
                s,
                "0.98 0.98 0.99 rg {:.3} {:.3} {:.3} RG 0.85 w {ax:.2} {ay:.2} m {bx:.2} {by:.2} l {cx:.2} {cy:.2} l h B",
                idx_col.0, idx_col.1, idx_col.2
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn write_pdf_terrain_underlay(
    s: &mut String,
    maps: &PdfTerrainMaps,
    opts: &BlueprintExportOptions,
    filter_layer_id: Option<&str>,
    view_bounds: (f64, f64, f64, f64),
    to_pdf: &impl Fn(f64, f64) -> (f64, f64),
) {
    if !maps.has_layers {
        if let Some(ref hf) = maps.layout_heightfield {
            write_heightfield_map(s, hf, opts.monochrome, view_bounds, to_pdf);
        }
    }
    for (lid, vis, hf) in &maps.layer_heightfields {
        let show = match filter_layer_id {
            Some(flid) => flid == lid.as_str(),
            None => *vis,
        };
        if show {
            write_heightfield_map(s, hf, opts.monochrome, view_bounds, to_pdf);
        }
    }
    for (lid, gtype, gm) in &maps.ground_maps {
        if maps.should_draw_layer(lid, filter_layer_id) {
            write_ground_map(s, gm, gtype, opts.monochrome, view_bounds, to_pdf);
        }
    }
    for (lid, style, mm) in &maps.mountain_maps {
        if maps.should_draw_layer(lid, filter_layer_id) {
            write_mountain_map(s, mm, style, opts, view_bounds, to_pdf);
        }
    }
}

/// Renders summit triangulation markers and elevation height pills on TOP of tracks & buildings
/// so terrain labels remain 100% legible in both overview and separate-layer views.
#[allow(clippy::too_many_arguments)]
pub(super) fn write_pdf_terrain_labels(
    s: &mut String,
    maps: &PdfTerrainMaps,
    opts: &BlueprintExportOptions,
    filter_layer_id: Option<&str>,
    view_bounds: (f64, f64, f64, f64),
    scale: f64,
    to_pdf: &impl Fn(f64, f64) -> (f64, f64),
) {
    for (lid, style, mm) in &maps.mountain_maps {
        if maps.should_draw_layer(lid, filter_layer_id) {
            write_mountain_summit_labels(s, mm, style, opts, view_bounds, scale, to_pdf);
        }
    }
}

fn pdf_rgb_to_color32(rgb: (f64, f64, f64)) -> eframe::egui::Color32 {
    eframe::egui::Color32::from_rgb(
        (rgb.0 * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgb.1 * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgb.2 * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn push_preview_quads(
    painter: &eframe::egui::Painter,
    quads: &[([Vec2; 4], eframe::egui::Color32)],
    to_scr: &impl Fn(f64, f64) -> eframe::egui::Pos2,
) {
    if quads.is_empty() {
        return;
    }
    let mut mesh = eframe::egui::Mesh::default();
    mesh.vertices.reserve(quads.len() * 4);
    mesh.indices.reserve(quads.len() * 6);
    for &(pts, col) in quads {
        let base = mesh.vertices.len() as u32;
        for pt in pts {
            mesh.vertices.push(eframe::egui::epaint::Vertex {
                pos: to_scr(pt.x, pt.y),
                uv: eframe::egui::epaint::WHITE_UV,
                color: col,
            });
        }
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    painter.add(eframe::egui::Shape::mesh(mesh));
}

fn draw_preview_hf_map(
    painter: &eframe::egui::Painter,
    hf_map: &CachedHeightfieldMap2D,
    mono: bool,
    to_scr: &impl Fn(f64, f64) -> eframe::egui::Pos2,
) {
    use eframe::egui::Stroke;
    let quads: Vec<_> = hf_map
        .quads
        .iter()
        .map(|&(pts, col)| {
            let [r, g, b, a] = col.to_srgba_unmultiplied();
            let alpha = (a as f64 / 255.0 * 1.45).clamp(0.10, 0.42);
            (pts, pdf_rgb_to_color32(blend_over_white(r, g, b, alpha, mono)))
        })
        .collect();
    push_preview_quads(painter, &quads, to_scr);
    let rip_s = Stroke::new(
        0.7_f32,
        pdf_rgb_to_color32(blend_over_white(56, 189, 248, 0.72, mono)),
    );
    for &(a, b) in &hf_map.water_ripples {
        painter.line_segment([to_scr(a.x, a.y), to_scr(b.x, b.y)], rip_s);
    }
    let sub_s = Stroke::new(
        0.6_f32,
        pdf_rgb_to_color32(blend_over_white(146, 108, 56, 0.52, mono)),
    );
    let idx_s = Stroke::new(
        1.0_f32,
        pdf_rgb_to_color32(blend_over_white(120, 82, 38, 0.85, mono)),
    );
    for &(a, b, is_idx) in &hf_map.contour_segs {
        painter.line_segment(
            [to_scr(a.x, a.y), to_scr(b.x, b.y)],
            if is_idx { idx_s } else { sub_s },
        );
    }
}

/// Renders the exact 2D topographic mountains, ground terrain and heightfields onto the
/// Export Dialog live preview canvas using the same white-paper palettes as PDF export.
pub(crate) fn draw_terrain_white_paper_preview(
    painter: &eframe::egui::Painter,
    layout: &Layout,
    cache: &crate::canvas2d::Canvas2DCache,
    opts: &BlueprintExportOptions,
    filter_layer_id: Option<&str>,
    to_scr: &impl Fn(f64, f64) -> eframe::egui::Pos2,
) {
    use eframe::egui::Stroke;
    let mono = opts.monochrome;
    let enabled_boards: Vec<BaseboardConfig> = get_baseboards_slice(layout)
        .into_iter()
        .filter(|b| b.enabled)
        .collect();
    let has_layers = layout.layers.as_ref().is_some_and(|ls| !ls.is_empty());

    if !has_layers {
        if let Some(hf) = &layout.terrain_field {
            if let Some(cached) = cache.heightfield_map() {
                draw_preview_hf_map(painter, cached, mono, to_scr);
            } else {
                let polys = crate::terrain_tools::collect_terrain_support_polygons(
                    layout,
                    None,
                    &enabled_boards,
                );
                let built = build_heightfield_map_2d(hf, &polys);
                draw_preview_hf_map(painter, &built, mono, to_scr);
            }
        }
    }

    if let Some(layers) = &layout.layers {
        for lay in layers {
            let show = match filter_layer_id {
                Some(flid) => flid == lay.id.as_str(),
                None => lay.visible,
            };
            if !show {
                continue;
            }
            if let Some(ref hf) = lay.terrain_field {
                if let Some(cached) = cache.layer_heightfield_map(&lay.id) {
                    draw_preview_hf_map(painter, cached, mono, to_scr);
                } else {
                    let polys = crate::terrain_tools::collect_terrain_support_polygons(
                        layout,
                        Some(lay.id.as_str()),
                        &enabled_boards,
                    );
                    let built = build_heightfield_map_2d(hf, &polys);
                    draw_preview_hf_map(painter, &built, mono, to_scr);
                }
            }
        }
    }

    let Some(models) = &layout.models else {
        return;
    };
    for (mi, m) in models.iter().enumerate() {
        let m_lid = m.layer_id.as_deref().unwrap_or("layer-1");
        if let Some(flid) = filter_layer_id {
            if flid != m_lid {
                continue;
            }
        }
        let is_mtn = m.builtin_id.as_deref() == Some("mountain");
        let is_gnd = m.builtin_id.as_deref() == Some("ground-terrain");
        if !is_mtn && !is_gnd {
            continue;
        }
        if is_gnd {
            let owned;
            let gm = if let Some(c) = cache.model_ground_map(mi) {
                c
            } else {
                let polys = crate::terrain_tools::collect_terrain_support_polygons(
                    layout,
                    m.layer_id.as_deref(),
                    &enabled_boards,
                );
                owned = build_ground_map_2d(m, &polys);
                &owned
            };
            let gtype = m.ground_terrain_type.as_deref().unwrap_or("grass");
            let (bands, edge_rgb) = ground_palette_for_pdf(gtype, mono);
            let band_cols = bands.map(pdf_rgb_to_color32);
            let quads: Vec<_> = gm
                .quads
                .iter()
                .map(|&(pts, bd)| (pts, band_cols[(bd as usize).min(2)]))
                .collect();
            push_preview_quads(painter, &quads, to_scr);
            let edge_s = Stroke::new(0.8_f32, pdf_rgb_to_color32(edge_rgb));
            for &(a, b) in &gm.contour_segs {
                painter.line_segment([to_scr(a.x, a.y), to_scr(b.x, b.y)], edge_s);
            }
            if gtype == "water" {
                let rip_s = Stroke::new(
                    0.7_f32,
                    pdf_rgb_to_color32(blend_over_white(56, 189, 248, 0.75, mono)),
                );
                for &(a, b) in &gm.ripple_segs {
                    painter.line_segment([to_scr(a.x, a.y), to_scr(b.x, b.y)], rip_s);
                }
            }
        } else {
            let owned;
            let mm = if let Some(c) = cache.model_mtn_map(mi) {
                c
            } else {
                let polys = crate::terrain_tools::collect_terrain_support_polygons(
                    layout,
                    m.layer_id.as_deref(),
                    &enabled_boards,
                );
                owned = build_mountain_map_2d(m, &polys);
                &owned
            };
            let style = m.mountain_style.as_deref().unwrap_or("alpine");
            let (bands, idx_rgb, sub_rgb, hach_rgb) = mountain_palette_for_pdf(style, mono);
            let band_cols = bands.map(pdf_rgb_to_color32);
            let idx_col = pdf_rgb_to_color32(idx_rgb);
            let quads: Vec<_> = mm
                .tint_quads
                .iter()
                .map(|&(pts, bd)| (pts, band_cols[(bd as usize).min(3)]))
                .collect();
            push_preview_quads(painter, &quads, to_scr);
            let hach_s = Stroke::new(0.55_f32, pdf_rgb_to_color32(hach_rgb));
            for &(a, b) in &mm.hachures {
                painter.line_segment([to_scr(a.x, a.y), to_scr(b.x, b.y)], hach_s);
            }
            let sub_s = Stroke::new(0.55_f32, pdf_rgb_to_color32(sub_rgb));
            let idx_s = Stroke::new(0.95_f32, idx_col);
            for &(a, b, is_idx) in &mm.contour_segs {
                painter.line_segment(
                    [to_scr(a.x, a.y), to_scr(b.x, b.y)],
                    if is_idx { idx_s } else { sub_s },
                );
            }
        }
    }
}

/// Renders white-backed summit elevation badges on TOP of tracks in the Export Dialog live preview.
pub(crate) fn draw_terrain_labels_white_paper_preview(
    painter: &eframe::egui::Painter,
    layout: &Layout,
    cache: &crate::canvas2d::Canvas2DCache,
    opts: &BlueprintExportOptions,
    filter_layer_id: Option<&str>,
    scale: f64,
    to_scr: &impl Fn(f64, f64) -> eframe::egui::Pos2,
) {
    use eframe::egui::{self, Color32, CornerRadius, Stroke};
    let Some(models) = &layout.models else {
        return;
    };
    let mono = opts.monochrome;
    let enabled_boards: Vec<BaseboardConfig> = get_baseboards_slice(layout)
        .into_iter()
        .filter(|b| b.enabled)
        .collect();
    let tri_r = (3.4_f32 * (scale as f32).sqrt()).clamp(2.6, 4.6);

    for (mi, m) in models.iter().enumerate() {
        if m.builtin_id.as_deref() != Some("mountain") {
            continue;
        }
        let m_lid = m.layer_id.as_deref().unwrap_or("layer-1");
        if let Some(flid) = filter_layer_id {
            if flid != m_lid {
                continue;
            }
        }
        let owned;
        let mm = if let Some(c) = cache.model_mtn_map(mi) {
            c
        } else {
            let polys = crate::terrain_tools::collect_terrain_support_polygons(
                layout,
                m.layer_id.as_deref(),
                &enabled_boards,
            );
            owned = build_mountain_map_2d(m, &polys);
            &owned
        };
        let style = m.mountain_style.as_deref().unwrap_or("alpine");
        let (_, idx_rgb, _, _) = mountain_palette_for_pdf(style, mono);
        let idx_col = pdf_rgb_to_color32(idx_rgb);

        for &(pk, ph) in &mm.peaks {
            let sp = to_scr(pk.x, pk.y);
            if opts.show_labels && scale >= 0.03 {
                let lbl = format!("{ph:.0} mm");
                let pill_w = tri_r * 2.0 + 7.0 + lbl.len() as f32 * 4.3;
                let pill_h = (tri_r * 2.0 + 3.0).max(11.0);
                let pill_rect = egui::Rect::from_min_size(
                    egui::pos2(sp.x - tri_r - 2.0, sp.y - pill_h * 0.5),
                    egui::vec2(pill_w, pill_h),
                );
                painter.rect_filled(
                    pill_rect,
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 240),
                );
                painter.rect_stroke(
                    pill_rect,
                    CornerRadius::same(2),
                    Stroke::new(0.6_f32, idx_col),
                    egui::StrokeKind::Inside,
                );
            }
            let tri = vec![
                egui::pos2(sp.x, sp.y - tri_r),
                egui::pos2(sp.x + tri_r * 0.88, sp.y + tri_r * 0.65),
                egui::pos2(sp.x - tri_r * 0.88, sp.y + tri_r * 0.65),
            ];
            painter.add(egui::Shape::convex_polygon(
                tri,
                Color32::from_rgb(250, 250, 252),
                Stroke::new(0.9_f32, idx_col),
            ));
            if opts.show_labels && scale >= 0.03 {
                painter.text(
                    egui::pos2(sp.x + tri_r + 2.5, sp.y),
                    egui::Align2::LEFT_CENTER,
                    format!("{ph:.0} mm"),
                    egui::FontId::monospace(7.0),
                    idx_col,
                );
            }
        }
    }
}
