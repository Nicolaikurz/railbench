use super::*;

/// Frameless ghost icon button used inside the lightweight floating Layers panel.
#[allow(clippy::too_many_arguments)]
pub(super) fn ghost_icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    size: egui::Vec2,
    active: bool,
    enabled: bool,
    active_bg: Color32,
    hover_bg: Color32,
    fg_idle: Color32,
    fg_active: Color32,
    tooltip: &str,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && resp.hovered();
    let bg = if !enabled {
        Color32::TRANSPARENT
    } else if active {
        active_bg
    } else if hovered {
        hover_bg
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
    }
    let fg = if !enabled {
        Color32::from_rgba_unmultiplied(fg_idle.r(), fg_idle.g(), fg_idle.b(), 70)
    } else if active || hovered {
        fg_active
    } else {
        fg_idle
    };
    paint_icon(ui.painter(), rect.shrink(4.0), icon, fg);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

pub fn draw_right_sidebar(ctx: &egui::Context, app: &mut RailbenchApp, viewport_rect: egui::Rect) {
    if !app.show_right_sidebar {
        return;
    }
    let t = tr(app.lang);
    let p = palette(app.dark_mode);
    let is_de = app.lang == Lang::De;

    // Light frosted-glass shell letting the 2D canvas breathe softly underneath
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
    let active_row_bg = Color32::from_rgba_unmultiplied(
        p.primary.r(),
        p.primary.g(),
        p.primary.b(),
        if app.dark_mode { 42 } else { 30 },
    );
    let active_row_border = Color32::from_rgba_unmultiplied(
        p.primary.r(),
        p.primary.g(),
        p.primary.b(),
        if app.dark_mode { 130 } else { 110 },
    );

    let mut visibility_or_layers_changed = false;
    let max_w = (viewport_rect.width() * 0.42).max(240.0);
    let max_h = (viewport_rect.height() - 56.0).max(150.0);

    let default_w = 224.0_f32;
    let init_w = app
        .app_settings
        .right_sidebar_width
        .unwrap_or(default_w)
        .clamp(196.0, max_w.max(196.0));

    let win_resp = egui::Window::new(t.layers_title)
        .id(egui::Id::new("floating_layers_panel"))
        .title_bar(false)
        .collapsible(false)
        .resizable([!app.bars_locked, !app.bars_locked])
        .default_size([init_w, 108.0])
        .min_width(196.0)
        .max_width(max_w)
        .max_height(max_h)
        .constrain_to(viewport_rect.shrink(6.0))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-6.0, 6.0))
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
            let dim_icon_col = Color32::from_rgba_unmultiplied(sub_col.r(), sub_col.g(), sub_col.b(), 145);
            ui.visuals_mut().override_text_color = Some(text_col);

            let mut layer_counts: BTreeMap<String, usize> = BTreeMap::new();
            for piece in &app.layout.pieces {
                let lid = piece.layer_id.clone().unwrap_or_else(|| "layer-1".into());
                *layer_counts.entry(lid).or_insert(0) += 1;
            }

            let active_id = app.layout.active_layer_id.clone().unwrap_or_else(|| "layer-1".into());
            let mut activate_layer_id: Option<String> = None;
            let total_layers = app.layout.layers.as_ref().map(|l| l.len()).unwrap_or(0);

            egui::ScrollArea::vertical()
                .id_salt("floating_layers_scroll")
                .auto_shrink([false, true])
                .max_height((viewport_rect.height() - 160.0).max(88.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if let Some(layers) = &mut app.layout.layers {
                        let mut order: Vec<usize> = (0..layers.len()).collect();
                        order.sort_by(|&a, &b| {
                            layers[b]
                                .height_mm
                                .unwrap_or(0.0)
                                .partial_cmp(&layers[a].height_mm.unwrap_or(0.0))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        });
                        for idx in order {
                            let layer = &mut layers[idx];
                            let layer_id = layer.id.clone();
                            let is_act = layer_id == active_id;
                            let swatch = parse_hex_color(layer.color.as_deref()).unwrap_or(p.primary);
                            let cnt = layer_counts.get(&layer_id).copied().unwrap_or(0);
                            let mut action_clicked = false;
                            let mut action_hovered = false;
                            let mut action_rects: Vec<egui::Rect> = Vec::with_capacity(2);
                            #[cfg(test)]
                            let mut test_btn_rects: [Option<egui::Rect>; 2] = [None; 2];

                            let row_fill = if is_act { active_row_bg } else { Color32::TRANSPARENT };
                            let row_stroke = if is_act {
                                Stroke::new(1.0_f32, active_row_border)
                            } else {
                                Stroke::NONE
                            };

                            let row_resp = Frame::new()
                                .fill(row_fill)
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(6, 5))
                                .stroke(row_stroke)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (bar_r, _) =
                                            ui.allocate_exact_size(egui::vec2(3.0, 22.0), egui::Sense::hover());
                                        ui.painter().rect_filled(bar_r, 1.5, swatch);

                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            let name_col = if layer.visible { text_col } else { dim_icon_col };
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&layer.name).strong().size(11.5).color(name_col),
                                                )
                                                .selectable(false),
                                            );
                                            let h_mm = layer.height_mm.unwrap_or(0.0);
                                            let h_txt = if h_mm > 0.0 {
                                                format!("+{h_mm:.0} mm · {cnt}")
                                            } else {
                                                format!("{h_mm:.0} mm · {cnt}")
                                            };
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(h_txt)
                                                        .monospace()
                                                        .size(9.5)
                                                        .color(sub_col),
                                                )
                                                .selectable(false),
                                            );
                                        });

                                        // Only Lock + Visibility ghost icons live on each layer row
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 2.0;
                                            let sz = egui::vec2(20.0, 20.0);
                                            let lock_icon = if layer.locked { Icon::Lock } else { Icon::Unlock };
                                            let lock_r = ghost_icon_btn(
                                                ui,
                                                lock_icon,
                                                sz,
                                                layer.locked,
                                                true,
                                                Color32::from_rgba_unmultiplied(p.primary.r(), p.primary.g(), p.primary.b(), 44),
                                                hover_wash,
                                                if layer.locked { p.primary } else { dim_icon_col },
                                                p.primary,
                                                if is_de { "Ebene sperren" } else { "Lock layer" },
                                            );
                                            action_rects.push(lock_r.rect);
                                            #[cfg(test)]
                                            {
                                                test_btn_rects[0] = Some(lock_r.rect);
                                            }
                                            action_hovered |= lock_r.hovered();
                                            if lock_r.clicked() {
                                                action_clicked = true;
                                                layer.locked = !layer.locked;
                                            }

                                            let vis_icon = if layer.visible { Icon::Eye } else { Icon::EyeOff };
                                            let vis_r = ghost_icon_btn(
                                                ui,
                                                vis_icon,
                                                sz,
                                                !layer.visible,
                                                true,
                                                hover_wash,
                                                hover_wash,
                                                if layer.visible { sub_col } else { p.text_warning },
                                                text_col,
                                                if is_de { "Sichtbarkeit" } else { "Toggle visibility" },
                                            );
                                            action_rects.push(vis_r.rect);
                                            #[cfg(test)]
                                            {
                                                test_btn_rects[1] = Some(vis_r.rect);
                                            }
                                            action_hovered |= vis_r.hovered();
                                            if vis_r.clicked() {
                                                action_clicked = true;
                                                layer.visible = !layer.visible;
                                                visibility_or_layers_changed = true;
                                            }
                                        });
                                    });
                                })
                                .response;

                            #[cfg(test)]
                            {
                                let tid = egui::Id::new(format!("test_layer_rects_{layer_id}"));
                                ui.ctx().data_mut(|d| d.insert_temp(tid, (row_resp.rect, test_btn_rects)));
                            }

                            let pointer_pos =
                                ui.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
                            let pointer_in_action =
                                pointer_pos.is_some_and(|pos| action_rects.iter().any(|r| r.contains(pos)));
                            let row_hovered = ui.rect_contains_pointer(row_resp.rect)
                                && !action_hovered
                                && !pointer_in_action;
                            let row_clicked = row_hovered
                                && !action_clicked
                                && ui.input(|i| i.pointer.primary_clicked());

                            if row_hovered {
                                if !is_act {
                                    ui.painter().rect_filled(row_resp.rect, CornerRadius::same(7), hover_wash);
                                }
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if row_clicked {
                                activate_layer_id = Some(layer_id);
                            }
                        }
                    }
                });

            if let Some(aid) = activate_layer_id {
                app.layout.active_layer_id = Some(aid);
            }

            let orphaned_count = app.count_orphaned_items();
            if orphaned_count > 0 {
                ui.add_space(4.0);
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 26))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::same(6))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(239, 68, 68, 100)))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let warn_txt = if is_de {
                            format!("{orphaned_count} Element(e) auf gelöschter Ebene")
                        } else {
                            format!("{orphaned_count} item(s) on deleted layer")
                        };
                        ui.label(RichText::new(warn_txt).strong().size(10.5).color(p.text_danger));
                        let btn_lbl = if is_de {
                            "Aktiver Ebene zuweisen"
                        } else {
                            "Reassign to active layer"
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(btn_lbl).strong().size(10.5).color(Color32::WHITE))
                                    .fill(p.primary_hover)
                                    .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            app.reassign_orphaned_items();
                        }
                    });
            }

            // Hairline divider + slim single-row icon action bar:
            // [ + Add ] [ Edit active ] [ Delete active ]   ...   [ Heights / Ramp ]
            ui.add_space(3.0);
            let (div_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().hline(div_r.x_range(), div_r.center().y, Stroke::new(1.0_f32, win_border));
            ui.add_space(3.0);

            let cur_active_id = app.layout.active_layer_id.clone().unwrap_or(active_id);
            let can_delete = total_layers > 1;
            let bar_btn_sz = egui::vec2(26.0, 22.0);
            #[cfg(test)]
            let mut bar_test_rects: [Option<egui::Rect>; 4] = [None; 4];

            let mut req_add = false;
            let mut req_edit = false;
            let mut req_delete = false;
            let mut req_heights = false;
            let mut req_object_types = false;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let add_r = ghost_icon_btn(
                    ui,
                    Icon::Plus,
                    bar_btn_sz,
                    false,
                    true,
                    hover_wash,
                    hover_wash,
                    text_col,
                    p.primary,
                    t.add_layer_full,
                );
                #[cfg(test)]
                {
                    bar_test_rects[0] = Some(add_r.rect);
                }
                if add_r.clicked() {
                    req_add = true;
                }

                let edit_r = ghost_icon_btn(
                    ui,
                    Icon::Edit,
                    bar_btn_sz,
                    false,
                    true,
                    hover_wash,
                    hover_wash,
                    sub_col,
                    text_col,
                    if is_de { "Aktive Ebene bearbeiten" } else { "Edit active layer" },
                );
                #[cfg(test)]
                {
                    bar_test_rects[1] = Some(edit_r.rect);
                }
                if edit_r.clicked() {
                    req_edit = true;
                }

                let del_r = ghost_icon_btn(
                    ui,
                    Icon::Trash,
                    bar_btn_sz,
                    false,
                    can_delete,
                    Color32::from_rgba_unmultiplied(220, 38, 38, 40),
                    Color32::from_rgba_unmultiplied(220, 38, 38, 38),
                    sub_col,
                    Color32::from_rgb(248, 113, 113),
                    if is_de { "Aktive Ebene löschen" } else { "Delete active layer" },
                );
                #[cfg(test)]
                {
                    bar_test_rects[2] = Some(del_r.rect);
                }
                if del_r.clicked() {
                    req_delete = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let h_r = ghost_icon_btn(
                        ui,
                        Icon::Mountain,
                        bar_btn_sz,
                        true,
                        true,
                        Color32::from_rgba_unmultiplied(p.primary.r(), p.primary.g(), p.primary.b(), if app.dark_mode { 46 } else { 32 }),
                        Color32::from_rgba_unmultiplied(p.primary.r(), p.primary.g(), p.primary.b(), 72),
                        p.primary,
                        p.primary,
                        t.heights_ramp_btn,
                    );
                    #[cfg(test)]
                    {
                        bar_test_rects[3] = Some(h_r.rect);
                    }
                    if h_r.clicked() {
                        req_heights = true;
                    }

                    // Object types panel toggle (warning tint while any type is hidden)
                    let any_hidden = !app.object_type_vis.all_visible();
                    let ot_r = ghost_icon_btn(
                        ui,
                        if any_hidden { Icon::EyeOff } else { Icon::Eye },
                        bar_btn_sz,
                        app.show_object_types_panel,
                        true,
                        Color32::from_rgba_unmultiplied(p.primary.r(), p.primary.g(), p.primary.b(), if app.dark_mode { 46 } else { 32 }),
                        hover_wash,
                        if any_hidden { p.text_warning } else { sub_col },
                        if any_hidden { p.text_warning } else { p.primary },
                        if is_de { "Objekttypen ein-/ausblenden" } else { "Show/hide object types" },
                    );
                    if ot_r.clicked() {
                        req_object_types = true;
                    }
                });
            });

            #[cfg(test)]
            {
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("test_layer_bar_rects"), bar_test_rects));
            }

            if req_add {
                app.open_layer_dialog_new();
            }
            if req_edit {
                app.open_layer_dialog_edit(&cur_active_id);
            }
            if req_heights {
                app.show_height_dialog = true;
            }
            if req_object_types {
                app.show_object_types_panel = !app.show_object_types_panel;
                app.save_current_settings();
            }
            if req_delete {
                if app.count_items_on_layer(&cur_active_id) > 0 {
                    app.confirm_delete_layer_id = Some(cur_active_id);
                } else if app.safe_delete_layer(&cur_active_id) {
                    visibility_or_layers_changed = true;
                }
            }
        });

    if let Some(ir) = win_resp {
        let rw = ir.response.rect.width().clamp(196.0, 480.0);
        if (rw - app.app_settings.right_sidebar_width.unwrap_or(default_w)).abs() > 2.0 {
            app.app_settings.right_sidebar_width = Some(rw);
            app.save_current_settings();
        }
    }

    if visibility_or_layers_changed {
        app.mark_layout_dirty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, PointerButton, Pos2, RawInput, Rect};

    fn click_pos(ctx: &egui::Context, app: &mut RailbenchApp, vp: Rect, pos: Pos2) {
        for events in [
            vec![Event::PointerMoved(pos)],
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ] {
            let mut raw = RawInput {
                screen_rect: Some(vp),
                events,
                ..Default::default()
            };
            raw.time = Some(ctx.input(|i| i.time) + 0.02);
            let _ = ctx.run(raw, |c| draw_right_sidebar(c, app, vp));
        }
    }

    #[test]
    fn layer_row_and_bottom_action_bar_controls_work_cleanly() {
        let mut app = RailbenchApp::default();
        app.layout.layers = Some(vec![
            Layer {
                id: "layer-1".into(),
                name: "Ebene 0".into(),
                color: Some("#38bdf8".into()),
                visible: true,
                locked: false,
                height_mm: Some(0.0),
                wood_plate_mode: None,
                wood_plate_thickness_mm: None,
                wood_plate_style: None,
                plates: None,
                terrain_field: None,
            },
            Layer {
                id: "layer-2".into(),
                name: "Ebene 1".into(),
                color: Some("#f59e0b".into()),
                visible: true,
                locked: false,
                height_mm: Some(80.0),
                wood_plate_mode: None,
                wood_plate_thickness_mm: None,
                wood_plate_style: None,
                plates: None,
                terrain_field: None,
            },
        ]);
        app.layout.active_layer_id = Some("layer-1".into());
        app.show_right_sidebar = true;

        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
        for _ in 0..2 {
            let init_in = RawInput {
                screen_rect: Some(vp),
                ..Default::default()
            };
            let _ = ctx.run(init_in, |c| draw_right_sidebar(c, &mut app, vp));
        }

        let (row_rect, row_btns): (Rect, [Option<Rect>; 2]) = ctx
            .data(|d| d.get_temp(egui::Id::new("test_layer_rects_layer-2")))
            .expect("layer-2 row & action rects recorded");
        let bar_btns: [Option<Rect>; 4] = ctx
            .data(|d| d.get_temp(egui::Id::new("test_layer_bar_rects")))
            .expect("bottom action bar rects recorded");
        let lock_c = row_btns[0].expect("lock rect").center();
        let vis_c = row_btns[1].expect("vis rect").center();
        let edit_c = bar_btns[1].expect("edit rect").center();
        let del_c = bar_btns[2].expect("delete rect").center();
        let heights_c = bar_btns[3].expect("heights rect").center();

        // 1. Lock button toggles layer-2.locked without stealing active_layer_id
        click_pos(&ctx, &mut app, vp, lock_c);
        assert!(app.layout.layers.as_ref().unwrap()[1].locked);
        assert_eq!(app.layout.active_layer_id.as_deref(), Some("layer-1"));

        // 2. Visible button toggles layer-2.visible without stealing active_layer_id
        click_pos(&ctx, &mut app, vp, vis_c);
        assert!(!app.layout.layers.as_ref().unwrap()[1].visible);
        assert_eq!(app.layout.active_layer_id.as_deref(), Some("layer-1"));

        // 3. Clicking row body switches active_layer_id to layer-2
        let row_body = Pos2::new(row_rect.min.x + 28.0, row_rect.min.y + 12.0);
        click_pos(&ctx, &mut app, vp, row_body);
        assert_eq!(app.layout.active_layer_id.as_deref(), Some("layer-2"));

        // 4. Bottom Edit button opens edit dialog for the active layer (layer-2)
        click_pos(&ctx, &mut app, vp, edit_c);
        assert!(app.layer_dialog.show);
        assert_eq!(app.layer_dialog.edit_id.as_deref(), Some("layer-2"));
        app.layer_dialog.show = false;

        // 5. Bottom Heights button opens height dialog
        click_pos(&ctx, &mut app, vp, heights_c);
        assert!(app.show_height_dialog);
        app.show_height_dialog = false;

        // 6. Bottom Delete button deletes the active empty layer (layer-2) cleanly
        click_pos(&ctx, &mut app, vp, del_c);
        assert_eq!(app.layout.layers.as_ref().unwrap().len(), 1);
        assert_eq!(app.layout.layers.as_ref().unwrap()[0].id, "layer-1");
    }
}
