use super::*;

pub(super) const PT_PER_MM: f64 = 72.0 / 25.4;

#[derive(Debug, Clone)]
pub struct TileCell {
    pub col: usize,
    pub row: usize,
    pub label: String,
    pub min_x_mm: f64,
    pub max_x_mm: f64,
    pub min_y_mm: f64,
    pub max_y_mm: f64,
    pub has_content: bool,
}

#[derive(Debug, Clone)]
pub struct TileGridPlan {
    pub cols: usize,
    pub rows: usize,
    pub non_empty_count: usize,
    pub tiles: Vec<TileCell>,
    pub bounds: (f64, f64, f64, f64),
    pub print_w_mm: f64,
    pub print_h_mm: f64,
}

pub(super) fn excel_col_label(mut col: usize) -> String {
    let mut s = String::new();
    loop {
        let rem = col % 26;
        s.insert(0, (b'A' + rem as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    s
}

fn collect_content_aabbs(
    layout: &Layout,
    catalogs: &[Catalog],
    opts: &BlueprintExportOptions,
) -> Vec<(f64, f64, f64, f64)> {
    let mut boxes = Vec::new();
    let flid = opts.tile_layer_id.as_deref();
    if opts.show_baseboards && flid.is_none() {
        for bb in crate::board_tools::get_baseboards_slice(layout) {
            if !bb.enabled {
                continue;
            }
            let poly = crate::board_tools::get_baseboard_polygon(&bb);
            if poly.is_empty() {
                continue;
            }
            let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
            for pt in poly {
                min_x = min_x.min(pt.x);
                max_x = max_x.max(pt.x);
                min_y = min_y.min(pt.y);
                max_y = max_y.max(pt.y);
            }
            boxes.push((min_x, min_y, max_x, max_y));
        }
    }
    for p in &layout.pieces {
        if flid.is_some_and(|lid| lid != p.layer_id.as_deref().unwrap_or("layer-1")) {
            continue;
        }
        let entry = find_entry(catalogs, &p.catalog_id);
        let (mut min_x, mut max_x) = (p.transform.x - 25.0, p.transform.x + 25.0);
        let (mut min_y, mut max_y) = (p.transform.y - 25.0, p.transform.y + 25.0);
        for br in sample_track_branches_world(p, entry) {
            for pt in br {
                min_x = min_x.min(pt.x - 22.0);
                max_x = max_x.max(pt.x + 22.0);
                min_y = min_y.min(pt.y - 22.0);
                max_y = max_y.max(pt.y + 22.0);
            }
        }
        boxes.push((min_x, min_y, max_x, max_y));
    }
    if opts.show_models {
        if let Some(models) = &layout.models {
            for m in models {
                if flid.is_some_and(|lid| lid != m.layer_id.as_deref().unwrap_or("layer-1")) {
                    continue;
                }
                if matches!(m.builtin_id.as_deref(), Some("mountain") | Some("ground-terrain")) {
                    continue;
                }
                let sc = m.scale.unwrap_or(1.0);
                let hw = m.width * sc * 0.5;
                let hd = m.depth * sc * 0.5;
                let r = hw.hypot(hd);
                boxes.push((
                    m.transform.x - r,
                    m.transform.y - r,
                    m.transform.x + r,
                    m.transform.y + r,
                ));
            }
        }
    }
    boxes
}

pub fn compute_tile_grid_plan(
    layout: &Layout,
    catalogs: &[Catalog],
    opts: &BlueprintExportOptions,
) -> TileGridPlan {
    let (raw_min_x, raw_max_x, raw_min_y, raw_max_y) = layout_bounds(layout, catalogs);
    let min_x = raw_min_x - 15.0;
    let max_x = raw_max_x + 15.0;
    let min_y = raw_min_y - 15.0;
    let max_y = raw_max_y + 15.0;

    let (page_w_mm, page_h_mm) = opts.paper_format.dimensions_mm(opts.landscape);
    let margin_mm = 10.0_f64;
    let header_reserve_mm = 12.0_f64;
    let print_w_mm = (page_w_mm - margin_mm * 2.0).max(60.0);
    let print_h_mm = (page_h_mm - margin_mm * 2.0 - header_reserve_mm).max(60.0);
    let overlap_mm = opts.tile_overlap_mm.clamp(0.0, 40.0);
    let step_w_mm = (print_w_mm - overlap_mm).max(40.0);
    let step_h_mm = (print_h_mm - overlap_mm).max(40.0);

    let span_x = (max_x - min_x).max(10.0);
    let span_y = (max_y - min_y).max(10.0);
    let cols = if span_x <= print_w_mm {
        1
    } else {
        1 + ((span_x - print_w_mm) / step_w_mm).ceil() as usize
    };
    let rows = if span_y <= print_h_mm {
        1
    } else {
        1 + ((span_y - print_h_mm) / step_h_mm).ceil() as usize
    };

    let content_boxes = collect_content_aabbs(layout, catalogs, opts);
    let mut tiles = Vec::with_capacity(cols * rows);
    let mut non_empty_count = 0usize;

    for row in 0..rows {
        let ty0 = min_y + row as f64 * step_h_mm;
        let ty1 = ty0 + print_h_mm;
        for col in 0..cols {
            let tx0 = min_x + col as f64 * step_w_mm;
            let tx1 = tx0 + print_w_mm;
            let label = format!("{}{}", excel_col_label(col), row + 1);
            let has_content = content_boxes.is_empty()
                || content_boxes
                    .iter()
                    .any(|&(bx0, by0, bx1, by1)| bx1 >= tx0 && bx0 <= tx1 && by1 >= ty0 && by0 <= ty1);
            if has_content {
                non_empty_count += 1;
            }
            tiles.push(TileCell {
                col,
                row,
                label,
                min_x_mm: tx0,
                max_x_mm: tx1,
                min_y_mm: ty0,
                max_y_mm: ty1,
                has_content,
            });
        }
    }

    TileGridPlan {
        cols,
        rows,
        non_empty_count,
        tiles,
        bounds: (min_x, max_x, min_y, max_y),
        print_w_mm,
        print_h_mm,
    }
}

fn draw_crosshair(s: &mut String, cx: f64, cy: f64) {
    let r = 6.0_f64;
    let _ = writeln!(
        s,
        "0.28 0.33 0.41 RG 0.6 w {:.2} {cy:.2} m {:.2} {cy:.2} l {cx:.2} {:.2} m {cx:.2} {:.2} l S",
        cx - r,
        cx + r,
        cy - r,
        cy + r
    );
    let steps = 16usize;
    for k in 0..steps {
        let a = (k as f64 / steps as f64) * std::f64::consts::TAU;
        let px = cx + 3.8 * a.cos();
        let py = cy + 3.8 * a.sin();
        let _ = write!(s, "{px:.2} {py:.2} {} ", if k == 0 { "m" } else { "l" });
    }
    let _ = writeln!(s, "h S");
}

fn draw_tile_index_page(
    layout: &Layout,
    catalogs: &[Catalog],
    opts: &BlueprintExportOptions,
    terrain_maps: &super::terrain::PdfTerrainMaps,
    plan: &TileGridPlan,
    page_w: f64,
    page_h: f64,
    total_pages: usize,
    is_de: bool,
) -> String {
    let margin = 28.0_f64;
    let mut s = String::with_capacity(6144);
    let _ = writeln!(s, "1 1 1 rg 0 0 {page_w:.1} {page_h:.1} re f");

    let layer_name = opts
        .tile_layer_id
        .as_deref()
        .and_then(|lid| {
            layout
                .layers
                .as_ref()
                .and_then(|ls| ls.iter().find(|l| l.id == lid))
                .map(|l| l.name.as_str())
        })
        .unwrap_or(if is_de { "Alle Ebenen" } else { "All Layers" });

    let badge = PdfBadge {
        name: if is_de { "1:1 Schablonen-Index" } else { "1:1 Poster Tile Map" },
        color_rgb: (0.01, 0.52, 0.78),
        elev_line: format!(
            "{} {} ({}x{} Grid)",
            opts.paper_format.label(),
            if opts.landscape { "Landscape" } else { "Portrait" },
            plan.cols,
            plan.rows
        ),
        count_line: if is_de {
            format!("{} druckbare Kacheln · Ueberlappung {:.0} mm", plan.non_empty_count, opts.tile_overlap_mm)
        } else {
            format!("{} printable tiles · Overlap {:.0} mm", plan.non_empty_count, opts.tile_overlap_mm)
        },
    };
    let subtitle = if is_de {
        format!("1:1 Schablonendruck ({layer_name}) · Massstab 1:1 bei 100% Druckgroesse")
    } else {
        format!("1:1 Tiled Template ({layer_name}) · Print at 100% / Actual Size")
    };
    let header_rule_y = write_pdf_page_header(&mut s, page_w, page_h, margin, &layout.name, &subtitle, &badge);
    let footer_left = if is_de {
        "Tipp: Im Druckdialog 'Tatsaechliche Groesse (100%)' waehlen und mit den Passkreuzen verkleben."
    } else {
        "Tip: Select 'Actual Size (100%)' in print dialog and align sheets using corner crosshairs."
    };
    let footer_right = format!("Page 1 of {total_pages}");
    let footer_rule_y = write_pdf_page_footer(&mut s, page_w, margin, footer_left, &footer_right);

    let body_x = margin;
    let body_y = footer_rule_y + 8.0;
    let body_w = page_w - margin * 2.0;
    let body_h = (header_rule_y - 8.0 - body_y).max(80.0);
    let _ = writeln!(
        s,
        "0.89 0.91 0.94 RG 0.7 w {body_x:.1} {body_y:.1} {body_w:.1} {body_h:.1} re S"
    );

    let grid_min_x = plan.bounds.0;
    let grid_max_x = plan
        .tiles
        .iter()
        .map(|t| t.max_x_mm)
        .fold(plan.bounds.1, f64::max);
    let grid_min_y = plan.bounds.2;
    let grid_max_y = plan
        .tiles
        .iter()
        .map(|t| t.max_y_mm)
        .fold(plan.bounds.3, f64::max);

    let span_x = (grid_max_x - grid_min_x).max(100.0);
    let span_y = (grid_max_y - grid_min_y).max(100.0);
    let pad = 12.0_f64;
    let scale = ((body_w - pad * 2.0) / span_x).min((body_h - pad * 2.0) / span_y);
    let off_x = body_x + (body_w - span_x * scale) * 0.5;
    let off_y = body_y + (body_h - span_y * scale) * 0.5;

    let to_pdf = |wx: f64, wy: f64| -> (f64, f64) {
        let px = off_x + (wx - grid_min_x) * scale;
        let py = body_y + body_h - (off_y - body_y) - (wy - grid_min_y) * scale;
        (px, py)
    };

    plan_page::render_plan_viewport(
        &mut s,
        layout,
        catalogs,
        opts,
        terrain_maps,
        opts.tile_layer_id.as_deref(),
        body_x,
        body_y,
        body_w,
        body_h,
        grid_min_x,
        grid_max_x,
        grid_min_y,
        grid_max_y,
        scale,
        &to_pdf,
    );

    // Tile Grid Overlay on Index Map
    for tile in &plan.tiles {
        let (x0, y_top) = to_pdf(tile.min_x_mm, tile.min_y_mm);
        let (x1, y_bot) = to_pdf(tile.max_x_mm, tile.max_y_mm);
        let w = (x1 - x0).abs();
        let h = (y_top - y_bot).abs();
        let rx = x0.min(x1);
        let ry = y_top.min(y_bot);
        if opts.tile_skip_empty && !tile.has_content {
            let _ = writeln!(
                s,
                "0.92 0.94 0.96 RG 0.45 w [2 2] 0 d {rx:.2} {ry:.2} {w:.2} {h:.2} re S [] 0 d"
            );
            let _ = writeln!(
                s,
                "0.68 0.73 0.80 rg BT /F1 7.5 Tf {:.1} {:.1} Td ({}) Tj ET",
                rx + 4.0,
                ry + h - 10.0,
                tile.label
            );
        } else {
            let _ = writeln!(
                s,
                "0.01 0.52 0.78 RG 0.9 w {rx:.2} {ry:.2} {w:.2} {h:.2} re S"
            );
            let _ = writeln!(
                s,
                "0.01 0.52 0.78 rg BT /F2 9 Tf {:.1} {:.1} Td ({}) Tj ET",
                rx + 4.0,
                ry + h - 11.5,
                tile.label
            );
        }
    }

    s
}

#[allow(clippy::too_many_arguments)]
fn draw_single_1to1_tile_page(
    layout: &Layout,
    catalogs: &[Catalog],
    opts: &BlueprintExportOptions,
    terrain_maps: &super::terrain::PdfTerrainMaps,
    plan: &TileGridPlan,
    tile: &TileCell,
    page_w: f64,
    page_h: f64,
    page_num: usize,
    total_pages: usize,
    is_de: bool,
) -> String {
    let margin_pt = 10.0 * PT_PER_MM;
    let print_w_pt = plan.print_w_mm * PT_PER_MM;
    let print_h_pt = plan.print_h_mm * PT_PER_MM;
    let body_x = margin_pt;
    let body_y = margin_pt;

    let mut s = String::with_capacity(6144);
    let _ = writeln!(s, "1 1 1 rg 0 0 {page_w:.2} {page_h:.2} re f");

    let to_pdf = |wx: f64, wy: f64| -> (f64, f64) {
        let px = body_x + (wx - tile.min_x_mm) * PT_PER_MM;
        let py = body_y + print_h_pt - (wy - tile.min_y_mm) * PT_PER_MM;
        (px, py)
    };

    plan_page::render_plan_viewport(
        &mut s,
        layout,
        catalogs,
        opts,
        terrain_maps,
        opts.tile_layer_id.as_deref(),
        body_x,
        body_y,
        print_w_pt,
        print_h_pt,
        tile.min_x_mm,
        tile.max_x_mm,
        tile.min_y_mm,
        tile.max_y_mm,
        PT_PER_MM,
        &to_pdf,
    );

    // Printable border
    let _ = writeln!(
        s,
        "0.58 0.64 0.72 RG 0.6 w {body_x:.2} {body_y:.2} {print_w_pt:.2} {print_h_pt:.2} re S"
    );

    // Dashed overlap trim guides + corner crosshairs
    let ov_pt = (opts.tile_overlap_mm.clamp(0.0, 40.0) * PT_PER_MM).min(print_w_pt * 0.25);
    if ov_pt > 2.0 {
        let x_left = body_x + ov_pt;
        let x_right = body_x + print_w_pt - ov_pt;
        let y_bot = body_y + ov_pt;
        let y_top = body_y + print_h_pt - ov_pt;
        let _ = writeln!(s, "0.64 0.70 0.78 RG 0.45 w [4 3] 0 d");
        if tile.col > 0 {
            let _ = writeln!(s, "{x_left:.2} {body_y:.2} m {x_left:.2} {:.2} l S", body_y + print_h_pt);
        }
        if tile.col + 1 < plan.cols {
            let _ = writeln!(s, "{x_right:.2} {body_y:.2} m {x_right:.2} {:.2} l S", body_y + print_h_pt);
        }
        if tile.row + 1 < plan.rows {
            let _ = writeln!(s, "{body_x:.2} {y_bot:.2} m {:.2} {y_bot:.2} l S", body_x + print_w_pt);
        }
        if tile.row > 0 {
            let _ = writeln!(s, "{body_x:.2} {y_top:.2} m {:.2} {y_top:.2} l S", body_x + print_w_pt);
        }
        let _ = writeln!(s, "[] 0 d");
        draw_crosshair(&mut s, x_left, y_top);
        draw_crosshair(&mut s, x_right, y_top);
        draw_crosshair(&mut s, x_left, y_bot);
        draw_crosshair(&mut s, x_right, y_bot);
    }

    // Header band above printable rectangle
    let hdr_y = body_y + print_h_pt + 8.0;
    let neighbors = format!(
        "{}{}{}{}",
        if tile.col > 0 { format!("  <- {}{}", excel_col_label(tile.col - 1), tile.row + 1) } else { String::new() },
        if tile.col + 1 < plan.cols { format!("  -> {}{}", excel_col_label(tile.col + 1), tile.row + 1) } else { String::new() },
        if tile.row > 0 { format!("  ^ {}{}", tile.label.chars().take_while(|c| c.is_alphabetic()).collect::<String>(), tile.row) } else { String::new() },
        if tile.row + 1 < plan.rows { format!("  v {}{}", tile.label.chars().take_while(|c| c.is_alphabetic()).collect::<String>(), tile.row + 2) } else { String::new() },
    );
    let _ = writeln!(
        s,
        "0.06 0.09 0.16 rg BT /F2 10 Tf {body_x:.1} {hdr_y:.1} Td ({} · Tile {}{}) Tj ET",
        pdf_escape(&layout.name),
        tile.label,
        pdf_escape(&neighbors)
    );
    let page_lbl = format!("1:1 ({} mm) · Page {page_num}/{total_pages}", opts.paper_format.label());
    let _ = writeln!(
        s,
        "0.39 0.45 0.55 rg BT /F1 8 Tf {:.1} {hdr_y:.1} Td ({}) Tj ET",
        (body_x + print_w_pt - page_lbl.len() as f64 * 4.2).max(body_x + 180.0),
        pdf_escape(&page_lbl)
    );

    // 100 mm Calibration Check Ruler (bottom-left margin inside printable box)
    let cal_pt = 100.0 * PT_PER_MM;
    let rx = body_x + 10.0;
    let ry = body_y + 8.0;
    let _ = writeln!(
        s,
        "1 1 1 rg 0.06 0.09 0.16 RG 0.8 w {:.1} {:.1} {:.1} 14 re B",
        rx - 4.0,
        ry - 4.0,
        cal_pt + 165.0
    );
    let _ = writeln!(
        s,
        "0.06 0.09 0.16 RG 1.3 w {rx:.2} {ry:.2} m {:.2} {ry:.2} l {rx:.2} {:.2} m {rx:.2} {:.2} l {:.2} {:.2} m {:.2} {:.2} l S",
        rx + cal_pt,
        ry - 3.0,
        ry + 3.0,
        rx + cal_pt,
        ry - 3.0,
        rx + cal_pt,
        ry + 3.0
    );
    let cal_txt = if is_de {
        "100 mm Kontrollmass (100% Druck)"
    } else {
        "100 mm Check Scale (Print 100%)"
    };
    let _ = writeln!(
        s,
        "0.06 0.09 0.16 rg BT /F2 7 Tf {:.1} {:.1} Td ({cal_txt}) Tj ET",
        rx + cal_pt + 6.0,
        ry - 2.2
    );

    s
}

pub fn export_tiled_poster_pdf(
    layout: &Layout,
    catalogs: &[Catalog],
    opts: &BlueprintExportOptions,
    is_de: bool,
) -> Vec<u8> {
    let (page_w, page_h) = opts.paper_format.dimensions_pt(opts.landscape);
    let terrain_maps = super::terrain::PdfTerrainMaps::build(layout);
    let plan = compute_tile_grid_plan(layout, catalogs, opts);

    let mut active_tiles: Vec<&TileCell> = plan
        .tiles
        .iter()
        .filter(|t| !opts.tile_skip_empty || t.has_content)
        .collect();
    if active_tiles.is_empty() {
        if let Some(first) = plan.tiles.first() {
            active_tiles.push(first);
        }
    }

    let total_pages = (opts.tile_include_index_page as usize) + active_tiles.len();
    let mut page_streams = Vec::with_capacity(total_pages.max(1));
    let mut page_num = 1usize;

    if opts.tile_include_index_page {
        page_streams.push(draw_tile_index_page(
            layout,
            catalogs,
            opts,
            &terrain_maps,
            &plan,
            page_w,
            page_h,
            total_pages,
            is_de,
        ));
        page_num += 1;
    }

    for tile in active_tiles {
        page_streams.push(draw_single_1to1_tile_page(
            layout,
            catalogs,
            opts,
            &terrain_maps,
            &plan,
            tile,
            page_w,
            page_h,
            page_num,
            total_pages,
            is_de,
        ));
        page_num += 1;
    }

    super::assemble_pdf_pages(&page_streams, page_w, page_h)
}
