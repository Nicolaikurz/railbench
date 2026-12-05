use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke};

use crate::i18n::Lang;
use crate::RailbenchApp;

use super::stellwerk_theme::StellwerkTheme;

pub(super) fn draw_stellwerk_routes_bar(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    th: &StellwerkTheme,
    is_de: bool,
) {
    let pick_active = app.cab_ui.route_pick_mode;
    let has_routes = !app.vehicle_sim.routes.is_empty();
    let has_active = !app.vehicle_sim.active_routes.is_empty();

    Frame::new()
        .fill(th.header_bg)
        .inner_margin(Margin::symmetric(8, 4))
        .stroke(Stroke::new(1.0_f32, th.header_border))
        .show(ui, |ui| {
            if th.dark_mode {
                crate::theme::style_toolbar_ui(ui, crate::theme::palette(true));
            }
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 21.0;
            ui.spacing_mut().button_padding = egui::vec2(7.0, 2.0);
            ui.horizontal_wrapped(|ui| {
                let set_lbl = if pick_active {
                    if app.cab_ui.route_start_piece.is_some() {
                        if is_de { "Zielgleis klicken…" } else { "Click destination…" }
                    } else if is_de {
                        "Startgleis klicken…"
                    } else {
                        "Click start track…"
                    }
                } else if is_de {
                    "Fahrstraße stellen"
                } else {
                    "Set Route"
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(set_lbl)
                                .strong()
                                .size(11.0)
                                .color(if pick_active { Color32::WHITE } else { th.header_text }),
                        )
                        .fill(if pick_active { Color32::from_rgb(2, 132, 199) } else { th.btn_bg })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if pick_active { Color32::from_rgb(56, 189, 248) } else { th.btn_border },
                        ))
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .on_hover_text(if is_de {
                        "Start- und Zielgleis auf dem Stelltisch anklicken, um alle Weichen zu stellen"
                    } else {
                        "Click start then destination track on mimic board to throw all turnouts"
                    })
                    .clicked()
                {
                    app.cab_ui.route_pick_mode = !app.cab_ui.route_pick_mode;
                    app.cab_ui.route_start_piece = None;
                }

                // Auto-Block signal toggle & bulk Hp0 / Hp1 signal controls
                let blk_on = app.vehicle_sim.auto_block_signals;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Auto-Block")
                                .strong()
                                .size(10.5)
                                .color(if blk_on { Color32::WHITE } else { th.header_text }),
                        )
                        .fill(if blk_on { Color32::from_rgb(22, 163, 74) } else { th.btn_bg })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if blk_on { Color32::from_rgb(74, 222, 128) } else { th.btn_border },
                        ))
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .on_hover_text(if is_de {
                        "Signale auf belegten Abschnitten automatisch auf Hp0 (Halt) stellen"
                    } else {
                        "Automatically set signals on occupied blocks to Hp0 (Stop)"
                    })
                    .clicked()
                {
                    app.vehicle_sim.auto_block_signals = !app.vehicle_sim.auto_block_signals;
                }

                let has_signals = app.layout.pieces.iter().any(|p| p.has_signal == Some(true));
                if has_signals {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_de { "Alle Hp0" } else { "All Hp0" })
                                    .strong()
                                    .size(10.5)
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(185, 28, 28))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(248, 113, 113)))
                            .corner_radius(CornerRadius::same(5)),
                        )
                        .on_hover_text(if is_de {
                            "Alle Signale sofort auf Hp0 (Halt) stellen"
                        } else {
                            "Set all signals immediately to Hp0 (Stop)"
                        })
                        .clicked()
                    {
                        app.vehicle_sim
                            .set_all_signals_aspect(&app.layout, railbench_core::types::SignalAspect::Hp0);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_de { "Alle Hp1" } else { "All Hp1" })
                                    .strong()
                                    .size(10.5)
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(21, 128, 61))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(74, 222, 128)))
                            .corner_radius(CornerRadius::same(5)),
                        )
                        .on_hover_text(if is_de {
                            "Alle Signale auf Hp1 (Fahrt) stellen"
                        } else {
                            "Set all signals to Hp1 (Proceed)"
                        })
                        .clicked()
                    {
                        app.vehicle_sim
                            .set_all_signals_aspect(&app.layout, railbench_core::types::SignalAspect::Hp1);
                    }
                }

                // Direct German Level Crossing (BÜ) dispatcher controls
                let bu_count = app.vehicle_sim.level_crossings.len();
                if bu_count > 0 {
                    ui.separator();
                    let mut cycle_bu: Option<usize> = None;
                    let mut reset_bu: Option<usize> = None;
                    for idx in 0..bu_count {
                        let closed = app.vehicle_sim.crossing_closed.get(idx).copied().unwrap_or(false);
                        let ov = app.vehicle_sim.crossing_override(idx);
                        let (fill, border, txt_col) = if closed {
                            (Color32::from_rgb(185, 28, 28), Color32::from_rgb(248, 113, 113), Color32::WHITE)
                        } else if ov.is_some() {
                            (Color32::from_rgb(180, 83, 9), Color32::from_rgb(251, 191, 36), Color32::WHITE)
                        } else {
                            (th.btn_bg, th.btn_border, th.header_text)
                        };
                        let state_lbl = match (ov, closed) {
                            (None, true) => if is_de { "AUTO · ZU" } else { "AUTO · CLOSED" },
                            (None, false) => if is_de { "AUTO · FREI" } else { "AUTO · OPEN" },
                            (Some(true), _) => if is_de { "MAN · ZU" } else { "MAN · CLOSED" },
                            (Some(false), _) => if is_de { "MAN · AUF" } else { "MAN · OPEN" },
                        };
                        let tracks_n = app.vehicle_sim.level_crossings[idx].tracks.len();
                        let prefix = if is_de { "BÜ" } else { "Crossing" };
                        let lbl = if tracks_n > 1 {
                            format!("{prefix} {} ({}x) · {}", idx + 1, tracks_n, state_lbl)
                        } else {
                            format!("{prefix} {} · {}", idx + 1, state_lbl)
                        };
                        let resp = ui
                            .add(
                                egui::Button::new(RichText::new(lbl).strong().size(10.5).color(txt_col))
                                    .fill(fill)
                                    .stroke(Stroke::new(1.0_f32, border))
                                    .corner_radius(CornerRadius::same(5)),
                            )
                            .on_hover_text(if is_de {
                                "Linksklick: Auto -> Gesichert (Bü 1) -> Offen (Bü 0) · Rechtsklick: Auto"
                            } else {
                                "Left-click: Auto -> Closed (Bü 1) -> Open (Bü 0) · Right-click: Auto"
                            });
                        if resp.clicked() {
                            cycle_bu = Some(idx);
                        } else if resp.secondary_clicked() {
                            reset_bu = Some(idx);
                        }
                    }
                    if let Some(i) = cycle_bu {
                        app.vehicle_sim
                            .cycle_crossing_override(i, &app.layout, &app.catalogs);
                    }
                    if let Some(i) = reset_bu {
                        app.vehicle_sim
                            .set_crossing_override(i, None, &app.layout, &app.catalogs);
                    }
                    if !app.vehicle_sim.crossing_overrides.is_empty()
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if is_de { "BÜ Auto" } else { "Crossings Auto" })
                                        .size(10.5)
                                        .color(th.header_text),
                                )
                                .fill(th.btn_bg)
                                .stroke(Stroke::new(1.0_f32, th.btn_border))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                    {
                        app.vehicle_sim
                            .set_all_crossings_auto(&app.layout, &app.catalogs);
                    }
                }

                if has_active
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_de { "Auflösen" } else { "Release" })
                                    .size(10.5)
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(185, 28, 28))
                            .corner_radius(CornerRadius::same(5)),
                        )
                        .clicked()
                {
                    app.vehicle_sim.release_all_routes();
                }

                // Save transient clicked route as a named preset
                let mut save_pending = false;
                if app.cab_ui.pending_route.is_some() {
                    ui.separator();
                    ui.add_sized(
                        [115.0, 20.0],
                        egui::TextEdit::singleline(&mut app.cab_ui.route_name_draft)
                            .hint_text(if is_de { "Fahrstraßenname" } else { "Route name" }),
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_de { "Speichern" } else { "Save" })
                                    .strong()
                                    .size(10.5)
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(16, 185, 129))
                            .corner_radius(CornerRadius::same(5)),
                        )
                        .clicked()
                    {
                        save_pending = true;
                    }
                }
                if save_pending {
                    if let Some(mut rt) = app.cab_ui.pending_route.take() {
                        let name = app.cab_ui.route_name_draft.trim();
                        if !name.is_empty() {
                            rt.name = name.to_string();
                        }
                        if !app.vehicle_sim.routes.iter().any(|r| r.id == rt.id) {
                            app.vehicle_sim.routes.push(rt);
                        } else if let Some(existing) =
                            app.vehicle_sim.routes.iter_mut().find(|r| r.id == rt.id)
                        {
                            *existing = rt;
                        }
                    }
                }

                // Saved route preset chips
                if has_routes {
                    ui.separator();
                    let mut activate_id: Option<String> = None;
                    let mut delete_id: Option<String> = None;
                    for rt in &app.vehicle_sim.routes {
                        let is_act = app.vehicle_sim.active_routes.iter().any(|a| a.id == rt.id);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(&rt.name)
                                            .strong()
                                            .size(10.5)
                                            .color(if is_act { Color32::WHITE } else { th.header_text }),
                                    )
                                    .fill(if is_act { Color32::from_rgb(16, 185, 129) } else { th.btn_bg })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_act { Color32::from_rgb(52, 211, 153) } else { th.btn_border },
                                    ))
                                    .corner_radius(CornerRadius::same(5)),
                                )
                                .on_hover_text(if is_de {
                                    "Fahrstrasse aktivieren (Weichen & Signal stellen)"
                                } else {
                                    "Activate route (set turnouts & clear entry signal)"
                                })
                                .clicked()
                            {
                                activate_id = Some(rt.id.clone());
                            }
                            if ui.small_button("×").clicked() {
                                delete_id = Some(rt.id.clone());
                            }
                        });
                    }
                    if let Some(rid) = activate_id {
                        app.vehicle_sim.activate_saved_route(&rid);
                    }
                    if let Some(rid) = delete_id {
                        app.vehicle_sim.routes.retain(|r| r.id != rid);
                        app.vehicle_sim.active_routes.retain(|r| r.id != rid);
                    }
                } else if !pick_active && app.cab_ui.pending_route.is_none() {
                    let _ = Lang::De;
                    ui.label(
                        RichText::new(if is_de {
                            "Start & Ziel für Fahrstraße wählen"
                        } else {
                            "Pick start & end track to set a route"
                        })
                        .size(10.5)
                        .color(th.header_muted),
                    );
                }
            });
        });
}
