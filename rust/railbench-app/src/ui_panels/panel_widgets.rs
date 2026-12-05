use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind};

use crate::terrain_tools::TerrainBrushMode;
use crate::theme::RailbenchPalette;

/// Modern 3-segment pill switcher used at the top of the Terrain and Board sidebar tabs.
pub(super) fn draw_segmented_3(
    ui: &mut egui::Ui,
    p: RailbenchPalette,
    current: &mut u8,
    labels: [&str; 3],
) {
    Frame::new()
        .fill(p.bg_input)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(3))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            let total_w = ui.available_width();
            let gap = 3.0;
            let btn_w = ((total_w - gap * 2.0) / 3.0).max(56.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (idx, lbl) in labels.iter().enumerate() {
                    let active = *current == idx as u8;
                    let fill = if active { p.primary } else { Color32::TRANSPARENT };
                    let tc = if active { Color32::WHITE } else { p.text_sub };
                    let resp = ui.add_sized(
                        [btn_w, 24.0],
                        egui::Button::new(RichText::new(*lbl).strong().size(11.0).color(tc))
                            .fill(fill)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(6)),
                    );
                    if resp.clicked() {
                        *current = idx as u8;
                    }
                }
            });
        });
}

/// Miniature vector icon for each Terrain Sculpt brush tool.
pub(super) fn draw_brush_glyph(painter: &egui::Painter, rect: Rect, mode: TerrainBrushMode, col: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.42;
    let st = Stroke::new(1.6_f32, col);
    match mode {
        TerrainBrushMode::SculptRaise => {
            painter.add(Shape::line(
                vec![
                    Pos2::new(c.x - s, c.y + s * 0.65),
                    Pos2::new(c.x, c.y - s * 0.65),
                    Pos2::new(c.x + s, c.y + s * 0.65),
                ],
                st,
            ));
        }
        TerrainBrushMode::SculptLower => {
            painter.add(Shape::line(
                vec![
                    Pos2::new(c.x - s, c.y - s * 0.55),
                    Pos2::new(c.x, c.y + s * 0.65),
                    Pos2::new(c.x + s, c.y - s * 0.55),
                ],
                st,
            ));
        }
        TerrainBrushMode::SculptSmooth => {
            let mut pts = Vec::with_capacity(7);
            for i in 0..=6 {
                let u = i as f32 / 6.0;
                let x = c.x - s + 2.0 * s * u;
                let y = c.y - (u * std::f32::consts::TAU).sin() * (s * 0.45);
                pts.push(Pos2::new(x, y));
            }
            painter.add(Shape::line(pts, st));
        }
        TerrainBrushMode::SculptFlatten => {
            painter.add(Shape::line(
                vec![
                    Pos2::new(c.x - s, c.y + s * 0.55),
                    Pos2::new(c.x - s * 0.45, c.y - s * 0.35),
                    Pos2::new(c.x + s * 0.45, c.y - s * 0.35),
                    Pos2::new(c.x + s, c.y + s * 0.55),
                ],
                st,
            ));
        }
        TerrainBrushMode::SculptGrade => {
            painter.line_segment(
                [Pos2::new(c.x - s, c.y + s * 0.55), Pos2::new(c.x + s, c.y - s * 0.45)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - s, c.y + s * 0.55), Pos2::new(c.x + s, c.y + s * 0.55)],
                Stroke::new(1.1_f32, col),
            );
        }
        TerrainBrushMode::SculptBiome => {
            painter.circle_filled(Pos2::new(c.x - s * 0.3, c.y - s * 0.2), s * 0.38, col);
            painter.circle_stroke(Pos2::new(c.x + s * 0.32, c.y + s * 0.22), s * 0.36, st);
        }
        _ => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.7, c.y - s * 0.7), Pos2::new(c.x + s * 0.7, c.y + s * 0.7)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.7, c.y - s * 0.7), Pos2::new(c.x - s * 0.7, c.y + s * 0.7)],
                st,
            );
        }
    }
}

/// Miniature visual thumbnail for Mountain & Landscape Stamps.
pub(super) fn draw_stamp_preview(painter: &egui::Painter, rect: Rect, kind: &str, bg: Color32, border: Color32) {
    painter.rect(rect, CornerRadius::same(6), bg, Stroke::new(1.0, border), StrokeKind::Inside);
    let p = painter.with_clip_rect(rect.shrink(1.0));
    let pt = |fx: f32, fy: f32| Pos2::new(rect.min.x + rect.width() * fx, rect.min.y + rect.height() * fy);
    match kind {
        "single" => {
            p.add(Shape::convex_polygon(
                vec![pt(0.12, 0.84), pt(0.50, 0.18), pt(0.88, 0.84)],
                Color32::from_rgb(100, 116, 139),
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![pt(0.36, 0.42), pt(0.50, 0.18), pt(0.64, 0.42)],
                Color32::from_rgb(241, 245, 249),
                Stroke::NONE,
            ));
        }
        "corner" => {
            p.add(Shape::convex_polygon(
                vec![pt(0.10, 0.84), pt(0.34, 0.24), pt(0.72, 0.84)],
                Color32::from_rgb(71, 85, 105),
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![pt(0.38, 0.84), pt(0.68, 0.34), pt(0.92, 0.84)],
                Color32::from_rgb(100, 116, 139),
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![pt(0.24, 0.44), pt(0.34, 0.24), pt(0.47, 0.44)],
                Color32::from_rgb(241, 245, 249),
                Stroke::NONE,
            ));
        }
        "ridge" => {
            for (x0, xm, x1, ym, col) in [
                (0.06, 0.28, 0.52, 0.34, Color32::from_rgb(71, 85, 105)),
                (0.28, 0.52, 0.78, 0.22, Color32::from_rgb(100, 116, 139)),
                (0.54, 0.76, 0.96, 0.38, Color32::from_rgb(71, 85, 105)),
            ] {
                p.add(Shape::convex_polygon(
                    vec![pt(x0, 0.84), pt(xm, ym), pt(x1, 0.84)],
                    col,
                    Stroke::NONE,
                ));
            }
        }
        "lake" => {
            p.circle_filled(pt(0.46, 0.54), rect.width() * 0.26, Color32::from_rgb(14, 165, 233));
            p.circle_filled(pt(0.60, 0.50), rect.width() * 0.20, Color32::from_rgb(56, 189, 248));
            p.line_segment(
                [pt(0.32, 0.52), pt(0.56, 0.52)],
                Stroke::new(1.1, Color32::from_rgba_unmultiplied(255, 255, 255, 160)),
            );
        }
        "river" => {
            let mut pts = Vec::with_capacity(8);
            for i in 0..=7 {
                let u = i as f32 / 7.0;
                pts.push(pt(0.12 + 0.76 * u, 0.52 + (u * std::f32::consts::TAU).sin() * 0.20));
            }
            p.add(Shape::line(pts, Stroke::new(5.0, Color32::from_rgb(14, 165, 233))));
        }
        "sand" => {
            p.rect_filled(
                Rect::from_min_max(pt(0.10, 0.50), pt(0.90, 0.84)),
                CornerRadius::same(4),
                Color32::from_rgb(234, 179, 8),
            );
            p.circle_filled(pt(0.35, 0.54), rect.width() * 0.22, Color32::from_rgb(250, 204, 21));
        }
        "dirt" => {
            p.add(Shape::convex_polygon(
                vec![pt(0.12, 0.84), pt(0.45, 0.36), pt(0.88, 0.84)],
                Color32::from_rgb(146, 64, 14),
                Stroke::NONE,
            ));
        }
        _ => {
            p.circle_filled(pt(0.36, 0.72), rect.width() * 0.32, Color32::from_rgb(22, 163, 74));
            p.circle_filled(pt(0.68, 0.76), rect.width() * 0.28, Color32::from_rgb(34, 197, 94));
        }
    }
}

/// Draws a miniature silhouette for a baseboard shape (Rect, L, U, T, Triangle, Custom Polygon).
pub(super) fn draw_board_shape_icon(painter: &egui::Painter, rect: Rect, shape: &str, col: Color32) {
    let pt = |fx: f32, fy: f32| Pos2::new(rect.min.x + rect.width() * fx, rect.min.y + rect.height() * fy);
    let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 70);
    let st = Stroke::new(1.4_f32, col);
    match shape {
        "l-shape" => {
            painter.rect_filled(Rect::from_min_max(pt(0.16, 0.16), pt(0.46, 0.84)), 1.0, fill);
            painter.rect_filled(Rect::from_min_max(pt(0.46, 0.54), pt(0.84, 0.84)), 1.0, fill);
            painter.add(Shape::closed_line(
                vec![
                    pt(0.16, 0.16),
                    pt(0.46, 0.16),
                    pt(0.46, 0.54),
                    pt(0.84, 0.54),
                    pt(0.84, 0.84),
                    pt(0.16, 0.84),
                ],
                st,
            ));
        }
        "u-shape" => {
            painter.rect_filled(Rect::from_min_max(pt(0.14, 0.16), pt(0.38, 0.84)), 1.0, fill);
            painter.rect_filled(Rect::from_min_max(pt(0.62, 0.16), pt(0.86, 0.84)), 1.0, fill);
            painter.rect_filled(Rect::from_min_max(pt(0.38, 0.16), pt(0.62, 0.42)), 1.0, fill);
            painter.add(Shape::closed_line(
                vec![
                    pt(0.14, 0.16),
                    pt(0.86, 0.16),
                    pt(0.86, 0.84),
                    pt(0.62, 0.84),
                    pt(0.62, 0.42),
                    pt(0.38, 0.42),
                    pt(0.38, 0.84),
                    pt(0.14, 0.84),
                ],
                st,
            ));
        }
        "t-shape" => {
            painter.rect_filled(Rect::from_min_max(pt(0.14, 0.16), pt(0.86, 0.44)), 1.0, fill);
            painter.rect_filled(Rect::from_min_max(pt(0.38, 0.44), pt(0.62, 0.84)), 1.0, fill);
            painter.add(Shape::closed_line(
                vec![
                    pt(0.14, 0.16),
                    pt(0.86, 0.16),
                    pt(0.86, 0.44),
                    pt(0.62, 0.44),
                    pt(0.62, 0.84),
                    pt(0.38, 0.84),
                    pt(0.38, 0.44),
                    pt(0.14, 0.44),
                ],
                st,
            ));
        }
        "triangle" => {
            painter.add(Shape::convex_polygon(
                vec![pt(0.16, 0.84), pt(0.16, 0.16), pt(0.84, 0.84)],
                fill,
                st,
            ));
        }
        "custom" => {
            painter.add(Shape::closed_line(
                vec![
                    pt(0.24, 0.18),
                    pt(0.76, 0.18),
                    pt(0.86, 0.56),
                    pt(0.56, 0.84),
                    pt(0.16, 0.66),
                ],
                st,
            ));
            for p in [pt(0.24, 0.18), pt(0.76, 0.18), pt(0.86, 0.56), pt(0.56, 0.84), pt(0.16, 0.66)] {
                painter.circle_filled(p, 1.8, col);
            }
        }
        _ => {
            painter.rect(
                Rect::from_min_max(pt(0.14, 0.24), pt(0.86, 0.76)),
                CornerRadius::same(2),
                fill,
                st,
                StrokeKind::Inside,
            );
        }
    }
}

/// Clickable 6-material swatch row for baseboard / wood-plate surface styles.
pub(super) fn draw_board_material_swatches(
    ui: &mut egui::Ui,
    p: RailbenchPalette,
    current_style: &mut String,
    is_de: bool,
) -> bool {
    let styles: &[(&str, &str, &str, Color32)] = &[
        ("wood", "Holz", "Wood", Color32::from_rgb(180, 132, 82)),
        ("dark-wood", "Dunkelholz", "Dark Wood", Color32::from_rgb(104, 68, 42)),
        ("plywood", "Sperrholz", "Plywood", Color32::from_rgb(218, 185, 136)),
        ("slate", "Schiefer", "Slate", Color32::from_rgb(71, 85, 105)),
        ("white", "Weiß", "White", Color32::from_rgb(241, 245, 249)),
        ("grass", "Grasmatte", "Grass Mat", Color32::from_rgb(45, 138, 66)),
    ];
    let mut changed = false;
    let cur_lbl = styles
        .iter()
        .find(|(id, _, _, _)| *id == current_style.as_str())
        .map(|(_, de, en, _)| if is_de { *de } else { *en })
        .unwrap_or(current_style.as_str());

    ui.horizontal(|ui| {
        ui.label(RichText::new(if is_de { "Oberfläche:" } else { "Surface:" }).size(11.0).color(p.text_sub));
        ui.label(RichText::new(cur_lbl).strong().size(10.5).color(p.text_main));
    });
    ui.add_space(3.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        for &(id, de, en, col) in styles {
            let sel = current_style.as_str() == id;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(26.0, 22.0), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::same(5), col);
            let st = if sel {
                Stroke::new(2.2, p.primary)
            } else {
                Stroke::new(1.0, p.border_main)
            };
            ui.painter().rect_stroke(rect, CornerRadius::same(5), st, StrokeKind::Inside);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.on_hover_text(if is_de { de } else { en }).clicked() {
                *current_style = id.into();
                changed = true;
            }
        }
    });
    changed
}
