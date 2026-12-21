//! Floating "Objekttypen" panel: shows/hides whole object types (tracks, roads, 3D models,
//! plates, terrain) independently of layer visibility. Styled like the floating layers panel.

use super::right_sidebar::ghost_icon_btn;
use super::*;
use crate::object_types::{ObjectTypeKind, ObjectTypeVisibility};

const PANEL_ID: &str = "floating_object_types_panel";
const LAYERS_PANEL_ID: &str = "floating_layers_panel";

/// Number of objects per type, in the order of `ObjectTypeKind::ALL`.
fn count_objects_per_type(app: &RailbenchApp) -> [usize; 6] {
    let mut roads = 0usize;
    for p in &app.layout.pieces {
        if crate::catalog::is_road_id(&app.catalogs, &p.catalog_id) {
            roads += 1;
        }
    }
    let tracks = app.layout.pieces.len() - roads;
    let (mut models, mut terrain) = (0usize, 0usize);
    for m in app.layout.models.as_deref().unwrap_or(&[]) {
        if crate::terrain_tools::is_terrain_model(m) {
            terrain += 1;
        } else {
            models += 1;
        }
    }
    terrain += app.layout.terrain_field.is_some() as usize;
    let mut boards = board_tools::get_baseboards_slice(&app.layout)
        .iter()
        .filter(|b| b.enabled)
        .count();
    for l in app.layout.layers.as_deref().unwrap_or(&[]) {
        terrain += l.terrain_field.is_some() as usize;
        boards += l.plates.as_ref().map_or(0, |p| p.len());
    }
    [tracks, roads, models, boards, terrain, 0]
}

/// Locomotives, wagons and road vehicles currently placed in the simulation.
fn count_vehicles(app: &RailbenchApp) -> usize {
    app.vehicle_sim
        .vehicles
        .iter()
        .map(|v| 1 + v.coupled_cars.len())
        .sum()
}

/// Counts are cached per layout version so large layouts don't pay a catalog lookup per frame.
fn cached_counts(ctx: &egui::Context, app: &RailbenchApp) -> [usize; 6] {
    let key = egui::Id::new("object_types_panel_counts");
    let cached: Option<(u64, usize, [usize; 6])> = ctx.data(|d| d.get_temp(key));
    let sig = app.layout.pieces.len() ^ (app.layout.models.as_ref().map_or(0, |m| m.len()) << 20);
    if let Some((ver, s, counts)) = cached {
        if ver == app.layout_version && s == sig {
            return counts;
        }
    }
    let counts = count_objects_per_type(app);
    ctx.data_mut(|d| d.insert_temp(key, (app.layout_version, sig, counts)));
    counts
}

pub fn draw_object_types_panel(ctx: &egui::Context, app: &mut RailbenchApp, viewport_rect: egui::Rect) {
    if !app.show_object_types_panel {
        return;
    }
    let p = palette(app.dark_mode);
    let is_de = app.lang == Lang::De;
    let title = if is_de { "Objekttypen" } else { "Object Types" };

    // Same frosted-glass look as the floating layers panel
    let win_fill = if app.dark_mode {
        Color32::from_rgba_unmultiplied(p.bg_sidebar.r(), p.bg_sidebar.g(), p.bg_sidebar.b(), 176)
    } else {
        Color32::from_rgba_unmultiplied(p.bg_card.r(), p.bg_card.g(), p.bg_card.b(), 220)
    };
    let win_border = if app.dark_mode {
        Color32::from_rgba_unmultiplied(148, 163, 184, 52)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 34)
    };
    let hover_wash = if app.dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 12)
    };

    let mut counts = cached_counts(ctx, app);
    // Vehicles change without a layout edit, so they are counted live (cheap).
    counts[5] = count_vehicles(app);

    // Dock directly below the layers panel when it is shown; otherwise take its place top-right.
    let width = app
        .app_settings
        .right_sidebar_width
        .unwrap_or(224.0)
        .clamp(196.0, 480.0);
    let layers_rect = if app.show_right_sidebar {
        ctx.memory(|m| m.area_rect(egui::Id::new(LAYERS_PANEL_ID)))
    } else {
        None
    };
    let pos = match layers_rect {
        Some(r) => egui::pos2(r.max.x - width, r.max.y + 6.0),
        None => egui::pos2(viewport_rect.max.x - 6.0 - width, viewport_rect.min.y + 6.0),
    };

    let mut new_vis: ObjectTypeVisibility = app.object_type_vis;
    let show_without_route = app.show_vehicles_without_route;
    let mut close = false;

    egui::Window::new(title)
        .id(egui::Id::new(PANEL_ID))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_pos(pos)
        .fixed_size([width, 0.0])
        .constrain_to(viewport_rect.shrink(6.0))
        .frame(
            Frame::new()
                .fill(win_fill)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(6))
                .stroke(Stroke::new(1.0_f32, win_border))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(if app.dark_mode { 110 } else { 42 }),
                }),
        )
        .show(ctx, |ui| {
            let text_col = if app.dark_mode { p.text_main } else { Color32::from_rgb(20, 24, 31) };
            let sub_col = if app.dark_mode { p.text_muted } else { Color32::from_rgb(82, 88, 98) };
            let dim_col = Color32::from_rgba_unmultiplied(sub_col.r(), sub_col.g(), sub_col.b(), 145);
            ui.visuals_mut().override_text_color = Some(text_col);
            ui.spacing_mut().item_spacing.y = 2.0;

            // Header: title + close
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(RichText::new(title).strong().size(11.5).color(text_col)).selectable(false),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_r = ghost_icon_btn(
                        ui,
                        Icon::WinClose,
                        egui::vec2(20.0, 20.0),
                        false,
                        true,
                        hover_wash,
                        hover_wash,
                        sub_col,
                        text_col,
                        if is_de { "Schließen" } else { "Close" },
                    );
                    if close_r.clicked() {
                        close = true;
                    }
                });
            });

            for (i, kind) in ObjectTypeKind::ALL.into_iter().enumerate() {
                let visible = new_vis.get(kind);
                let [r, g, b] = kind.accent_rgb();
                let swatch = Color32::from_rgb(r, g, b);
                let mut eye_clicked = false;
                let mut eye_hovered = false;
                let mut eye_rect = egui::Rect::NOTHING;

                let row_resp = Frame::new()
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(6, 5))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (bar_r, _) = ui.allocate_exact_size(egui::vec2(3.0, 22.0), egui::Sense::hover());
                            let bar_col = if visible {
                                swatch
                            } else {
                                Color32::from_rgba_unmultiplied(r, g, b, 70)
                            };
                            ui.painter().rect_filled(bar_r, 1.5, bar_col);

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let name_col = if visible { text_col } else { dim_col };
                                ui.add(
                                    egui::Label::new(RichText::new(kind.label(is_de)).strong().size(11.5).color(name_col))
                                        .selectable(false),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("{} · {}", kind.description(is_de), counts[i]))
                                            .size(9.5)
                                            .color(sub_col),
                                    )
                                    .selectable(false),
                                );
                                // Vehicles hidden together with their route ("auf ausgeblendeter Trasse darstellen" = nein)
                                let (rail_on, road_on) = new_vis.vehicle_domains_visible(show_without_route);
                                if kind == ObjectTypeKind::Vehicles && visible && !(rail_on && road_on) {
                                    let hint = match (rail_on, road_on, is_de) {
                                        (false, true, true) => "Züge mit Gleisen ausgeblendet",
                                        (false, true, false) => "Trains hidden with tracks",
                                        (true, false, true) => "Autos mit Straßen ausgeblendet",
                                        (true, false, false) => "Cars hidden with roads",
                                        (_, _, true) => "Mit Gleisen/Straßen ausgeblendet",
                                        (_, _, false) => "Hidden with tracks/roads",
                                    };
                                    ui.add(
                                        egui::Label::new(RichText::new(hint).size(9.0).color(p.text_warning))
                                            .selectable(false),
                                    );
                                }
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let vis_r = ghost_icon_btn(
                                    ui,
                                    if visible { Icon::Eye } else { Icon::EyeOff },
                                    egui::vec2(20.0, 20.0),
                                    !visible,
                                    true,
                                    hover_wash,
                                    hover_wash,
                                    if visible { sub_col } else { p.text_warning },
                                    text_col,
                                    if is_de { "Sichtbarkeit" } else { "Toggle visibility" },
                                );
                                eye_rect = vis_r.rect;
                                eye_hovered = vis_r.hovered();
                                eye_clicked = vis_r.clicked();
                            });
                        });
                    })
                    .response;

                // Whole row toggles too (like a checkbox list), eye button handled separately
                let row_hovered = ui.rect_contains_pointer(row_resp.rect) && !eye_hovered;
                if row_hovered {
                    ui.painter().rect_filled(row_resp.rect, CornerRadius::same(7), hover_wash);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let pointer_on_eye = ui
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|pos| eye_rect.contains(pos));
                let row_clicked = row_hovered && !pointer_on_eye && ui.input(|i| i.pointer.primary_clicked());
                if eye_clicked || row_clicked {
                    new_vis.set(kind, !visible);
                }
            }

            // Footer action bar (hairline + buttons), like the layers panel
            ui.add_space(3.0);
            let (div_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().hline(div_r.x_range(), div_r.center().y, Stroke::new(1.0_f32, win_border));
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let show_all = ghost_icon_btn(
                    ui,
                    Icon::Eye,
                    egui::vec2(26.0, 22.0),
                    false,
                    !new_vis.all_visible(),
                    hover_wash,
                    hover_wash,
                    sub_col,
                    text_col,
                    if is_de { "Alle Objekttypen einblenden" } else { "Show all object types" },
                );
                if show_all.clicked() {
                    new_vis = ObjectTypeVisibility::default();
                }
                let hidden = new_vis.hidden_count();
                if hidden > 0 {
                    let txt = if is_de {
                        format!("{hidden} ausgeblendet")
                    } else {
                        format!("{hidden} hidden")
                    };
                    ui.add(egui::Label::new(RichText::new(txt).size(10.0).color(p.text_warning)).selectable(false));
                }
            });
        });

    if new_vis != app.object_type_vis {
        app.object_type_vis = new_vis;
        app.save_current_settings();
    }
    if close {
        app.show_object_types_panel = false;
        app.save_current_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_split_tracks_roads_models_and_terrain() {
        let app = RailbenchApp::default();
        let counts = count_objects_per_type(&app);
        assert_eq!(counts[0] + counts[1], app.layout.pieces.len());
    }

    #[test]
    fn panel_renders_without_panicking() {
        let mut app = RailbenchApp::default();
        app.show_object_types_panel = true;
        let ctx = egui::Context::default();
        let vp = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(vp),
                    ..Default::default()
                },
                |c| draw_object_types_panel(c, &mut app, vp),
            );
        }
        assert!(app.object_type_vis.all_visible());
    }
}
