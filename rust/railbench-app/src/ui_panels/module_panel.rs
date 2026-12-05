use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke};

use crate::board_tools::modules::{
    apply_module_preset, create_module_baseboard, export_board_as_module,
    insert_module_into_layout, load_module_file, save_module_file, validate_module_joints,
    ModuleWarningKind, MODULE_PRESETS,
};
use crate::board_tools::{self, ensure_baseboards, get_baseboards_slice};
use crate::i18n::Lang;
use crate::theme::palette;
use crate::RailbenchApp;

/// Renders the **Module Planning (*Modulplanung*)** card inside the Table (`Platte`) tab:
/// - Standard module presets (FREMO H0 1G/2G/90°, Mini-Max, T-TRAK, N-TRAK)
/// - Apply/clear end-profile on the active board
/// - Save active board as reusable `.railmodule.json` & Insert/Rotate/Snap saved modules
/// - Live module seam & joint validator (*Trennkanten-Prüfung*)
pub(super) fn draw_module_planning_section(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    active_board_id: &str,
    changed: &mut bool,
) {
    let is_de = app.lang == Lang::De;
    let p = palette(app.dark_mode);

    Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if is_de {
                    "MODULPLANUNG (FREMO / T-TRAK / N-TRAK)"
                } else {
                    "MODULE PLANNING (FREMO / T-TRAK / N-TRAK)"
                })
                .strong()
                .size(10.5)
                .color(p.primary),
            );
            ui.add_space(5.0);

            // 1. Add a new standardized module board
            ui.label(
                RichText::new(if is_de { "+ Neues Norm-Modul hinzufügen:" } else { "+ Add Standard Module:" })
                    .size(10.5)
                    .color(p.text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                for preset in MODULE_PRESETS {
                    let short = match preset.id {
                        "fremo-h0-1g" => "FREMO 1G",
                        "fremo-h0-2g" => "FREMO 2G",
                        "fremo-h0-corner90" => "FREMO 90°",
                        "minimax-h0" => "Mini-Max",
                        "t-trak-n" => "T-TRAK",
                        "n-trak" => "N-TRAK",
                        _ => preset.id,
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(format!("+ {short}")).size(10.5).color(p.text_main))
                                .fill(p.bg_sidebar)
                                .stroke(Stroke::new(1.0_f32, p.border_main))
                                .corner_radius(CornerRadius::same(5)),
                        )
                        .on_hover_text(if is_de { preset.name_de } else { preset.name_en })
                        .clicked()
                    {
                        app.push_undo();
                        let existing = get_baseboards_slice(&app.layout);
                        let n = existing.len() + 1;
                        let new_id = format!("mod-{n}");
                        let new_name = format!("{short} #{n}");
                        let bb = create_module_baseboard(new_id.clone(), new_name, preset, &existing);
                        ensure_baseboards(&mut app.layout).push(bb);
                        app.active_board_id = Some(new_id);
                        *changed = true;
                    }
                }
            });

            // 2. Apply / Clear End-Profile on active board
            ui.add_space(5.0);
            let cur_std = get_baseboards_slice(&app.layout)
                .into_iter()
                .find(|b| b.id.as_deref() == Some(active_board_id))
                .and_then(|b| b.module_profile.map(|m| m.standard));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if is_de { "Profil:" } else { "Profile:" })
                        .size(10.5)
                        .color(p.text_muted),
                );
                let cur_lbl = cur_std
                    .as_deref()
                    .and_then(|id| MODULE_PRESETS.iter().find(|pr| pr.id == id))
                    .map(|pr| if is_de { pr.name_de } else { pr.name_en })
                    .unwrap_or(if is_de { "Kein Modulprofil" } else { "No module profile" });
                egui::ComboBox::from_id_salt("active_board_module_profile")
                    .width(175.0)
                    .selected_text(cur_lbl)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(cur_std.is_none(), if is_de { "Kein Modulprofil" } else { "None" })
                            .clicked()
                        {
                            app.push_undo();
                            if let Some(bb) = ensure_baseboards(&mut app.layout)
                                .iter_mut()
                                .find(|b| b.id.as_deref() == Some(active_board_id))
                            {
                                bb.module_profile = None;
                            }
                            *changed = true;
                        }
                        for preset in MODULE_PRESETS {
                            let lbl = if is_de { preset.name_de } else { preset.name_en };
                            if ui.selectable_label(cur_std.as_deref() == Some(preset.id), lbl).clicked() {
                                app.push_undo();
                                if let Some(bb) = ensure_baseboards(&mut app.layout)
                                    .iter_mut()
                                    .find(|b| b.id.as_deref() == Some(active_board_id))
                                {
                                    apply_module_preset(bb, preset);
                                }
                                *changed = true;
                            }
                        }
                    });
            });

            // 3. Reusable Module Library: Save active board / Insert saved module
            ui.add_space(6.0);
            ui.separator();
            ui.label(
                RichText::new(if is_de { "Modul-Bibliothek (.railmodule.json)" } else { "Reusable Module Library (.railmodule.json)" })
                    .size(10.5)
                    .color(p.text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if is_de { "Modul speichern…" } else { "Save Module…" })
                                .strong()
                                .size(10.5)
                                .color(Color32::WHITE),
                        )
                        .fill(p.primary_hover)
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .on_hover_text(if is_de {
                        "Aktuelle Platte inkl. Gleisen, Straßen & 3D-Modellen als wiederverwendbares Modul speichern"
                    } else {
                        "Save active board with its tracks, roads & 3D models as a reusable module"
                    })
                    .clicked()
                {
                    if let Some(module) = export_board_as_module(&app.layout, active_board_id) {
                        let def_name = format!("{}.railmodule.json", module.name.replace(' ', "_"));
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(&def_name)
                            .add_filter("Railbench Module", &["railmodule.json", "json"])
                            .save_file()
                        {
                            match save_module_file(&module, &path) {
                                Ok(()) => app.show_toast(if is_de {
                                    format!("Modul '{}' gespeichert ({} Gleise)", module.name, module.pieces.len())
                                } else {
                                    format!("Saved module '{}' ({} tracks)", module.name, module.pieces.len())
                                }),
                                Err(e) => app.show_toast(format!("Error: {e}")),
                            }
                        }
                    }
                }

                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if is_de { "Modul einfügen…" } else { "Insert Module…" })
                                .strong()
                                .size(10.5)
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(16, 185, 129))
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .on_hover_text(if is_de {
                        "Gespeichertes Modul laden, drehen, an Nachbarmodul einrasten und Gleise verbinden"
                    } else {
                        "Load a saved module, rotate it, snap edge-to-edge, and connect boundary tracks"
                    })
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Railbench Module", &["railmodule.json", "json"])
                        .pick_file()
                    {
                        match load_module_file(&path) {
                            Ok(module) => {
                                app.push_undo();
                                let rot = app.bom_ui.insert_module_rot_deg;
                                let nid = insert_module_into_layout(&mut app.layout, &module, rot, true);
                                app.active_board_id = Some(nid);
                                board_tools::sync_primary_baseboard(&mut app.layout);
                                app.mark_layout_dirty();
                                app.show_toast(if is_de {
                                    format!("Modul '{}' eingefügt ({:.0}°)", module.name, rot)
                                } else {
                                    format!("Inserted module '{}' ({:.0}°)", module.name, rot)
                                });
                            }
                            Err(e) => app.show_toast(format!("Error: {e}")),
                        }
                    }
                }
            });

            // Insertion rotation selector (0° / 90° / 180° / 270°)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if is_de { "Einfüge-Drehung:" } else { "Insert Rotation:" })
                        .size(10.0)
                        .color(p.text_muted),
                );
                for deg in [0.0_f64, 90.0, 180.0, 270.0] {
                    let act = (app.bom_ui.insert_module_rot_deg - deg).abs() < 0.5;
                    if ui
                        .selectable_label(act, format!("{deg:.0}°"))
                        .clicked()
                    {
                        app.bom_ui.insert_module_rot_deg = deg;
                    }
                }
            });

            // 4. Live Seam & Joint Validator
            ui.add_space(6.0);
            ui.separator();
            let warnings = validate_module_joints(&app.layout, &app.catalogs);
            if warnings.is_empty() {
                ui.label(
                    RichText::new(if is_de {
                        "OK · Modulkanten & Übergänge"
                    } else {
                        "OK · Module Seams & Interfaces"
                    })
                    .strong()
                    .size(10.5)
                    .color(Color32::from_rgb(22, 163, 74)),
                );
            } else {
                ui.label(
                    RichText::new(if is_de {
                        format!("! {} Trennkanten-Hinweise:", warnings.len())
                    } else {
                        format!("! {} Module Seam Warnings:", warnings.len())
                    })
                    .strong()
                    .size(10.5)
                    .color(Color32::from_rgb(239, 68, 68)),
                );
                for w in warnings.iter().take(6) {
                    let col = match w.kind {
                        ModuleWarningKind::TurnoutOnSeam => Color32::from_rgb(239, 68, 68),
                        _ => Color32::from_rgb(217, 119, 6),
                    };
                    ui.label(
                        RichText::new(format!("• {}", if is_de { &w.detail_de } else { &w.detail_en }))
                            .size(10.0)
                            .color(col),
                    );
                }
            }
        });
}
