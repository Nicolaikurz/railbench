use std::collections::BTreeMap;
use std::fmt::Write as _;

use railbench_core::geometry::{
    deg2rad, rotate, sample_arc_between_connectors, sample_flex_spline_points,
};
use railbench_core::snapping::update_layout_connections;
use railbench_core::types::{
    BaseboardConfig, Catalog, CatalogEntry, Elevation, Layer, LayerPlate, Layout, Model3D,
    TrackPiece, Transform, Vec2,
};

use crate::board_tools::{get_baseboard_polygon, get_baseboards_slice};
use crate::catalog::{create_piece, find_entry, is_road_id};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaperFormat {
    #[default]
    A4,
    A3,
    Letter,
}

impl PaperFormat {
    pub fn dimensions_mm(self, landscape: bool) -> (f64, f64) {
        let (w, h) = match self {
            Self::A4 => (210.0, 297.0),
            Self::A3 => (297.0, 420.0),
            Self::Letter => (215.9, 279.4),
        };
        if landscape { (h, w) } else { (w, h) }
    }

    pub fn dimensions_pt(self, landscape: bool) -> (f64, f64) {
        const PT_PER_MM: f64 = 72.0 / 25.4;
        let (wm, hm) = self.dimensions_mm(landscape);
        ((wm * PT_PER_MM).round(), (hm * PT_PER_MM).round())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::Letter => "Letter",
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlueprintExportOptions {
    pub landscape: bool,
    pub paper_format: PaperFormat,
    pub tiled_1to1_mode: bool,
    pub tile_overlap_mm: f64,
    pub tile_skip_empty: bool,
    pub tile_include_index_page: bool,
    pub tile_layer_id: Option<String>,
    pub include_overview: bool,
    pub include_layer_pages: bool,
    pub selected_layer_ids: Vec<String>,
    pub include_bom_page: bool,
    pub separate_terrain_page: bool,
    pub ghost_other_layers: bool,
    pub show_baseboards: bool,
    pub show_board_surface: bool,
    pub board_surface_layer_id: Option<String>,
    pub show_models: bool,
    pub show_labels: bool,
    pub show_grid: bool,
    pub show_electrical: bool,
    pub monochrome: bool,
}

impl Default for BlueprintExportOptions {
    fn default() -> Self {
        Self {
            landscape: true,
            paper_format: PaperFormat::A4,
            tiled_1to1_mode: false,
            tile_overlap_mm: 15.0,
            tile_skip_empty: true,
            tile_include_index_page: true,
            tile_layer_id: None,
            include_overview: true,
            include_layer_pages: false,
            selected_layer_ids: Vec::new(),
            include_bom_page: true,
            separate_terrain_page: false,
            ghost_other_layers: true,
            show_baseboards: true,
            show_board_surface: false,
            board_surface_layer_id: None,
            show_models: true,
            show_labels: true,
            show_grid: true,
            show_electrical: true,
            monochrome: false,
        }
    }
}

/// Returns whether the baseboard surface (wood, grass mat, slate, etc.) should be filled
/// on the given export page / preview.
pub fn should_fill_board_surface(
    opts: &BlueprintExportOptions,
    filter_layer_id: Option<&str>,
    terrain_only: bool,
) -> bool {
    if !opts.show_baseboards || !opts.show_board_surface || opts.monochrome {
        return false;
    }
    match opts.board_surface_layer_id.as_deref() {
        None => true,
        Some("__terrain__") => terrain_only || filter_layer_id.is_none(),
        Some(target_lid) => filter_layer_id == Some(target_lid) || terrain_only || filter_layer_id.is_none(),
    }
}

/// Print-friendly `(fill_rgb, stroke_rgb)` in `0.0..=1.0` for baseboard surface styles
/// so tracks, labels, and biome contours remain crisp on white paper.
pub fn export_board_surface_rgb(style: &str) -> ([f32; 3], [f32; 3]) {
    match style {
        "grass" => ([0.77, 0.89, 0.73], [0.36, 0.56, 0.31]),
        "wood" => ([0.91, 0.85, 0.76], [0.58, 0.45, 0.32]),
        "dark-wood" => ([0.79, 0.72, 0.66], [0.43, 0.32, 0.25]),
        "plywood" => ([0.95, 0.90, 0.80], [0.66, 0.56, 0.42]),
        "slate" => ([0.83, 0.86, 0.90], [0.40, 0.46, 0.54]),
        _ => ([0.97, 0.98, 0.99], [0.58, 0.64, 0.72]),
    }
}

#[derive(Debug, Clone)]
pub struct PieceSummaryItem {
    pub catalog_id: String,
    pub name: String,
    pub category: String,
    pub kind: String,
    pub count: usize,
    pub specification: String,
    pub total_length_meters: f64,
}

#[derive(Debug, Clone)]
pub struct ModelSummaryItem {
    pub name: String,
    pub category: String,
    pub model_type: String,
    pub dimensions: String,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub struct PieceCategorySummary {
    pub items: Vec<PieceSummaryItem>,
    pub total_pieces: usize,
    pub total_length_meters: f64,
}

#[derive(Debug, Clone)]
pub struct PieceListSummary {
    pub total_objects: usize,
    pub tracks: PieceCategorySummary,
    pub roads: PieceCategorySummary,
    pub buildings: Vec<ModelSummaryItem>,
    pub total_buildings: usize,
}

fn piece_length_and_spec(
    piece: &TrackPiece,
    entry: Option<&CatalogEntry>,
    is_road: bool,
    is_de: bool,
) -> (f64, String) {
    if let Some(cl) = piece.custom_length {
        if cl > 1.0 {
            let ang = piece.custom_angle.unwrap_or(0.0);
            let spec = if ang.abs() > 0.1 {
                format!("L = {:.0} mm / {:.1} deg", cl, ang)
            } else {
                format!("L = {:.0} mm", cl)
            };
            return (cl / 1000.0, spec);
        }
    }
    if let Some(e) = entry {
        if let Some(len) = e.length {
            let spec = if is_road {
                format!(
                    "L = {:.0} mm ({} = {:.0} mm)",
                    len,
                    if is_de { "B" } else { "W" },
                    e.road_width.unwrap_or(60.0)
                )
            } else {
                format!("L = {:.0} mm", len)
            };
            return (len / 1000.0, spec);
        }
        if let (Some(r), Some(a)) = (e.radius, e.angle) {
            let len_m = (r * deg2rad(a.abs())) / 1000.0;
            return (len_m, format!("R = {:.0} mm / {:.1} deg", r, a));
        }
    }
    if piece.connectors.len() >= 2 {
        let d = (piece.connectors[0].x - piece.connectors[1].x)
            .hypot(piece.connectors[0].y - piece.connectors[1].y);
        if d > 1.0 {
            return (d / 1000.0, format!("L = {:.0} mm", d));
        }
    }
    (0.0, String::new())
}

pub fn get_layer_piece_list_summary(
    layout: &Layout,
    catalogs: &[Catalog],
    layer_id: &str,
    is_de: bool,
) -> PieceCategorySummary {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut sample_piece: BTreeMap<&str, &TrackPiece> = BTreeMap::new();
    for p in &layout.pieces {
        let p_lid = p.layer_id.as_deref().unwrap_or("layer-1");
        if p_lid != layer_id {
            continue;
        }
        sample_piece.entry(p.catalog_id.as_str()).or_insert(p);
        *counts.entry(p.catalog_id.as_str()).or_insert(0) += 1;
    }
    let mut items = Vec::with_capacity(counts.len());
    let mut total_pieces = 0usize;
    let mut total_m = 0.0_f64;
    for (cid, cnt) in counts {
        let entry = find_entry(catalogs, cid);
        let is_road_item = is_road_id(catalogs, cid);
        let name = entry
            .map(|e| crate::catalog::localized_entry_name(e, is_de))
            .unwrap_or(cid)
            .to_string();
        let category = entry
            .map(|e| crate::catalog::translate_catalog_category(&e.category, is_de))
            .unwrap_or_else(|| {
                if is_road_item {
                    if is_de { "Strasse" } else { "Road" }
                } else if is_de {
                    "Gleis"
                } else {
                    "Track"
                }
                .into()
            });
        let kind = entry.map(|e| e.kind.clone()).unwrap_or_else(|| "unknown".into());
        let (unit_m, spec) = sample_piece
            .get(cid)
            .map(|p| piece_length_and_spec(p, entry, is_road_item, is_de))
            .unwrap_or((0.0, String::new()));
        let len_m = ((unit_m * cnt as f64) * 100.0).round() / 100.0;
        total_pieces += cnt;
        total_m += len_m;
        items.push(PieceSummaryItem {
            catalog_id: cid.to_string(),
            name,
            category,
            kind,
            count: cnt,
            specification: spec,
            total_length_meters: len_m,
        });
    }
    PieceCategorySummary {
        items,
        total_pieces,
        total_length_meters: (total_m * 100.0).round() / 100.0,
    }
}

pub fn get_piece_list_summary(
    layout: &Layout,
    catalogs: &[Catalog],
    is_de: bool,
) -> PieceListSummary {
    let mut track_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut road_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut sample_piece: BTreeMap<&str, &TrackPiece> = BTreeMap::new();

    for p in &layout.pieces {
        sample_piece.entry(p.catalog_id.as_str()).or_insert(p);
        if is_road_id(catalogs, &p.catalog_id) {
            *road_counts.entry(p.catalog_id.as_str()).or_insert(0) += 1;
        } else {
            *track_counts.entry(p.catalog_id.as_str()).or_insert(0) += 1;
        }
    }

    let build_cat = |counts: BTreeMap<&str, usize>, is_road_list: bool| -> PieceCategorySummary {
        let mut items = Vec::with_capacity(counts.len());
        let mut total_pieces = 0usize;
        let mut total_m = 0.0_f64;
        for (cid, cnt) in counts {
            let entry = find_entry(catalogs, cid);
            let name = entry
                .map(|e| crate::catalog::localized_entry_name(e, is_de))
                .unwrap_or(cid)
                .to_string();
            let category = entry
                .map(|e| crate::catalog::translate_catalog_category(&e.category, is_de))
                .unwrap_or_else(|| {
                    if is_road_list {
                        if is_de { "Strasse" } else { "Road" }
                    } else if is_de {
                        "Gleis"
                    } else {
                        "Track"
                    }
                    .into()
                });
            let kind = entry.map(|e| e.kind.clone()).unwrap_or_else(|| "unknown".into());
            let (unit_m, spec) = sample_piece
                .get(cid)
                .map(|p| piece_length_and_spec(p, entry, is_road_list, is_de))
                .unwrap_or((0.0, String::new()));
            let len_m = ((unit_m * cnt as f64) * 100.0).round() / 100.0;
            total_pieces += cnt;
            total_m += len_m;
            items.push(PieceSummaryItem {
                catalog_id: cid.to_string(),
                name,
                category,
                kind,
                count: cnt,
                specification: spec,
                total_length_meters: len_m,
            });
        }
        PieceCategorySummary {
            items,
            total_pieces,
            total_length_meters: (total_m * 100.0).round() / 100.0,
        }
    };

    let tracks = build_cat(track_counts, false);
    let roads = build_cat(road_counts, true);

    let mut model_groups: BTreeMap<String, ModelSummaryItem> = BTreeMap::new();
    let mut total_buildings = 0usize;
    if let Some(models) = &layout.models {
        total_buildings = models.len();
        for m in models {
            let key = format!(
                "{}|{}|{:.0}|{:.0}|{:.0}",
                m.name, m.category, m.width, m.depth, m.height
            );
            model_groups
                .entry(key)
                .and_modify(|it| it.count += 1)
                .or_insert_with(|| ModelSummaryItem {
                    name: m.name.clone(),
                    category: crate::catalog::localized_model_category(&m.category, is_de),
                    model_type: m.model_type.clone(),
                    dimensions: format!("{:.0} x {:.0} x {:.0} mm", m.width, m.depth, m.height),
                    count: 1,
                });
        }
    }
    let buildings: Vec<ModelSummaryItem> = model_groups.into_values().collect();
    let total_pieces = tracks.total_pieces + roads.total_pieces;

    PieceListSummary {
        total_objects: total_pieces + total_buildings,
        tracks,
        roads,
        buildings,
        total_buildings,
    }
}

/// Returns the inventory key for a 3D model / building entry.
pub fn bom_model_inventory_key(name: &str) -> String {
    format!("model:{name}")
}

/// Aggregated BOM inventory totals across tracks, roads, and 3D models.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BomInventoryTotals {
    pub needed: usize,
    pub owned_covered: usize,
    pub missing: usize,
}

/// Computes BOM inventory totals from an already-computed `PieceListSummary`.
pub fn compute_bom_inventory_totals_from_summary(
    sum: &PieceListSummary,
    owned_inventory: &BTreeMap<String, usize>,
) -> BomInventoryTotals {
    let mut totals = BomInventoryTotals::default();
    for it in sum.tracks.items.iter().chain(sum.roads.items.iter()) {
        let owned = owned_inventory.get(&it.catalog_id).copied().unwrap_or(0);
        totals.needed += it.count;
        totals.owned_covered += owned.min(it.count);
        totals.missing += it.count.saturating_sub(owned);
    }
    let mut model_needed: BTreeMap<String, usize> = BTreeMap::new();
    for bm in &sum.buildings {
        *model_needed
            .entry(bom_model_inventory_key(&bm.name))
            .or_insert(0) += bm.count;
    }
    for (key, needed) in model_needed {
        let owned = owned_inventory.get(&key).copied().unwrap_or(0);
        totals.needed += needed;
        totals.owned_covered += owned.min(needed);
        totals.missing += needed.saturating_sub(owned);
    }
    totals
}

/// Computes BOM inventory totals for `layout` against `owned_inventory`.
#[cfg(test)]
pub fn compute_bom_inventory_totals(
    layout: &Layout,
    catalogs: &[Catalog],
    owned_inventory: &BTreeMap<String, usize>,
) -> BomInventoryTotals {
    let sum = get_piece_list_summary(layout, catalogs, false);
    compute_bom_inventory_totals_from_summary(&sum, owned_inventory)
}

fn csv_escape_cell(raw: &str) -> String {
    let normalized: String = raw
        .chars()
        .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
        .collect();
    let trimmed_start = normalized.trim_start();
    let needs_formula_guard = normalized.starts_with('\t')
        || trimmed_start
            .chars()
            .next()
            .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t'));
    let mut out = String::with_capacity(normalized.len() + 4);
    out.push('"');
    if needs_formula_guard {
        out.push('\'');
    }
    for ch in normalized.chars() {
        if ch == '"' {
            out.push_str("\"\"");
        } else {
            out.push(ch);
        }
    }
    out.push('"');
    out
}

fn write_csv_piece_section(
    csv: &mut String,
    section_title: &str,
    header: &str,
    items: &[PieceSummaryItem],
    owned_inventory: &BTreeMap<String, usize>,
    crlf: &str,
) {
    if items.is_empty() {
        return;
    }
    let _ = write!(csv, "{section_title}{crlf}{header}{crlf}");
    for it in items {
        let owned = owned_inventory.get(&it.catalog_id).copied().unwrap_or(0);
        let missing = it.count.saturating_sub(owned);
        let _ = write!(
            csv,
            "{};{};{};{};{};{};{};{};{:.2}{}",
            csv_escape_cell(&it.catalog_id),
            csv_escape_cell(&it.name),
            csv_escape_cell(&it.category),
            csv_escape_cell(&it.kind),
            csv_escape_cell(&it.specification),
            it.count,
            owned,
            missing,
            it.total_length_meters,
            crlf
        );
    }
    let _ = write!(csv, "{crlf}");
}

/// Exports a rich multi-section Part List CSV with Needed/Owned/Missing columns.
pub fn export_bom_csv_with_inventory(
    layout: &Layout,
    catalogs: &[Catalog],
    owned_inventory: &BTreeMap<String, usize>,
    is_de: bool,
) -> String {
    let sum = get_piece_list_summary(layout, catalogs, is_de);
    let totals = compute_bom_inventory_totals_from_summary(&sum, owned_inventory);
    let mut csv = String::new();
    let crlf = "\r\n";

    let _ = write!(
        csv,
        "{};{}{}{};{}{}{};{} ({:.2} m){}{};{} ({:.2} m){}{};{}{}",
        if is_de { "Stueckliste fuer Gleisplan:" } else { "Part List for Layout:" },
        csv_escape_cell(&layout.name),
        crlf,
        if is_de { "Massstab:" } else { "Scale:" },
        csv_escape_cell(&layout.scale),
        crlf,
        if is_de { "Gleise gesamt:" } else { "Total tracks:" },
        sum.tracks.total_pieces,
        sum.tracks.total_length_meters,
        crlf,
        if is_de { "Strassen gesamt:" } else { "Total roads:" },
        sum.roads.total_pieces,
        sum.roads.total_length_meters,
        crlf,
        if is_de { "Gebaeude & 3D-Modelle:" } else { "Buildings & 3D Models:" },
        sum.total_buildings,
        crlf
    );
    let _ = write!(csv, "{crlf}");

    write_csv_piece_section(
        &mut csv,
        if is_de { "--- 1. Gleise & Weichen ---" } else { "--- 1. Railway Tracks ---" },
        if is_de {
            "Art.-Nr.;Bezeichnung;Kategorie;Gleistyp;Spezifikation;Benoetigt;Vorhanden;Fehlt;Laenge (m)"
        } else {
            "Part No.;Name;Category;Kind;Specification;Needed;Owned;Missing;Track Length (m)"
        },
        &sum.tracks.items,
        owned_inventory,
        crlf,
    );

    write_csv_piece_section(
        &mut csv,
        if is_de { "--- 2. Strassen & Fahrbahnen ---" } else { "--- 2. Roads & Streets ---" },
        if is_de {
            "Art.-Nr.;Bezeichnung;Kategorie;Typ;Spezifikation;Benoetigt;Vorhanden;Fehlt;Laenge (m)"
        } else {
            "Part No.;Name;Category;Kind;Specification;Needed;Owned;Missing;Road Length (m)"
        },
        &sum.roads.items,
        owned_inventory,
        crlf,
    );

    if !sum.buildings.is_empty() {
        let _ = write!(
            csv,
            "{}{}",
            if is_de { "--- 3. Gebaeude & 3D-Objekte ---" } else { "--- 3. Buildings & 3D Objects ---" },
            crlf
        );
        let _ = write!(
            csv,
            "{}{}",
            if is_de {
                "Modellname;Kategorie;Typ;Masse (B x T x H mm);Benoetigt;Vorhanden;Fehlt"
            } else {
                "Model Name;Category;Type;Dimensions (W x D x H mm);Needed;Owned;Missing"
            },
            crlf
        );
        for it in &sum.buildings {
            let key = bom_model_inventory_key(&it.name);
            let owned = owned_inventory.get(&key).copied().unwrap_or(0);
            let missing = it.count.saturating_sub(owned);
            let _ = write!(
                csv,
                "{};{};{};{};{};{};{}{}",
                csv_escape_cell(&it.name),
                csv_escape_cell(&it.category),
                csv_escape_cell(&it.model_type),
                csv_escape_cell(&it.dimensions),
                it.count,
                owned,
                missing,
                crlf
            );
        }
        let _ = write!(csv, "{crlf}");
    }

    let _ = write!(
        csv,
        "{}{}",
        if is_de {
            "--- Gesamtbestand ---"
        } else {
            "--- Total Inventory ---"
        },
        crlf
    );
    let _ = write!(
        csv,
        "{}{}",
        if is_de {
            "Benoetigt;Vorhanden (abgedeckt);Fehlt"
        } else {
            "Needed;Owned (Covered);Missing"
        },
        crlf
    );
    let _ = write!(
        csv,
        "{};{};{}{}",
        totals.needed, totals.owned_covered, totals.missing, crlf
    );

    csv
}

/// Exports a rich multi-section Part List CSV matching TS `exportPieceListCSV`.
#[cfg(test)]
pub fn export_bom_csv(layout: &Layout, catalogs: &[Catalog], is_de: bool) -> String {
    export_bom_csv_with_inventory(layout, catalogs, &BTreeMap::new(), is_de)
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

mod xml;
#[allow(unused_imports)]
use xml::*;
pub use xml::{export_layout_xml, import_layout_xml};
pub mod schematic;
mod rocrail;
pub use rocrail::{export_rocrail_plan_xml, import_rocrail_plan_xml, is_rocrail_plan_xml};
mod svg;
#[allow(unused_imports)]
use svg::*;
pub use svg::{export_layout_svg_with_options};
pub(crate) use svg::{layout_bounds, sample_track_branches_world};
mod pdf;
#[allow(unused_imports)]
use pdf::*;
pub use pdf::{compute_tile_grid_plan, export_layout_pdf_with_options, TileGridPlan};
pub(crate) use pdf::{draw_terrain_labels_white_paper_preview, draw_terrain_white_paper_preview};
#[cfg(test)]
mod tests;
