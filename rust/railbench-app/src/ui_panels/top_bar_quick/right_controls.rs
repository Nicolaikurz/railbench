use super::*;

pub(super) fn draw_cab_and_3d_toggles(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: &crate::theme::RailbenchPalette,
) {
    let is_de = app.lang == Lang::De;
    // Unified Drive, Cab View & Signal Box Window (for 2nd Monitor)
    let drive_de = "Fahren & Stellwerk";
    let drive_en = "Drive & Signal Box";
    let drive_lbl = if is_de { drive_de } else { drive_en };
    // Button state follows the window; the simulation may keep running after closing it.
    let sim_live = app.vehicle_sim.running && !app.vehicle_sim.vehicles.is_empty();
    let drive_active = app.cab_ui.show_window;
    let drive_w = stable_text_width(ui, drive_de, drive_en, Some(11.0), true) + 32.0;
    let (drive_r, drive_resp) =
        ui.allocate_exact_size(egui::vec2(drive_w, TB_H), egui::Sense::click());
    if ui.is_rect_visible(drive_r) {
        let fill = if drive_active && sim_live {
            Color32::from_rgb(22, 163, 74)
        } else if drive_active {
            Color32::from_rgb(2, 132, 199)
        } else if drive_resp.hovered() {
            p.toolbar_btn_hover
        } else {
            p.toolbar_btn
        };
        let stroke = if drive_active && sim_live {
            Stroke::new(1.0_f32, Color32::from_rgb(74, 222, 128))
        } else if drive_active || drive_resp.hovered() {
            Stroke::new(1.0_f32, p.primary)
        } else {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 35))
        };
        let txt_col = if drive_active { Color32::WHITE } else { p.toolbar_text };
        ui.painter().rect(drive_r, CornerRadius::same(6), fill, stroke, egui::StrokeKind::Inside);
        if !drive_active && sim_live {
            ui.painter().circle_filled(
                drive_r.right_top() + egui::vec2(-6.0, 6.0),
                3.0,
                Color32::from_rgb(74, 222, 128),
            );
        }
        let train_box = egui::Rect::from_min_size(
            egui::pos2(drive_r.min.x + 7.0, drive_r.center().y - 6.5),
            egui::vec2(13.0, 13.0),
        );
        paint_icon(ui.painter(), train_box, Icon::Train, txt_col);
        ui.painter().text(
            egui::pos2(train_box.max.x + 5.0, drive_r.center().y),
            egui::Align2::LEFT_CENTER,
            drive_lbl,
            egui::FontId::proportional(11.0),
            txt_col,
        );
    }
    if drive_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mut drive_tip = if is_de {
        "Fahrbetrieb, Führerstand & Gleisbildstellwerk in einem Fenster (für 2. Monitor)".to_string()
    } else {
        "Open Drive, 3D Cab View & Signal Box (Stellwerk) in one window (for a 2nd monitor)".to_string()
    };
    if !drive_active && sim_live {
        drive_tip.push_str(if is_de { " (Simulation läuft)" } else { " (simulation running)" });
    }
    if drive_resp.on_hover_text(drive_tip).clicked() {
        app.cab_ui.show_window = !app.cab_ui.show_window;
    }

    // 3D Toggle
    if tb_icon(ui, p, Icon::Box3d, app.is_3d_mode, "3D View (3)") {
        app.toggle_3d();
    }
}

pub(super) fn draw_right_utility_buttons(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: &crate::theme::RailbenchPalette,
    t: &crate::i18n::Strings,
) -> f32 {
    let is_de = app.lang == Lang::De;
    let pill_btn = |ui: &mut egui::Ui, label: &str, active: bool| -> egui::Response {
        let fill = if active { p.primary_hover } else { p.toolbar_btn };
        let stroke = if active {
            Stroke::new(1.2_f32, p.primary)
        } else {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 35))
        };
        ui.add(
            egui::Button::new(RichText::new(label).size(12.0).color(Color32::WHITE))
                .fill(fill)
                .stroke(stroke)
                .min_size(egui::vec2(34.0, TB_H))
                .corner_radius(CornerRadius::same(6)),
        )
    };

    // Right-aligned utilities (matches TS toolbar-right: DE/EN, Collab, Theme, Layers)
    let mut right_used_w = 0.0_f32;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // Objekttypen-Panel (rechts neben dem Ebenen-Button); Warnfarbe, solange ein Typ ausgeblendet ist
        let any_hidden = !app.object_type_vis.all_visible();
        let ot_tip = match (is_de, any_hidden) {
            (true, false) => "Objekttypen ein-/ausblenden",
            (true, true) => "Objekttypen ein-/ausblenden (Typen ausgeblendet)",
            (false, false) => "Show/hide object types",
            (false, true) => "Show/hide object types (some types hidden)",
        };
        let ot_resp = icon_button_sized(
            ui,
            if any_hidden { Icon::EyeOff } else { Icon::Eye },
            egui::vec2(30.0, TB_H),
            app.show_object_types_panel,
            p.toolbar_btn,
            p.primary_hover,
            p.primary,
            Color32::WHITE,
            ot_tip,
        );
        if any_hidden {
            // Hinweispunkt wie beim laufenden Fahrbetrieb: mindestens ein Objekttyp ist ausgeblendet
            ui.painter().circle_filled(
                ot_resp.rect.right_top() + egui::vec2(-6.0, 6.0),
                3.0,
                Color32::from_rgb(251, 191, 36),
            );
        }
        if ot_resp.clicked() {
            app.show_object_types_panel = !app.show_object_types_panel;
            app.save_current_settings();
        }
        if tb_icon(ui, p, Icon::Layers, app.show_right_sidebar, t.layers_title) {
            app.show_right_sidebar = !app.show_right_sidebar;
            app.save_current_settings();
        }
        let is_theme_auto = app.app_settings.theme_mode == crate::settings::ThemeMode::System;
        let theme_icon = if app.dark_mode { Icon::Moon } else { Icon::Sun };
        let theme_tip = match (app.app_settings.theme_mode, is_de) {
            (crate::settings::ThemeMode::System, true) => {
                if app.dark_mode {
                    "Design: Auto (System · Dunkel) — Klicken: Dunkel / Hell / Auto"
                } else {
                    "Design: Auto (System · Hell) — Klicken: Dunkel / Hell / Auto"
                }
            }
            (crate::settings::ThemeMode::System, false) => {
                if app.dark_mode {
                    "Theme: Auto (System · Dark) — Click: Dark / Light / Auto"
                } else {
                    "Theme: Auto (System · Light) — Click: Dark / Light / Auto"
                }
            }
            (crate::settings::ThemeMode::Dark, _) => t.theme_dark,
            (crate::settings::ThemeMode::Light, _) => t.theme_light,
        };
        if tb_icon(ui, p, theme_icon, is_theme_auto, theme_tip) {
            let next = match app.app_settings.theme_mode {
                crate::settings::ThemeMode::System => crate::settings::ThemeMode::Dark,
                crate::settings::ThemeMode::Dark => crate::settings::ThemeMode::Light,
                crate::settings::ThemeMode::Light => crate::settings::ThemeMode::System,
            };
            app.app_settings.theme_mode = next;
            match next {
                crate::settings::ThemeMode::Dark => app.dark_mode = true,
                crate::settings::ThemeMode::Light => app.dark_mode = false,
                crate::settings::ThemeMode::System => {
                    if let Some(is_dark) =
                        crate::settings::resolve_system_dark_mode(Some(ui.ctx()), true)
                    {
                        app.dark_mode = is_dark;
                    }
                }
            }
            app.save_current_settings();
        }
        let collab_tip = if app.collab.connected {
            if app.lang == Lang::De {
                format!(
                    "Live-Zusammenarbeit · Raum '{}' · {} Teilnehmer",
                    app.collab.room_id,
                    1 + app.collab.users.len()
                )
            } else {
                format!(
                    "Live Collaboration · Room '{}' · {} participant(s)",
                    app.collab.room_id,
                    1 + app.collab.users.len()
                )
            }
        } else {
            "Live Collaboration".to_string()
        };
        if app.collab.connected {
            let cnt_txt = format!("{}", 1 + app.collab.users.len());
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("👥 {cnt_txt}"))
                            .size(11.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgb(16, 185, 129))
                    .corner_radius(CornerRadius::same(6)),
                )
                .on_hover_text(collab_tip)
                .clicked()
            {
                app.show_collab_dialog = !app.show_collab_dialog;
            }
        } else if tb_icon(ui, p, Icon::Users, false, collab_tip.as_str()) {
            app.show_collab_dialog = !app.show_collab_dialog;
        }
        let is_lang_auto = app.app_settings.lang == "auto";
        let lang_lbl = if is_lang_auto {
            if app.lang == Lang::De { "A·DE" } else { "A·EN" }
        } else if app.lang == Lang::De {
            "DE"
        } else {
            "EN"
        };
        let lang_tip = if is_lang_auto {
            if is_de {
                "Sprache: Auto (System) — Klicken: DE / EN / Auto"
            } else {
                "Language: Auto (System) — Click: DE / EN / Auto"
            }
        } else if is_de {
            "Sprache wechseln (Auto / DE / EN)"
        } else {
            "Switch Language (Auto / DE / EN)"
        };
        if pill_btn(ui, lang_lbl, is_lang_auto).on_hover_text(lang_tip).clicked() {
            if is_lang_auto {
                app.app_settings.lang = "de".into();
                app.lang = Lang::De;
            } else if app.lang == Lang::De {
                app.app_settings.lang = "en".into();
                app.lang = Lang::En;
            } else {
                app.app_settings.lang = "auto".into();
                app.lang = if crate::settings::detect_os_lang_de() {
                    Lang::De
                } else {
                    Lang::En
                };
            }
            app.save_current_settings();
        }

        if cfg!(target_os = "macos") {
            ui.add_space(6.0);
            let cnt = app.layout.pieces.len();
            let badge_w = stable_text_width(
                ui,
                &format!("{cnt} {}", DE.status_pieces),
                &format!("{cnt} {}", EN.status_pieces),
                Some(11.5),
                true,
            );
            Frame::new()
                .fill(p.toolbar_btn)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(badge_w, 16.0),
                        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.label(
                                RichText::new(format!("{cnt} {}", t.status_pieces))
                                    .size(11.5)
                                    .strong()
                                    .color(p.toolbar_accent),
                            );
                        },
                    );
                });
            ui.add_space(6.0);
            let dirty = app.is_dirty();
            let fname_lbl = if dirty {
                format!("• {}.railbench", app.layout.name)
            } else {
                format!("{}.railbench", app.layout.name)
            };
            let fname_col = if dirty {
                Color32::from_rgb(251, 191, 36)
            } else {
                Color32::from_rgb(203, 213, 225)
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(fname_lbl).size(11.5).color(fname_col))
                        .frame(false),
                )
                .on_hover_text(if is_de {
                    "Klicken zum Speichern (Cmd+S)"
                } else {
                    "Click to save layout (Cmd+S)"
                })
                .clicked()
            {
                app.save_layout_dialog();
            }
        }
        right_used_w = ui.min_rect().width();
    });
    right_used_w
}
