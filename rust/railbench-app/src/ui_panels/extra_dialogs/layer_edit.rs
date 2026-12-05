use super::*;

fn draw_layer_section_card(
    ui: &mut egui::Ui,
    p: crate::theme::RailbenchPalette,
    dark: bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let sec_fill = if dark {
        Color32::from_rgb(17, 24, 39)
    } else {
        Color32::from_rgb(248, 250, 252)
    };
    Frame::new()
        .fill(sec_fill)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 12))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

pub(in crate::ui_panels) fn draw_layer_edit_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let is_de = app.lang == Lang::De;
    let p = palette(app.dark_mode);
    let surface = if app.dark_mode {
        Color32::from_rgb(21, 31, 50)
    } else {
        Color32::from_rgb(241, 245, 249)
    };
    let is_edit = app.layer_dialog.edit_id.is_some();
    let mut open = app.layer_dialog.show;
    let mut submit = false;
    let screen_rect = ctx.screen_rect();

    // Handle Escape / Enter keyboard shortcuts just like Electron's layer-dialog
    let (esc_pressed, enter_pressed) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            i.key_pressed(egui::Key::Enter),
        )
    });
    if esc_pressed {
        if app.layer_dialog.custom_color_open {
            app.layer_dialog.custom_color_open = false;
        } else {
            open = false;
        }
    } else if enter_pressed && !app.layer_dialog.custom_color_open {
        submit = true;
    }

    // Translucent backdrop (.rb-modal-overlay)
    egui::Area::new(egui::Id::new("railbench_layer_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let (bg_rect, bg_resp) =
                ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
            ui.painter().rect_filled(
                bg_rect,
                0.0,
                Color32::from_rgba_unmultiplied(15, 23, 42, if app.dark_mode { 175 } else { 150 }),
            );
            if bg_resp.clicked() {
                open = false;
            }
        });

    let layer_title = if is_edit {
        if is_de { "Ebene bearbeiten" } else { "Edit Layer" }
    } else if is_de {
        "Neue Ebene anlegen"
    } else {
        "Create New Layer"
    };

    let modal_w = 460.0_f32.min((screen_rect.width() * 0.94).max(340.0));
    let max_body_h = (screen_rect.height() * 0.76).max(240.0);
    let modal_frame = Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::ZERO)
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .shadow(egui::Shadow {
            offset: [0, 14],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(if app.dark_mode { 165 } else { 85 }),
        });

    egui::Window::new(layer_title)
        .id(egui::Id::new("railbench_layer_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(modal_w)
        .min_width(modal_w)
        .max_width(modal_w)
        .frame(modal_frame)
        .show(ctx, |ui| {
            ui.set_width(modal_w);
            ui.spacing_mut().item_spacing.y = 0.0;

            // --- Modal Header (.rb-modal-header) ---
            let hdr_resp = Frame::new()
                .fill(p.bg_toolbar)
                .corner_radius(CornerRadius {
                    nw: 10,
                    ne: 10,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    crate::theme::style_toolbar_ui(ui, p);
                    ui.set_width(modal_w - 32.0);
                    ui.horizontal(|ui| {
                        let (bar_rect, _) =
                            ui.allocate_exact_size(egui::vec2(3.0, 15.0), egui::Sense::hover());
                        ui.painter().rect_filled(bar_rect, 1.5, p.toolbar_accent);
                        ui.label(
                            RichText::new(layer_title)
                                .strong()
                                .size(14.5)
                                .color(Color32::WHITE),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (close_r, close_resp) =
                                ui.allocate_exact_size(egui::vec2(26.0, 24.0), egui::Sense::click());
                            if close_resp.hovered() {
                                ui.painter().rect_filled(
                                    close_r,
                                    CornerRadius::same(6),
                                    Color32::from_rgb(220, 38, 38),
                                );
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            crate::icons::paint_icon(
                                ui.painter(),
                                close_r.shrink2(egui::vec2(6.0, 5.0)),
                                crate::icons::Icon::WinClose,
                                if close_resp.hovered() {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(226, 232, 240)
                                },
                            );
                            if close_resp
                                .on_hover_text(if is_de { "Schließen (Esc)" } else { "Close (Esc)" })
                                .clicked()
                            {
                                open = false;
                            }
                        });
                    });
                });
            let hr = hdr_resp.response.rect;
            ui.painter().hline(
                hr.x_range(),
                hr.bottom(),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 38)),
            );

            // --- Scrollable Modal Body (.layer-modal-body) ---
            egui::ScrollArea::vertical()
                .id_salt("railbench_layer_dialog_body")
                .max_height(max_body_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 16))
                        .show(ui, |ui| {
                            ui.set_width(modal_w - 40.0);
                            ui.spacing_mut().item_spacing.y = 12.0;

                            // 1. Layer Name (.layer-dialog-section)
                            draw_layer_section_card(ui, p, app.dark_mode, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.label(
                                    RichText::new(if is_de {
                                        "Ebenen-Bezeichnung:"
                                    } else {
                                        "Layer Name:"
                                    })
                                    .strong()
                                    .size(12.0)
                                    .color(p.text_main),
                                );
                                let name_out = egui::TextEdit::singleline(&mut app.layer_dialog.name)
                                    .id_source("railbench_layer_name_input")
                                    .char_limit(50)
                                    .desired_width(ui.available_width())
                                    .margin(Margin::symmetric(10, 7))
                                    .hint_text(if is_de {
                                        "z.B. Schattenbahnhof, Bergstrecke..."
                                    } else {
                                        "e.g. Staging Yard, Mountain Level..."
                                    })
                                    .show(ui);
                                if app.layer_dialog.focus_name {
                                    name_out.response.request_focus();
                                    let len = app.layer_dialog.name.chars().count();
                                    let mut state = name_out.state;
                                    state.cursor.set_char_range(Some(
                                        egui::text::CCursorRange::two(
                                            egui::text::CCursor::new(0),
                                            egui::text::CCursor::new(len),
                                        ),
                                    ));
                                    state.store(ctx, name_out.response.id);
                                    app.layer_dialog.focus_name = false;
                                }
                                if name_out.response.lost_focus()
                                    && ctx.input(|i| i.key_pressed(egui::Key::Enter))
                                    && !app.layer_dialog.custom_color_open
                                {
                                    submit = true;
                                }
                            });

                            // 2. Layer Elevation (.layer-dialog-section)
                            draw_layer_section_card(ui, p, app.dark_mode, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.label(
                                    RichText::new(if is_de {
                                        "Ebenenhoehe:"
                                    } else {
                                        "Layer Height:"
                                    })
                                    .strong()
                                    .size(12.0)
                                    .color(p.text_main),
                                );
                                Frame::new()
                                    .fill(p.bg_card)
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .stroke(Stroke::new(1.0_f32, p.border_main))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let dv_w = (ui.available_width() - 34.0).max(80.0);
                                            ui.add_sized(
                                                [dv_w, 24.0],
                                                egui::DragValue::new(&mut app.layer_dialog.height_mm)
                                                    .speed(1.0)
                                                    .range(-5000.0..=5000.0)
                                                    .max_decimals(1),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new("mm")
                                                            .strong()
                                                            .size(13.0)
                                                            .color(p.text_muted),
                                                    );
                                                },
                                            );
                                        });
                                    });
                            });

                            // 3. Layer Color (.layer-dialog-section + 10 swatches + Custom Color Picker)
                            draw_layer_section_card(ui, p, app.dark_mode, |ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                ui.label(
                                    RichText::new(if is_de {
                                        "Farbe der Ebene:"
                                    } else {
                                        "Layer Color:"
                                    })
                                    .strong()
                                    .size(12.0)
                                    .color(p.text_main),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                    for &hex in &RailbenchApp::LAYER_COLOR_PALETTE {
                                        let col = crate::canvas2d::parse_hex_color(Some(hex))
                                            .unwrap_or(p.primary);
                                        let active = app.layer_dialog.color.eq_ignore_ascii_case(hex);
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(28.0, 28.0),
                                            egui::Sense::click(),
                                        );
                                        let hovered = resp.hovered();
                                        let c = rect.center();
                                        let radius = if hovered { 14.5 } else { 13.0 };
                                        if hovered {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if active {
                                            ui.painter().circle_stroke(
                                                c,
                                                radius + 2.0,
                                                Stroke::new(2.0_f32, p.primary),
                                            );
                                        }
                                        ui.painter().circle_filled(c, radius, col);
                                        ui.painter().circle_stroke(
                                            c,
                                            radius,
                                            Stroke::new(
                                                if active { 2.0_f32 } else { 1.0_f32 },
                                                if active {
                                                    Color32::WHITE
                                                } else {
                                                    Color32::from_black_alpha(45)
                                                },
                                            ),
                                        );
                                        if active {
                                            let s = Color32::from_black_alpha(150);
                                            let pts1 = [
                                                c + egui::vec2(-5.2, 0.2),
                                                c + egui::vec2(-1.4, 4.0),
                                            ];
                                            let pts2 = [
                                                c + egui::vec2(-1.4, 4.0),
                                                c + egui::vec2(5.4, -3.6),
                                            ];
                                            ui.painter().line_segment(
                                                [pts1[0] + egui::vec2(0.0, 0.8), pts1[1] + egui::vec2(0.0, 0.8)],
                                                Stroke::new(2.6_f32, s),
                                            );
                                            ui.painter().line_segment(
                                                [pts2[0] + egui::vec2(0.0, 0.8), pts2[1] + egui::vec2(0.0, 0.8)],
                                                Stroke::new(2.6_f32, s),
                                            );
                                            ui.painter().line_segment(pts1, Stroke::new(2.2_f32, Color32::WHITE));
                                            ui.painter().line_segment(pts2, Stroke::new(2.2_f32, Color32::WHITE));
                                        }
                                        if resp.on_hover_text(hex).clicked() {
                                            app.layer_dialog.color = hex.into();
                                            app.layer_dialog.custom_color_open = false;
                                        }
                                    }

                                    // 11th button: Custom Color Picker (.layer-custom-color-picker)
                                    let is_custom = !RailbenchApp::LAYER_COLOR_PALETTE
                                        .iter()
                                        .any(|h| h.eq_ignore_ascii_case(&app.layer_dialog.color));
                                    let custom_col =
                                        crate::canvas2d::parse_hex_color(Some(&app.layer_dialog.color))
                                            .unwrap_or(p.primary);
                                    let (pick_r, pick_resp) = ui.allocate_exact_size(
                                        egui::vec2(28.0, 28.0),
                                        egui::Sense::click(),
                                    );
                                    let pc = pick_r.center();
                                    let pr = if pick_resp.hovered() { 14.5 } else { 13.0 };
                                    if pick_resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if is_custom || app.layer_dialog.custom_color_open {
                                        ui.painter().circle_stroke(
                                            pc,
                                            pr + 2.0,
                                            Stroke::new(2.0_f32, p.primary),
                                        );
                                    }
                                    ui.painter().circle_filled(
                                        pc,
                                        pr,
                                        if is_custom { custom_col } else { p.bg_card },
                                    );
                                    ui.painter().circle_stroke(
                                        pc,
                                        pr,
                                        Stroke::new(1.2_f32, p.border_main),
                                    );
                                    crate::icons::paint_icon(
                                        ui.painter(),
                                        pick_r.shrink(7.0),
                                        crate::icons::Icon::Palette,
                                        if is_custom { Color32::WHITE } else { p.text_muted },
                                    );
                                    if pick_resp
                                        .on_hover_text(if is_de {
                                            "Eigene Farbe waehlen..."
                                        } else {
                                            "Pick custom color..."
                                        })
                                        .clicked()
                                    {
                                        app.layer_dialog.custom_color_open =
                                            !app.layer_dialog.custom_color_open;
                                    }
                                });

                                if app.layer_dialog.custom_color_open {
                                    let mut cur_col =
                                        crate::canvas2d::parse_hex_color(Some(&app.layer_dialog.color))
                                            .unwrap_or(p.primary);
                                    Frame::new()
                                        .fill(p.bg_card)
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::same(10))
                                        .stroke(Stroke::new(1.0_f32, p.border_main))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            if egui::color_picker::color_picker_color32(
                                                ui,
                                                &mut cur_col,
                                                egui::color_picker::Alpha::Opaque,
                                            ) {
                                                app.layer_dialog.color = format!(
                                                    "#{:02x}{:02x}{:02x}",
                                                    cur_col.r(),
                                                    cur_col.g(),
                                                    cur_col.b()
                                                );
                                            }
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Hex: {}",
                                                        app.layer_dialog.color
                                                    ))
                                                    .small()
                                                    .color(p.text_muted),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .small_button(if is_de {
                                                                "Fertig"
                                                            } else {
                                                                "Done"
                                                            })
                                                            .clicked()
                                                        {
                                                            app.layer_dialog.custom_color_open =
                                                                false;
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                }
                            });

                            // 4. Wood Plate / Subroadbed (.layer-dialog-section + 3 radio cards)
                            draw_layer_section_card(ui, p, app.dark_mode, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.label(
                                    RichText::new(if is_de {
                                        "Trassenplatte / Unterbau:"
                                    } else {
                                        "Baseboard Deck / Subroadbed:"
                                    })
                                    .strong()
                                    .size(12.0)
                                    .color(p.text_main),
                                );

                                let options = [
                                    (
                                        "none",
                                        if is_de { "Keine Holzplatte" } else { "No Wood Plate" },
                                        if is_de {
                                            "Keine separate Holzplatte fuer diese Ebene erzeugen"
                                        } else {
                                            "Do not generate a wood plate under this layer"
                                        },
                                    ),
                                    (
                                        "table",
                                        if is_de {
                                            "Passend zum Tisch (Volle Platte)"
                                        } else {
                                            "Fit to Table (Full Deck)"
                                        },
                                        if is_de {
                                            "Vollflaechige Zwischenebene exakt im Grundriss der Tischplatte"
                                        } else {
                                            "Full deck matching the table baseboard contour at this layer height"
                                        },
                                    ),
                                    (
                                        "tight",
                                        if is_de {
                                            "Nur unter Gleisen & Gebaeuden (Trassenbrett)"
                                        } else {
                                            "Only Fit to Tracks & Buildings"
                                        },
                                        if is_de {
                                            "Passgenaues Trassenbrett nur unter Gleisen und Gebaeuden dieser Ebene"
                                        } else {
                                            "Tailored roadbed boards only under the tracks and buildings of this layer"
                                        },
                                    ),
                                ];

                                for (mode, title_txt, desc_txt) in options {
                                    let active = app.layer_dialog.wood_mode == mode;
                                    let choice_fill = if active {
                                        Color32::from_rgba_unmultiplied(
                                            p.primary.r(),
                                            p.primary.g(),
                                            p.primary.b(),
                                            if app.dark_mode { 36 } else { 22 },
                                        )
                                    } else {
                                        p.bg_card
                                    };
                                    let choice_stroke = if active {
                                        Stroke::new(1.5_f32, p.primary)
                                    } else {
                                        Stroke::new(1.0_f32, p.border_main)
                                    };
                                    let card_resp = Frame::new()
                                        .fill(choice_fill)
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(12, 8))
                                        .stroke(choice_stroke)
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal_top(|ui| {
                                                ui.spacing_mut().item_spacing.x = 10.0;
                                                let (dot_r, _) = ui.allocate_exact_size(
                                                    egui::vec2(16.0, 18.0),
                                                    egui::Sense::hover(),
                                                );
                                                let dc = dot_r.center();
                                                ui.painter().circle_stroke(
                                                    dc,
                                                    6.5,
                                                    Stroke::new(
                                                        1.5_f32,
                                                        if active { p.primary } else { p.text_muted },
                                                    ),
                                                );
                                                if active {
                                                    ui.painter().circle_filled(dc, 3.4, p.primary);
                                                }
                                                ui.vertical(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 2.0;
                                                    ui.label(
                                                        RichText::new(title_txt)
                                                            .strong()
                                                            .size(13.0)
                                                            .color(p.text_main),
                                                    );
                                                    ui.label(
                                                        RichText::new(desc_txt)
                                                            .size(11.0)
                                                            .color(p.text_muted),
                                                    );
                                                });
                                            });
                                        });
                                    let interact_resp = ui.interact(
                                        card_resp.response.rect,
                                        ui.id().with(("layer_woodplate_choice", mode)),
                                        egui::Sense::click(),
                                    );
                                    if interact_resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if interact_resp.clicked() {
                                        app.layer_dialog.wood_mode = mode.into();
                                    }
                                }

                                if app.layer_dialog.wood_mode != "none" {
                                    ui.add_space(2.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(if is_de {
                                                "Plattenstaerke:"
                                            } else {
                                                "Thickness:"
                                            })
                                            .size(12.0)
                                            .color(p.text_muted),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                Frame::new()
                                                    .fill(p.bg_card)
                                                    .corner_radius(CornerRadius::same(6))
                                                    .inner_margin(Margin::symmetric(8, 4))
                                                    .stroke(Stroke::new(1.0_f32, p.border_main))
                                                    .show(ui, |ui| {
                                                        ui.set_width(104.0);
                                                        ui.horizontal(|ui| {
                                                            ui.add_sized(
                                                                [68.0, 20.0],
                                                                egui::DragValue::new(
                                                                    &mut app.layer_dialog.wood_thickness,
                                                                )
                                                                .range(2.0..=50.0)
                                                                .speed(1.0)
                                                                .max_decimals(1),
                                                            );
                                                            ui.label(
                                                                RichText::new("mm")
                                                                    .size(12.0)
                                                                    .color(p.text_muted),
                                                            );
                                                        });
                                                    });
                                            },
                                        );
                                    });
                                }
                            });
                        });
                });

            // --- Modal Footer (.rb-modal-footer) ---
            let footer_sep = ui.available_rect_before_wrap();
            ui.painter().hline(
                footer_sep.x_range(),
                footer_sep.top(),
                Stroke::new(1.0_f32, p.border_main),
            );
            Frame::new()
                .fill(surface)
                .corner_radius(CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 10,
                    se: 10,
                })
                .inner_margin(Margin::symmetric(18, 12))
                .show(ui, |ui| {
                    ui.set_width(modal_w - 36.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let submit_lbl = if is_edit {
                            if is_de {
                                "Aenderungen speichern"
                            } else {
                                "Save Changes"
                            }
                        } else if is_de {
                            "Ebene anlegen"
                        } else {
                            "Create Layer"
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(submit_lbl)
                                        .strong()
                                        .size(12.5)
                                        .color(Color32::WHITE),
                                )
                                .fill(p.primary_hover)
                                .stroke(Stroke::new(1.0_f32, p.primary))
                                .min_size(egui::vec2(124.0, 32.0))
                                .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            submit = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if is_de { "Abbrechen" } else { "Cancel" })
                                        .size(12.5)
                                        .color(p.text_main),
                                )
                                .fill(p.bg_card)
                                .stroke(Stroke::new(1.0_f32, p.border_main))
                                .min_size(egui::vec2(96.0, 32.0))
                                .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            open = false;
                        }
                    });
                });
        });

    if submit {
        app.apply_layer_dialog();
    } else if !open {
        app.layer_dialog.custom_color_open = false;
        app.layer_dialog.focus_name = false;
        app.layer_dialog.show = false;
    }
}

