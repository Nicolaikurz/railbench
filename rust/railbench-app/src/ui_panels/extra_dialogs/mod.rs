mod layer_edit;

pub(super) use layer_edit::draw_layer_edit_dialog;

use super::*;

pub(super) fn draw_track_props_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let Some(piece_id) = app.show_track_props_piece_id.clone() else {
        return;
    };
    let Some(piece) = app.layout.pieces.iter().find(|p| p.id == piece_id).cloned() else {
        app.show_track_props_piece_id = None;
        return;
    };
    let is_de = app.lang == Lang::De;
    let p = palette(app.dark_mode);
    let entry = crate::catalog::find_entry(&app.catalogs, &piece.catalog_id);
    let layer = app
        .layout
        .layers
        .as_ref()
        .and_then(|ls| ls.iter().find(|l| l.id == piece.layer_id.as_deref().unwrap_or("layer-1")));
    let layer_name = layer
        .map(|l| l.name.as_str())
        .unwrap_or(if is_de { "Ebene 0" } else { "Layer 0" });
    let layer_h = layer.and_then(|l| l.height_mm).unwrap_or(0.0);
    let h0 = layer_h + piece.elevation.map_or(0.0, |e| e.start);
    let h1 = layer_h + piece.elevation.map_or(0.0, |e| e.end);
    let len_opt = piece.custom_length.or_else(|| entry.and_then(|e| e.length));
    let rad_opt = piece.custom_radius.or_else(|| entry.and_then(|e| e.radius));
    let ang_opt = piece.custom_angle.or_else(|| entry.and_then(|e| e.angle));
    let slope_pct = len_opt
        .filter(|&l| l > 1.0 && (h1 - h0).abs() > 0.1)
        .map(|l| ((h1 - h0).abs() / l) * 100.0)
        .unwrap_or(0.0);
    let open_ends = piece.connectors.iter().filter(|c| c.connected_to.is_none()).count();

    let mut open = true;
    let track_props_title = if is_de {
        "Gleiseigenschaften & Information"
    } else {
        "Track Properties & Info"
    };
    egui::Window::new(track_props_title)
        .id(egui::Id::new("railbench_track_props_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .frame(crate::theme::railbench_window_frame(app.dark_mode))
        .show(ctx, |ui| {
            crate::theme::show_railbench_dialog_body(ui, app.dark_mode, track_props_title, Some(&mut open), 12, |ui| {
        egui::Grid::new("track_props_grid")
            .num_columns(2)
            .spacing([14.0, 6.0])
            .striped(true)
            .show(ui, |ui| {
                let mut row = |k: &str, v: String| {
                    ui.label(RichText::new(k).color(p.text_muted));
                    ui.label(RichText::new(v).strong().color(p.text_main));
                    ui.end_row();
                };
                row(if is_de { "Artikelnummer:" } else { "Article Number:" }, format!("#{}", piece.catalog_id));
                let name = entry
                    .map(|e| crate::catalog::localized_entry_name(e, is_de))
                    .unwrap_or("-");
                row(if is_de { "Bezeichnung:" } else { "Name / Type:" }, name.to_string());
                if let Some(desc) = entry
                    .map(|e| crate::catalog::localized_entry_description(e, is_de))
                    .filter(|d| !d.is_empty())
                {
                    row(if is_de { "Beschreibung:" } else { "Description:" }, desc.to_string());
                }
                row(
                    if is_de { "Kategorie:" } else { "Category:" },
                    entry
                        .map(|e| crate::catalog::localized_track_kind(&e.kind, is_de))
                        .unwrap_or("-")
                        .to_string(),
                );
                row(
                    if is_de { "Laenge:" } else { "Length:" },
                    len_opt.map(|l| format!("{l:.1} mm")).unwrap_or_else(|| "-".into()),
                );
                row(
                    "Radius:",
                    rad_opt.map(|r| format!("R = {r:.1} mm")).unwrap_or_else(|| "-".into()),
                );
                row(
                    if is_de { "Winkel:" } else { "Angle:" },
                    ang_opt.map(|a| format!("{a:.1}°")).unwrap_or_else(|| "-".into()),
                );
                row(
                    if is_de { "Spurweite:" } else { "Gauge:" },
                    format!("{:.1} mm ({})", entry.and_then(|e| e.gauge).unwrap_or(16.5), app.layout.scale),
                );
                row(if is_de { "Ebene:" } else { "Layer:" }, layer_name.to_string());
                row(if is_de { "Starthoehe:" } else { "Start Height:" }, format!("{h0:.1} mm"));
                row(if is_de { "Endhoehe:" } else { "End Height:" }, format!("{h1:.1} mm"));
                if slope_pct > 0.05 {
                    row(if is_de { "Steigung:" } else { "Gradient:" }, format!("{slope_pct:.1} %"));
                }
                row(
                    if is_de { "Offene Enden:" } else { "Open Ends:" },
                    format!("{open_ends} / {}", piece.connectors.len()),
                );
                row(
                    if is_de { "Stromeinspeisung:" } else { "Power Feeder:" },
                    if piece.power_feed == Some(true) { if is_de { "Aktiv" } else { "Active" } } else { "-" }.into(),
                );
                row(
                    if is_de { "Trennstelle:" } else { "Isolator Gap:" },
                    if piece.is_isolator == Some(true) {
                        format!("Pin {}", piece.isolated_connector_index.unwrap_or(0) + 1)
                    } else {
                        "-".into()
                    },
                );
                row(
                    if is_de { "Oberleitung:" } else { "Catenary:" },
                    if piece.has_catenary == Some(true) { if is_de { "Aktiv" } else { "Active" } } else { "-" }.into(),
                );
                row(
                    "Signal:",
                    if piece.has_signal == Some(true) {
                        let side_lbl = match piece.signal_side.as_deref().unwrap_or("right") {
                            "left" => if is_de { "Links" } else { "Left" },
                            _ => if is_de { "Rechts" } else { "Right" },
                        };
                        let dir_lbl = match piece.signal_direction.as_deref().unwrap_or("forward") {
                            "backward" => if is_de { "Rückwärts" } else { "Backward" },
                            "both" => if is_de { "Beide" } else { "Both" },
                            _ => if is_de { "Vorwärts" } else { "Forward" },
                        };
                        format!("{side_lbl}, {dir_lbl}")
                    } else {
                        "-".into()
                    },
                );
                row(
                    if is_de { "Bruecke / Tunnel:" } else { "Bridge / Tunnel:" },
                    if piece.has_bridge == Some(true) {
                        if is_de { "Bruecke" } else { "Bridge" }
                    } else if piece.has_tunnel == Some(true) {
                        "Tunnel"
                    } else {
                        "-"
                    }
                    .into(),
                );
                if let Some(ref gid) = piece.group_id {
                    row(if is_de { "Gruppe:" } else { "Group:" }, gid.clone());
                }
            });
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(if is_de { "Schließen" } else { "Close" }).clicked() {
                app.show_track_props_piece_id = None;
            }
        });
            });
    });
    if !open {
        app.show_track_props_piece_id = None;
    }
}

pub(super) fn draw_replace_split_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let Some(piece_id) = app.show_replace_track_piece_id.clone() else {
        return;
    };
    let Some(piece) = app.layout.pieces.iter().find(|p| p.id == piece_id).cloned() else {
        app.show_replace_track_piece_id = None;
        return;
    };
    let is_de = app.lang == Lang::De;
    let p = palette(app.dark_mode);
    let entry = crate::catalog::find_entry(&app.catalogs, &piece.catalog_id).cloned();
    let is_flex = crate::catalog::is_flex_id(&app.catalogs, &piece.catalog_id);
    let can_split = is_flex || entry.as_ref().is_some_and(|e| e.kind == "straight");

    let mut open = true;
    let mut do_split = false;
    let mut chosen_replace: Option<String> = None;

    let replace_title = if is_de {
        "Gleis teilen oder Typ ersetzen"
    } else {
        "Split Track or Replace Type"
    };
    egui::Window::new(replace_title)
        .id(egui::Id::new("railbench_replace_split_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .frame(crate::theme::railbench_window_frame(app.dark_mode))
        .show(ctx, |ui| {
            crate::theme::show_railbench_dialog_body(ui, app.dark_mode, replace_title, Some(&mut open), 12, |ui| {
        if can_split {
            Frame::new()
                .fill(p.bg_card)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(8))
                .stroke(Stroke::new(1.0_f32, p.border_main))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.strong(if is_de {
                        "Gleis in zwei Haelften teilen"
                    } else {
                        "Split Track into Halves"
                    });
                    ui.small(if is_flex {
                        if is_de {
                            "Teilt das Flexgleis mittig in zwei verbundene Stuecke."
                        } else {
                            "Cuts the flextrack in half into two connected pieces."
                        }
                    } else if is_de {
                        "Ersetzt das gerade Gleis durch zwei passende Halb-Gleise aus dem Katalog."
                    } else {
                        "Replaces this straight track with two matching half-length catalog tracks."
                    });
                    ui.add_space(4.0);
                    if ui
                        .button(if is_de { "✂ Gleis jetzt teilen" } else { "✂ Split Track Now" })
                        .clicked()
                    {
                        do_split = true;
                    }
                });
            ui.add_space(6.0);
        }

        ui.strong(if is_de {
            "Durch einen anderen Katalog-Typ ersetzen:"
        } else {
            "Replace with another catalog piece:"
        });
        ui.add(
            egui::TextEdit::singleline(&mut app.replace_track_search)
                .hint_text(if is_de { "Suchen (#Nr / Name)..." } else { "Search (#id / name)..." })
                .desired_width(ui.available_width()),
        );
        ui.add_space(4.0);

        let owner_entries = app
            .catalogs
            .iter()
            .find(|c| c.entries.iter().any(|e| e.id == piece.catalog_id))
            .or_else(|| app.catalogs.get(app.selected_catalog_idx))
            .map(|c| c.entries.as_slice())
            .unwrap_or(&[]);
        let cur_kind = entry.as_ref().map(|e| e.kind.as_str()).unwrap_or("");
        let q = app.replace_track_search.trim().to_ascii_lowercase();

        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            let mut count = 0usize;
            for cand in owner_entries {
                if cand.id == piece.catalog_id {
                    continue;
                }
                let kind_match = q.is_empty()
                    && ((cur_kind == "straight" && cand.kind == "straight")
                        || (cur_kind.contains("curve") && cand.kind.contains("curve"))
                        || (cur_kind.contains("turnout") && cand.kind.contains("turnout"))
                        || cur_kind == cand.kind);
                let text_match = !q.is_empty()
                    && (cand.id.to_ascii_lowercase().contains(&q)
                        || cand.name.to_ascii_lowercase().contains(&q)
                        || cand.name_en.as_deref().unwrap_or("").to_ascii_lowercase().contains(&q)
                        || cand.description_en.as_deref().unwrap_or("").to_ascii_lowercase().contains(&q));
                if !kind_match && !text_match {
                    continue;
                }
                let name = if !is_de {
                    cand.name_en.as_deref().unwrap_or(&cand.name)
                } else {
                    cand.name.as_str()
                };
                let spec = cand
                    .length
                    .map(|l| format!("{l:.0} mm"))
                    .or_else(|| cand.radius.map(|r| format!("R{r:.0}")))
                    .unwrap_or_default();
                if ui
                    .button(format!("#{} · {} ({spec})", cand.id, name))
                    .clicked()
                {
                    chosen_replace = Some(cand.id.clone());
                }
                count += 1;
                if count >= 40 {
                    break;
                }
            }
            if count == 0 {
                ui.weak(if is_de {
                    "Keine passenden Ersatzgleise gefunden."
                } else {
                    "No matching replacement tracks found."
                });
            }
        });
            });
    });

    if do_split {
        app.split_track(&piece_id);
        app.show_replace_track_piece_id = None;
    } else if let Some(new_cid) = chosen_replace {
        app.replace_track(&piece_id, &new_cid);
        app.show_replace_track_piece_id = None;
    } else if !open {
        app.show_replace_track_piece_id = None;
    }
}

pub(super) fn draw_confirm_delete_layer_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let Some(del_id) = app.confirm_delete_layer_id.clone() else {
        return;
    };
    let is_de = app.lang == Lang::De;
    let cnt = app.count_items_on_layer(&del_id);
    let layer_name = app
        .layout
        .layers
        .as_ref()
        .and_then(|ls| ls.iter().find(|l| l.id == del_id))
        .map(|l| l.name.clone())
        .unwrap_or_else(|| del_id.clone());

    let mut open = true;
    let mut confirm = false;
    let del_title = if is_de { "Ebene loeschen?" } else { "Delete Layer?" };
    egui::Window::new(del_title)
        .id(egui::Id::new("railbench_confirm_delete_layer_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .frame(crate::theme::railbench_window_frame(app.dark_mode))
        .show(ctx, |ui| {
            crate::theme::show_railbench_dialog_body(ui, app.dark_mode, del_title, Some(&mut open), 12, |ui| {
            ui.label(if is_de {
                format!(
                    "Auf Ebene \"{layer_name}\" befinden sich noch {cnt} Element(e). Beim Löschen werden sie sicher auf die Standard-Ebene verschoben."
                )
            } else {
                format!(
                    "Layer \"{layer_name}\" contains {cnt} item(s). Deleting it will safely move those items to the default layer."
                )
            });
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(if is_de { "Ebene löschen" } else { "Delete Layer" }).color(Color32::WHITE))
                            .fill(Color32::from_rgb(220, 38, 38)),
                    )
                    .clicked()
                {
                    confirm = true;
                }
                if ui.button(if is_de { "Abbrechen" } else { "Cancel" }).clicked() {
                    app.confirm_delete_layer_id = None;
                }
            });
            });
        });

    if confirm {
        app.safe_delete_layer(&del_id);
        app.confirm_delete_layer_id = None;
    } else if !open {
        app.confirm_delete_layer_id = None;
    }
}

pub(super) fn draw_confirm_move_layer_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let Some(target_id) = app.pending_move_layer_id.clone() else {
        return;
    };
    if app.selected.is_empty() {
        app.pending_move_layer_id = None;
        return;
    }
    let is_de = app.lang == Lang::De;
    let p = palette(app.dark_mode);
    let cnt = app.selected.len();
    let (layer_name, layer_h) = app
        .layout
        .layers
        .as_ref()
        .and_then(|ls| ls.iter().find(|l| l.id == target_id))
        .map(|l| (l.name.clone(), l.height_mm.unwrap_or(0.0)))
        .unwrap_or_else(|| (target_id.clone(), 0.0));

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.pending_move_layer_id = None;
        return;
    }

    let mut open = true;
    let mut cancel_clicked = false;
    let mut choice: Option<bool> = None; // Some(false) = keep position, Some(true) = flatten
    let title = if is_de {
        "Auf Ebene verschieben"
    } else {
        "Move to Layer"
    };
    egui::Window::new(title)
        .id(egui::Id::new("railbench_confirm_move_layer_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(390.0)
        .frame(crate::theme::railbench_window_frame(app.dark_mode))
        .show(ctx, |ui| {
            crate::theme::show_railbench_dialog_body(ui, app.dark_mode, title, Some(&mut open), 12, |ui| {
                ui.label(if is_de {
                    format!(
                        "{cnt} Element(e) auf Ebene \"{layer_name}\" ({layer_h:+.0} mm) verschieben?\nSoll die aktuelle 3D-Höhe beibehalten oder flach auf die neue Ebene gesetzt werden?"
                    )
                } else {
                    format!(
                        "Move {cnt} item(s) to layer \"{layer_name}\" ({layer_h:+.0} mm)?\nKeep their current 3D height position or flatten them onto the new layer?"
                    )
                });
                ui.add_space(10.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_de {
                                    "Position beibehalten"
                                } else {
                                    "Keep Position"
                                })
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(p.primary_hover),
                        )
                        .clicked()
                    {
                        choice = Some(false);
                    }
                    if ui
                        .button(if is_de {
                            "Auf Ebene abflachen"
                        } else {
                            "Flatten to Layer"
                        })
                        .clicked()
                    {
                        choice = Some(true);
                    }
                    if ui.button(if is_de { "Abbrechen" } else { "Cancel" }).clicked() {
                        cancel_clicked = true;
                    }
                });
            });
        });

    if let Some(flatten) = choice {
        app.move_selected_to_layer_with_mode(&target_id, flatten);
        app.pending_move_layer_id = None;
    } else if !open || cancel_clicked {
        app.pending_move_layer_id = None;
    }
}

pub(super) fn draw_confirm_unsaved_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let Some(action) = app.pending_confirm_action.clone() else {
        return;
    };
    let is_de = app.lang == Lang::De;
    let mut choice: Option<u8> = None;

    let unsaved_title = if is_de {
        "Ungesicherte Änderungen?"
    } else {
        "Unsaved Changes?"
    };
    egui::Window::new(unsaved_title)
        .id(egui::Id::new("railbench_confirm_unsaved_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(370.0)
        .frame(crate::theme::railbench_window_frame(app.dark_mode))
        .show(ctx, |ui| {
            crate::theme::show_railbench_dialog_body(ui, app.dark_mode, unsaved_title, None, 12, |ui| {
        ui.label(if is_de {
            format!("Der Plan \"{}\" hat ungesicherte Änderungen. Möchten Sie vor dem Fortfahren speichern?", app.layout.name)
        } else {
            format!("Layout \"{}\" has unsaved changes. Save before continuing?", app.layout.name)
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button(if is_de { "Abbrechen" } else { "Cancel" }).clicked() {
                choice = Some(0);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(if is_de { "Speichern & Weiter" } else { "Save & Continue" }).color(Color32::WHITE))
                            .fill(Color32::from_rgb(2, 132, 199)),
                    )
                    .clicked()
                {
                    choice = Some(2);
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new(if is_de { "Verwerfen" } else { "Discard" }).color(Color32::WHITE))
                            .fill(Color32::from_rgb(220, 38, 38)),
                    )
                    .clicked()
                {
                    choice = Some(1);
                }
            });
        });
            });
    });

    if let Some(c) = choice {
        app.pending_confirm_action = None;
        if c == 0 {
            return;
        }
        if c == 2 && !app.save_layout_dialog() {
            return;
        }
        match action {
            crate::PendingConfirmAction::New => app.new_empty_layout(),
            crate::PendingConfirmAction::Open => app.open_layout_dialog(),
            crate::PendingConfirmAction::Demo(path) => app.open_demo_layout(&path, true),
            crate::PendingConfirmAction::Quit => {
                app.allow_close_now = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

pub(super) fn draw_autosave_recovery_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    if !app.show_autosave_recovery {
        return;
    }
    let is_de = app.lang == Lang::De;
    let mut act: Option<bool> = None;

    let autosave_title = if is_de {
        "Automatische Sicherung gefunden"
    } else {
        "Unsaved Session Recovery"
    };
    egui::Window::new(autosave_title)
        .id(egui::Id::new("railbench_autosave_recovery_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(380.0)
        .frame(crate::theme::railbench_window_frame(app.dark_mode))
        .show(ctx, |ui| {
            crate::theme::show_railbench_dialog_body(ui, app.dark_mode, autosave_title, None, 12, |ui| {
        ui.label(if is_de {
            "Es wurde eine automatisch gespeicherte Sitzung gefunden. Moechten Sie diese wiederherstellen?"
        } else {
            "An autosaved backup from a previous session was found. Restore it now?"
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(if is_de { "Verwerfen" } else { "Discard" }).clicked() {
                act = Some(false);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(if is_de { "Wiederherstellen" } else { "Restore Session" }).color(Color32::WHITE))
                            .fill(Color32::from_rgb(22, 163, 74)),
                    )
                    .clicked()
                {
                    act = Some(true);
                }
            });
        });
            });
    });

    match act {
        Some(true) => app.restore_autosave(),
        Some(false) => app.discard_autosave(),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_dialog_palette_open_and_apply_matches_electron_defaults() {
        assert_eq!(RailbenchApp::LAYER_COLOR_PALETTE.len(), 10);
        assert_eq!(RailbenchApp::LAYER_COLOR_PALETTE[0], "#38bdf8");
        assert_eq!(RailbenchApp::LAYER_COLOR_PALETTE[9], "#94a3b8");

        let mut app = RailbenchApp::default();
        app.lang = Lang::En;
        app.open_layer_dialog_new();
        assert!(app.layer_dialog.show);
        assert!(app.layer_dialog.focus_name);
        assert!(!app.layer_dialog.custom_color_open);
        assert!(app.layer_dialog.edit_id.is_none());
        assert_eq!(app.layer_dialog.wood_mode, "none");
        assert!((app.layer_dialog.wood_thickness - 10.0).abs() < 1e-6);

        let before_count = app.layout.layers.as_ref().map(|l| l.len()).unwrap_or(0);
        app.layer_dialog.name = "Mountain Line".into();
        app.layer_dialog.height_mm = 160.26;
        app.layer_dialog.color = "#12abef".into();
        app.layer_dialog.wood_mode = "tight".into();
        app.layer_dialog.wood_thickness = 75.0; // clamps to 50.0
        app.apply_layer_dialog();

        assert!(!app.layer_dialog.show);
        assert!(!app.layer_dialog.focus_name);
        assert!(!app.layer_dialog.custom_color_open);
        let layers = app.layout.layers.as_ref().expect("layers present");
        assert_eq!(layers.len(), before_count + 1);
        let created = layers.last().unwrap();
        assert_eq!(created.name, "Mountain Line");
        assert_eq!(created.height_mm, Some(160.3));
        assert_eq!(created.color.as_deref(), Some("#12abef"));
        assert_eq!(created.wood_plate_mode.as_deref(), Some("tight"));
        assert_eq!(created.wood_plate_thickness_mm, Some(50.0));
        let created_id = created.id.clone();

        // Open next new layer -> height should auto-offset +80 mm above 160.3 mm
        app.open_layer_dialog_new();
        assert!((app.layer_dialog.height_mm - 240.3).abs() < 1e-6);

        // Editing with blank name preserves existing layer name
        app.open_layer_dialog_edit(&created_id);
        app.layer_dialog.name = "   ".into();
        app.layer_dialog.wood_mode = "table".into();
        app.layer_dialog.wood_thickness = 1.0; // clamps to 2.0
        app.apply_layer_dialog();

        let updated = app
            .layout
            .layers
            .as_ref()
            .unwrap()
            .iter()
            .find(|l| l.id == created_id)
            .unwrap();
        assert_eq!(updated.name, "Mountain Line");
        assert_eq!(updated.wood_plate_mode.as_deref(), Some("table"));
        assert_eq!(updated.wood_plate_thickness_mm, Some(2.0));
    }

    #[test]
    fn layer_dialog_renders_headless_create_and_edit_and_closes_on_escape() {
        let mut app = RailbenchApp::default();
        let ctx = egui::Context::default();
        app.open_layer_dialog_new();
        app.dark_mode = true;
        app.lang = Lang::De;

        let run_frame = |ctx: &egui::Context, app: &mut RailbenchApp, keys: Vec<egui::Key>| {
            let events = keys
                .into_iter()
                .map(|key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .collect();
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                if app.layer_dialog.show {
                    draw_layer_edit_dialog(ctx, app);
                }
            });
        };

        // 1. Create mode render clears focus flag without panicking
        run_frame(&ctx, &mut app, vec![]);
        assert!(app.layer_dialog.show);
        assert!(!app.layer_dialog.focus_name);

        // 2. Edit mode in light theme with tight wood plate + custom color picker open
        app.dark_mode = false;
        app.lang = Lang::En;
        app.open_layer_dialog_edit("layer-1");
        app.layer_dialog.wood_mode = "tight".into();
        app.layer_dialog.custom_color_open = true;
        run_frame(&ctx, &mut app, vec![]);
        assert!(app.layer_dialog.show);
        assert!(app.layer_dialog.custom_color_open);

        // 3. First Escape closes custom color drawer; second Escape closes the dialog
        run_frame(&ctx, &mut app, vec![egui::Key::Escape]);
        assert!(app.layer_dialog.show);
        assert!(!app.layer_dialog.custom_color_open);

        run_frame(&ctx, &mut app, vec![egui::Key::Escape]);
        assert!(!app.layer_dialog.show);
    }
}


/// "Punkt bearbeiten": enter the coordinates of a double-clicked shape vertex
/// (layer plate or baseboard in edit mode). Values are world millimetres, like the rulers.
pub(super) fn draw_sketch_vertex_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let Some(mut dlg) = app.sketch_vertex_dialog.clone() else {
        return;
    };
    // The dialog only makes sense while the shape is still being edited
    if !app.sketcher.active
        || app.sketcher.mode != board_tools::SketchMode::Edit
        || dlg.index >= app.sketcher.edit_points.len()
    {
        app.sketch_vertex_dialog = None;
        return;
    }
    let is_de = app.lang == Lang::De;
    let p = palette(app.dark_mode);
    let n = app.sketcher.edit_points.len();
    let orig = app.sketcher.edit_points[dlg.index];

    let shape_name = match &app.sketcher.target {
        Some(board_tools::SketchTarget::Plate { layer_id, plate_id: Some(pid), .. }) => app
            .layout
            .layers
            .as_ref()
            .and_then(|ls| ls.iter().find(|l| &l.id == layer_id))
            .and_then(|l| l.plates.as_ref())
            .and_then(|ps| ps.iter().find(|pl| &pl.id == pid))
            .and_then(|pl| pl.name.clone())
            .unwrap_or_else(|| pid.clone()),
        Some(board_tools::SketchTarget::Plate { .. }) => (if is_de { "Platte" } else { "Plate" }).to_string(),
        Some(board_tools::SketchTarget::Table { .. }) | None => {
            (if is_de { "Anlagenplatte" } else { "Baseboard" }).to_string()
        }
    };

    let mut apply = false;
    let mut cancel = false;
    let mut open = true;
    egui::Window::new(if is_de { "Punkt bearbeiten" } else { "Edit Point" })
        .id(egui::Id::new("sketch_vertex_dialog"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new(if is_de {
                    format!("{shape_name} – Punkt {} von {n}", dlg.index + 1)
                } else {
                    format!("{shape_name} – point {} of {n}", dlg.index + 1)
                })
                .strong()
                .color(p.text_main),
            );
            ui.add_space(6.0);
            egui::Grid::new("sketch_vertex_grid").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("X:");
                let rx = ui.add(
                    egui::DragValue::new(&mut dlg.x)
                        .speed(1.0)
                        .fixed_decimals(1)
                        .suffix(" mm"),
                );
                if dlg.focus_x {
                    rx.request_focus();
                    dlg.focus_x = false;
                }
                ui.label(
                    RichText::new(if is_de { format!("bisher {:.1}", orig.x) } else { format!("was {:.1}", orig.x) })
                        .size(10.5)
                        .color(p.text_sub),
                );
                ui.end_row();
                ui.label("Y:");
                ui.add(
                    egui::DragValue::new(&mut dlg.y)
                        .speed(1.0)
                        .fixed_decimals(1)
                        .suffix(" mm"),
                );
                ui.label(
                    RichText::new(if is_de { format!("bisher {:.1}", orig.y) } else { format!("was {:.1}", orig.y) })
                        .size(10.5)
                        .color(p.text_sub),
                );
                ui.end_row();
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(if is_de {
                    "Koordinaten in mm, wie die Lineale (Ursprung 0/0)."
                } else {
                    "Coordinates in mm, as on the rulers (origin 0/0)."
                })
                .size(10.0)
                .color(p.text_sub),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(if is_de { "Übernehmen" } else { "Apply" }).clicked() {
                    apply = true;
                }
                if ui.button(if is_de { "Abbrechen" } else { "Cancel" }).clicked() {
                    cancel = true;
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                apply = true;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
        });

    if apply {
        let target = railbench_core::types::Vec2 { x: dlg.x, y: dlg.y };
        if (target.x - orig.x).abs() > 1e-9 || (target.y - orig.y).abs() > 1e-9 {
            app.push_undo();
            app.sketcher.edit_points[dlg.index] = target;
            let pts = app.sketcher.edit_points.clone();
            app.sketcher
                .commit_points(&mut app.layout, &mut app.next_piece_seq, &pts, false, false);
            app.mark_layout_dirty();
        }
        app.sketch_vertex_dialog = None;
    } else if cancel || !open {
        app.sketch_vertex_dialog = None;
    } else {
        app.sketch_vertex_dialog = Some(dlg);
    }
}

#[cfg(test)]
mod sketch_vertex_dialog_tests {
    use super::*;

    /// App with one rectangular plate on the first layer, opened in shape-edit mode.
    fn app_editing_a_plate() -> (RailbenchApp, String, String) {
        let mut app = RailbenchApp::default();
        let board = board_tools::get_baseboards_slice(&app.layout)[0].clone();
        let bid = board.id.clone().unwrap_or_default();
        let layer = app.layout.layers.as_mut().unwrap().first_mut().unwrap();
        let lid = layer.id.clone();
        let plate = board_tools::make_layer_plate(&board, layer, "Bahnhofsplatte".into(), &mut app.next_piece_seq);
        let pid = plate.id.clone();
        layer.plates = Some(vec![plate]);
        app.sketcher.start_plate_sketch(&app.layout, board_tools::SketchMode::Edit, lid.clone(), bid, Some(pid.clone()), false);
        assert!(app.sketcher.edit_points.len() >= 3);
        (app, lid, pid)
    }

    fn plate_polygon(app: &RailbenchApp, lid: &str, pid: &str) -> Vec<railbench_core::types::Vec2> {
        let boards = board_tools::get_baseboards_slice(&app.layout);
        let plate = app.layout.layers.as_ref().unwrap().iter().find(|l| l.id == lid).unwrap()
            .plates.as_ref().unwrap().iter().find(|p| p.id == pid).unwrap().clone();
        board_tools::get_layer_plate_polygon(&plate, boards.first())
    }

    fn run_frame_with_key(app: &mut RailbenchApp, ctx: &egui::Context, key: Option<egui::Key>) {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
            ..Default::default()
        };
        if let Some(key) = key {
            input.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let _ = ctx.run(input, |c| draw_sketch_vertex_dialog(c, app));
    }

    #[test]
    fn enter_applies_typed_coordinates_to_the_plate_and_is_undoable() {
        let (mut app, lid, pid) = app_editing_a_plate();
        let before = plate_polygon(&app, &lid, &pid);
        let undo_len = app.undo_stack.len();

        app.sketch_vertex_dialog = Some(board_tools::SketchVertexDialog { index: 1, x: 1234.5, y: -67.8, focus_x: false });
        let ctx = egui::Context::default();
        run_frame_with_key(&mut app, &ctx, None); // dialog shown, nothing applied yet
        assert!(app.sketch_vertex_dialog.is_some());
        assert_eq!(app.sketcher.edit_points[1].x, before[1].x);

        run_frame_with_key(&mut app, &ctx, Some(egui::Key::Enter));
        assert!(app.sketch_vertex_dialog.is_none(), "Enter closes the dialog");
        let after = plate_polygon(&app, &lid, &pid);
        assert!(
            after.iter().any(|p| (p.x - 1234.5).abs() < 1e-6 && (p.y + 67.8).abs() < 1e-6),
            "plate must contain the typed point: {after:?}"
        );
        for (i, b) in before.iter().enumerate().filter(|(i, _)| *i != 1) {
            assert!(
                after.iter().any(|a| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6),
                "point {i} {b:?} must not move: {after:?}"
            );
        }
        assert_eq!(app.undo_stack.len(), undo_len + 1);

        app.undo();
        assert_eq!(plate_polygon(&app, &lid, &pid), before, "undo restores the old point");
    }

    #[test]
    fn escape_discards_and_dialog_closes_when_editing_stops() {
        let (mut app, lid, pid) = app_editing_a_plate();
        let before = plate_polygon(&app, &lid, &pid);
        app.sketch_vertex_dialog = Some(board_tools::SketchVertexDialog { index: 0, x: 999.0, y: 999.0, focus_x: false });
        let ctx = egui::Context::default();
        run_frame_with_key(&mut app, &ctx, Some(egui::Key::Escape));
        assert!(app.sketch_vertex_dialog.is_none());
        assert_eq!(plate_polygon(&app, &lid, &pid), before);

        app.sketch_vertex_dialog = Some(board_tools::SketchVertexDialog { index: 0, x: 1.0, y: 1.0, focus_x: false });
        app.sketcher.stop();
        run_frame_with_key(&mut app, &ctx, None);
        assert!(app.sketch_vertex_dialog.is_none(), "no dialog without an active shape edit");
    }

    #[test]
    fn show_plate_names_setting_roundtrips() {
        let mut s = crate::settings::AppSettings::default();
        assert!(s.show_plate_names);
        s.show_plate_names = false;
        let back = crate::settings::AppSettings::from_json_str(&s.to_json_string());
        assert!(!back.show_plate_names);
    }
}
