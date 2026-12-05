use super::*;
use crate::board_tools::{get_baseboard_polygon, get_baseboards_slice};
use crate::export::{layout_bounds, sample_track_branches_world, TileGridPlan};

pub(super) fn parse_layer_swatch(hex: Option<&str>) -> Color32 {
    let Some(raw) = hex else {
        return Color32::from_rgb(56, 189, 248);
    };
    let h = raw.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(56, 189, 248)
}

pub(super) fn draw_mini_plan_preview(
    ui: &mut egui::Ui,
    app: &RailbenchApp,
    filter_layer_id: Option<&str>,
    terrain_only: bool,
    aspect_w_over_h: f32,
    tile_grid: Option<&TileGridPlan>,
) {
    let avail_w = ui.available_width().clamp(160.0, 360.0);
    let preview_h = (avail_w / aspect_w_over_h).clamp(110.0, 260.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(avail_w, preview_h), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    // Crisp white paper background
    painter.rect_filled(rect, CornerRadius::same(4), Color32::WHITE);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)),
        egui::StrokeKind::Inside,
    );

    let (min_x, max_x, min_y, max_y) = layout_bounds(&app.layout, &app.catalogs);
    let span_x = (max_x - min_x).max(100.0);
    let span_y = (max_y - min_y).max(100.0);
    let pad = 10.0_f32;
    let sx = (rect.width() - pad * 2.0) as f64 / span_x;
    let sy = (rect.height() - pad * 2.0) as f64 / span_y;
    let scale = sx.min(sy);
    let ox = rect.min.x as f64 + (rect.width() as f64 - span_x * scale) * 0.5;
    let oy = rect.min.y as f64 + (rect.height() as f64 - span_y * scale) * 0.5;

    let to_scr = |wx: f64, wy: f64| -> egui::Pos2 {
        egui::pos2(
            (ox + (wx - min_x) * scale) as f32,
            (oy + (wy - min_y) * scale) as f32,
        )
    };

    if app.export_opts.show_grid {
        let grid_col = Color32::from_rgba_unmultiplied(148, 163, 184, 70);
        let sx = (min_x / 500.0).ceil() as i64;
        let ex = (max_x / 500.0).floor() as i64;
        let sy = (min_y / 500.0).ceil() as i64;
        let ey = (max_y / 500.0).floor() as i64;
        if (ex - sx) <= 40 && (ey - sy) <= 40 {
            for ix in sx..=ex {
                let a = to_scr(ix as f64 * 500.0, min_y);
                let b = to_scr(ix as f64 * 500.0, max_y);
                painter.line_segment([a, b], Stroke::new(0.6_f32, grid_col));
            }
            for iy in sy..=ey {
                let a = to_scr(min_x, iy as f64 * 500.0);
                let b = to_scr(max_x, iy as f64 * 500.0);
                painter.line_segment([a, b], Stroke::new(0.6_f32, grid_col));
            }
        }
    }

    if app.export_opts.show_baseboards {
        let fill_surface =
            crate::export::should_fill_board_surface(&app.export_opts, filter_layer_id, terrain_only);
        for bb in get_baseboards_slice(&app.layout) {
            if !bb.enabled {
                continue;
            }
            let poly = get_baseboard_polygon(&bb);
            if poly.len() >= 3 {
                let stroke_col = if fill_surface {
                    let (fr, sr) = crate::export::export_board_surface_rgb(&bb.style);
                    let fill_col = Color32::from_rgb(
                        (fr[0] * 255.0).round() as u8,
                        (fr[1] * 255.0).round() as u8,
                        (fr[2] * 255.0).round() as u8,
                    );
                    for tri in crate::board_tools::triangulate_polygon_with_holes(&poly, &[]) {
                        let tpts = vec![
                            to_scr(tri[0].x, tri[0].y),
                            to_scr(tri[1].x, tri[1].y),
                            to_scr(tri[2].x, tri[2].y),
                        ];
                        painter.add(egui::Shape::convex_polygon(tpts, fill_col, Stroke::NONE));
                    }
                    Color32::from_rgb(
                        (sr[0] * 255.0).round() as u8,
                        (sr[1] * 255.0).round() as u8,
                        (sr[2] * 255.0).round() as u8,
                    )
                } else {
                    Color32::from_rgb(148, 163, 184)
                };
                let pts: Vec<egui::Pos2> = poly.iter().map(|p| to_scr(p.x, p.y)).collect();
                painter.add(egui::Shape::closed_line(pts, Stroke::new(1.0_f32, stroke_col)));
            }
        }
    }

    // Topographic terrain, heightfields & mountains matching 2D view (underneath tracks)
    let draw_terrain =
        terrain_only || !(app.export_opts.separate_terrain_page && filter_layer_id.is_some());
    let terrain_layer_filter = if terrain_only { None } else { filter_layer_id };
    if draw_terrain {
        crate::export::draw_terrain_white_paper_preview(
            &painter,
            &app.layout,
            &app.canvas_2d_cache,
            &app.export_opts,
            terrain_layer_filter,
            &to_scr,
        );
    }

    let draw_pass = |ghost: bool| {
        for p in &app.layout.pieces {
            let p_lid = p.layer_id.as_deref().unwrap_or("layer-1");
            let matches = !terrain_only && filter_layer_id.is_none_or(|lid| lid == p_lid);
            if ghost && matches {
                continue;
            }
            if !ghost && !matches {
                continue;
            }
            let entry = crate::catalog::find_entry(&app.catalogs, &p.catalog_id);
            let kind = entry.map(|e| e.kind.as_str()).unwrap_or("");
            let is_road = crate::catalog::is_road_id(&app.catalogs, &p.catalog_id);
            let col = if ghost {
                Color32::from_rgba_unmultiplied(148, 163, 184, 150)
            } else if app.export_opts.monochrome {
                Color32::from_rgb(30, 41, 59)
            } else if is_road {
                Color32::from_rgb(71, 85, 105)
            } else {
                match kind {
                    "curve" => Color32::from_rgb(37, 99, 235),
                    "turnout-left" | "turnout-right" | "curved-turnout-left" | "curved-turnout-right" | "three-way" | "double-slip" => {
                        Color32::from_rgb(217, 119, 6)
                    }
                    "flex" => Color32::from_rgb(8, 145, 178),
                    _ => Color32::from_rgb(2, 132, 199),
                }
            };
            let w = if ghost { 0.85_f32 } else { 1.8_f32 };
            for br in sample_track_branches_world(p, entry) {
                if br.len() < 2 {
                    continue;
                }
                let pts: Vec<egui::Pos2> = br.iter().map(|pt| to_scr(pt.x, pt.y)).collect();
                painter.add(egui::Shape::line(pts, Stroke::new(w, col)));
            }
        }
    };

    if terrain_only {
        draw_pass(true);
    } else {
        if filter_layer_id.is_some() && app.export_opts.ghost_other_layers {
            draw_pass(true);
        }
        draw_pass(false);
    }

    if !terrain_only && app.export_opts.show_labels && app.layout.pieces.len() <= 160 {
        let lbl_col = if app.export_opts.monochrome {
            Color32::from_rgb(30, 41, 59)
        } else {
            Color32::from_rgb(15, 23, 42)
        };
        for p in &app.layout.pieces {
            let p_lid = p.layer_id.as_deref().unwrap_or("layer-1");
            if let Some(flid) = filter_layer_id {
                if flid != p_lid {
                    continue;
                }
            }
            let pos = to_scr(p.transform.x, p.transform.y);
            painter.text(
                pos + egui::vec2(0.0, -5.0),
                egui::Align2::CENTER_CENTER,
                &p.catalog_id,
                egui::FontId::proportional(7.5),
                lbl_col,
            );
        }
    }

    // Real 2D top-view projected buildings in live Print Preview (toggleable via show_models)
    if !terrain_only && app.export_opts.show_models {
        if let Some(models) = &app.layout.models {
            for (mi, m) in models.iter().enumerate() {
                let m_lid = m.layer_id.as_deref().unwrap_or("layer-1");
                if let Some(flid) = filter_layer_id {
                    if flid != m_lid {
                        continue;
                    }
                }
                if matches!(m.builtin_id.as_deref(), Some("mountain") | Some("ground-terrain")) {
                    continue;
                }
                let mesh_opt = app.canvas_2d_cache.model_top_mesh(mi);
                let owned_mesh;
                let mesh_ref = if let Some(cached) = mesh_opt {
                    cached
                } else {
                    owned_mesh = crate::canvas2d::build_model_top_view_mesh_2d(m);
                    &owned_mesh
                };
                if !mesh_ref.tris.is_empty() {
                    let rad = m.transform.rotation.to_radians();
                    let (sin_r, cos_r) = rad.sin_cos();
                    let mut egui_mesh = egui::Mesh::default();
                    egui_mesh.vertices.reserve(mesh_ref.tris.len() * 3);
                    egui_mesh.indices.reserve(mesh_ref.tris.len() * 3);
                    for (pts, cols) in &mesh_ref.tris {
                        let base = egui_mesh.vertices.len() as u32;
                        for k in 0..3 {
                            let lx = pts[k][0] as f64;
                            let ly = pts[k][1] as f64;
                            let wx = m.transform.x + lx * cos_r - ly * sin_r;
                            let wy = m.transform.y + lx * sin_r + ly * cos_r;
                            let sp = to_scr(wx, wy);
                            let c = if app.export_opts.monochrome {
                                let lum = ((cols[k].r() as u16 * 77
                                    + cols[k].g() as u16 * 150
                                    + cols[k].b() as u16 * 29)
                                    >> 8) as u8;
                                Color32::from_rgb(lum, lum, lum)
                            } else {
                                cols[k]
                            };
                            egui_mesh.vertices.push(egui::epaint::Vertex {
                                pos: sp,
                                uv: egui::epaint::WHITE_UV,
                                color: c,
                            });
                        }
                        egui_mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
                    }
                    painter.add(egui::Shape::mesh(egui_mesh));
                }
            }
        }
    }

    // Foreground mountain summit labels with white halo pill drawn ON TOP of tracks & buildings
    if draw_terrain {
        crate::export::draw_terrain_labels_white_paper_preview(
            &painter,
            &app.layout,
            &app.canvas_2d_cache,
            &app.export_opts,
            terrain_layer_filter,
            scale,
            &to_scr,
        );
    }

    if let Some(tp) = tile_grid {
        for tile in &tp.tiles {
            let p0 = to_scr(tile.min_x_mm, tile.min_y_mm);
            let p1 = to_scr(tile.max_x_mm, tile.max_y_mm);
            let r = egui::Rect::from_two_pos(p0, p1);
            let skipped = app.export_opts.tile_skip_empty && !tile.has_content;
            let (stroke_col, fill_col, txt_col) = if skipped {
                (
                    Color32::from_rgba_unmultiplied(148, 163, 184, 120),
                    Color32::from_rgba_unmultiplied(148, 163, 184, 32),
                    Color32::from_rgb(148, 163, 184),
                )
            } else {
                (
                    Color32::from_rgb(2, 132, 199),
                    Color32::TRANSPARENT,
                    Color32::from_rgb(2, 132, 199),
                )
            };
            if fill_col != Color32::TRANSPARENT {
                painter.rect_filled(r, 0.0, fill_col);
            }
            painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);
            if r.width() >= 14.0 && r.height() >= 12.0 {
                painter.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    &tile.label,
                    egui::FontId::monospace(8.5),
                    txt_col,
                );
            }
        }
    }
}

