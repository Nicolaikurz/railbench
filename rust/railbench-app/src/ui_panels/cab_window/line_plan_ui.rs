use eframe::egui::{self, Color32, CornerRadius, FontId, Frame, Margin, Pos2, RichText, Sense, Stroke};

use crate::i18n::Lang;
use crate::vehicle_sim::{TrainLinePlan, VehicleDomain, VehicleKind};
use crate::RailbenchApp;

/// Renders the **Automation (*Automatik*)** tab inside the unified right sidebar
/// right next to the Signal Box. Lets the user choose any spawned Train or Car/Truck/Bus,
/// build multi-stop routes (2..N stops), configure per-stop dwell & direction reversal,
/// toggle Bounce/Loop mode, and watch a live transit line schematic.
pub(super) fn draw_automation_tab_contents(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
) {
    let is_de = app.lang == Lang::De;

    // 1. Header bar (calm, matching Main Window cards)
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(if is_de { "LINIENPLAN" } else { "LIVE LINES" })
                .strong()
                .size(10.5)
                .color(p.text_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let any_plan = app
                .vehicle_sim
                .vehicles
                .iter()
                .any(|v| v.line_plan.as_ref().is_some_and(|lp| lp.stops.len() >= 2));
            if any_plan {
                let any_running = app
                    .vehicle_sim
                    .vehicles
                    .iter()
                    .any(|v| v.line_plan.as_ref().is_some_and(|lp| lp.active));
                let lbl = if any_running {
                    if is_de { "Alle Stop" } else { "Stop All" }
                } else if is_de {
                    "Alle Start"
                } else {
                    "Start All"
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(lbl).strong().size(10.0).color(Color32::WHITE))
                            .fill(if any_running {
                                Color32::from_rgb(185, 28, 28)
                            } else {
                                Color32::from_rgb(22, 163, 74)
                            })
                            .corner_radius(CornerRadius::same(5)),
                    )
                    .clicked()
                {
                    let target = !any_running;
                    for v in &mut app.vehicle_sim.vehicles {
                        if let Some(ref mut lp) = v.line_plan {
                            if lp.stops.len() >= 2 {
                                lp.active = target;
                            }
                        }
                    }
                    if target {
                        app.vehicle_sim.running = true;
                    }
                }
            }
        });
    });
    ui.add_space(4.0);

            // 2. Vehicle Selector (choose any Train or Car/Truck/Bus)
            let eligible: Vec<(String, String, VehicleKind, VehicleDomain, bool, usize)> = app
                .vehicle_sim
                .vehicles
                .iter()
                .filter(|v| v.domain == VehicleDomain::Road || v.kind.is_locomotive())
                .map(|v| {
                    let active = v.line_plan.as_ref().is_some_and(|lp| lp.active);
                    let stops = v.line_plan.as_ref().map_or(0, |lp| lp.stops.len());
                    (v.id.clone(), v.name.clone(), v.kind, v.domain, active, stops)
                })
                .collect();

            if eligible.is_empty() {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(if is_de {
                        "Zuerst eine Lok oder ein Auto im Fahrbetrieb spawnen."
                    } else {
                        "Spawn a locomotive or car in the Drive panel first."
                    })
                    .size(11.5)
                    .color(p.text_muted),
                );
                return;
            }

            // Ensure a valid vehicle is selected for automation
            let sel_id = app
                .cab_ui
                .line_pick_vehicle_id
                .clone()
                .filter(|id| eligible.iter().any(|e| &e.0 == id))
                .or_else(|| {
                    app.vehicle_sim
                        .selected_vehicle_id
                        .clone()
                        .filter(|id| eligible.iter().any(|e| &e.0 == id))
                })
                .unwrap_or_else(|| eligible[0].0.clone());
            app.cab_ui.line_pick_vehicle_id = Some(sel_id.clone());

            ui.label(
                RichText::new(if is_de { "Fahrzeug wählen (Zug / Auto):" } else { "Choose Vehicle (Train / Car):" })
                    .size(10.5)
                    .color(p.text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                for (vid, name, kind, domain, is_act, stop_cnt) in &eligible {
                    let is_sel = *vid == sel_id;
                    let badge = match (domain, kind) {
                        (VehicleDomain::Rail, _) => if is_de { "Zug" } else { "Train" },
                        (_, VehicleKind::Bus) => "Bus",
                        (_, VehicleKind::Truck) => "LKW",
                        _ => if is_de { "PKW" } else { "Car" },
                    };
                    let txt = if *stop_cnt > 0 {
                        format!("[{badge}] {name} ({stop_cnt})")
                    } else {
                        format!("[{badge}] {name}")
                    };
                    let fill = if is_sel {
                        p.primary_hover
                    } else if *is_act {
                        Color32::from_rgb(21, 128, 61)
                    } else {
                        p.bg_sidebar
                    };
                    let txt_col = if is_sel || *is_act { Color32::WHITE } else { p.text_main };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(txt).strong().size(10.5).color(txt_col))
                                .fill(fill)
                                .stroke(Stroke::new(1.0_f32, if is_sel { p.primary } else { p.border_main }))
                                .corner_radius(CornerRadius::same(5)),
                        )
                        .clicked()
                    {
                        app.cab_ui.line_pick_vehicle_id = Some(vid.clone());
                        app.vehicle_sim.selected_vehicle_id = Some(vid.clone());
                    }
                }
            });

            ui.add_space(6.0);
            ui.separator();

            // 3. Selected Vehicle Automation Editor & Live Multi-Stop Line Diagram
            let Some(v_idx) = app.vehicle_sim.vehicles.iter().position(|v| v.id == sel_id) else {
                return;
            };
            let v_domain = app.vehicle_sim.vehicles[v_idx].domain;
            let v_cur_piece = app.vehicle_sim.vehicles[v_idx].piece_id.clone();
            let v_kmh = app.vehicle_sim.vehicles[v_idx].scale_speed_kmh(&app.layout.scale);
            let picking = app.cab_ui.line_pick_stage > 0;

            // Live transit schematic when 2+ stops exist
            if let Some(lp) = app.vehicle_sim.vehicles[v_idx].line_plan.clone() {
                if lp.stops.len() >= 2 {
                    draw_live_multi_stop_diagram(ui, &lp, v_kmh, is_de, app.dark_mode, p);
                    ui.add_space(6.0);
                }
            }

            let bus_stops = if v_domain == VehicleDomain::Road {
                crate::vehicle_sim::layout_bus_stops(&app.layout, &app.catalogs)
            } else {
                Vec::new()
            };

            // Add-Stop Action Row
            ui.horizontal_wrapped(|ui| {
                let pick_lbl = if picking {
                    if is_de { "Fertig (Klicken aktiv…)" } else { "Done (Picking…)" }
                } else if v_domain == VehicleDomain::Road {
                    if is_de { "+ Haltestelle klicken" } else { "+ Pick Road Stop" }
                } else if is_de {
                    "+ Halt im Stellwerk"
                } else {
                    "+ Pick Track Stop"
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(pick_lbl)
                                .strong()
                                .size(10.5)
                                .color(Color32::WHITE),
                        )
                        .fill(if picking {
                            Color32::from_rgb(16, 185, 129)
                        } else {
                            Color32::from_rgb(2, 132, 199)
                        })
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .on_hover_text(if is_de {
                        "Gleise oder Straßen im Stellwerk anklicken, um weitere Halte hinzuzufügen"
                    } else {
                        "Click tracks or streets on the Signal Box to append stops"
                    })
                    .clicked()
                {
                    app.cab_ui.line_pick_stage = if picking { 0 } else { 1 };
                    app.cab_ui.route_pick_mode = false;
                    if app.cab_ui.line_pick_stage > 0 && app.cab_ui.view_layout == 0 {
                        app.cab_ui.view_layout = 2;
                    }
                }

                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if is_de { "+ Aktuelle Pos." } else { "+ Current Pos" })
                                .size(10.5)
                                .color(p.text_main),
                        )
                        .fill(p.bg_sidebar)
                        .stroke(Stroke::new(1.0_f32, p.border_main))
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .clicked()
                {
                    let rev_default = v_domain == VehicleDomain::Rail;
                    app.vehicle_sim.add_line_stop(
                        &app.layout,
                        &app.catalogs,
                        &sel_id,
                        &v_cur_piece,
                        4.0,
                        rev_default,
                    );
                }

                if !bus_stops.is_empty() {
                    let existing_ids: std::collections::HashSet<&str> = app.vehicle_sim.vehicles[v_idx]
                        .line_plan
                        .as_ref()
                        .map(|lp| lp.stops.iter().map(|s| s.piece_id.as_str()).collect())
                        .unwrap_or_default();
                    let missing_cnt = bus_stops
                        .iter()
                        .filter(|(pid, _)| !existing_ids.contains(pid.as_str()))
                        .count();
                    let all_lbl = if is_de {
                        format!("+ Alle Bushaltestellen ({missing_cnt})")
                    } else {
                        format!("+ All Bus Stops ({missing_cnt})")
                    };
                    if ui
                        .add_enabled(
                            missing_cnt > 0,
                            egui::Button::new(
                                RichText::new(all_lbl)
                                    .strong()
                                    .size(10.5)
                                    .color(if missing_cnt > 0 {
                                        Color32::from_rgb(15, 23, 42)
                                    } else {
                                        p.text_muted
                                    }),
                            )
                            .fill(if missing_cnt > 0 {
                                Color32::from_rgb(250, 204, 21)
                            } else {
                                p.bg_sidebar
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if missing_cnt > 0 {
                                    Color32::from_rgb(21, 128, 61)
                                } else {
                                    p.border_main
                                },
                            ))
                            .corner_radius(CornerRadius::same(5)),
                        )
                        .on_hover_text(if is_de {
                            "Alle Bushaltestellen der Anlage automatisch als Halte hinzufügen"
                        } else {
                            "Automatically add all placed Bus Stop pieces as scheduled stops"
                        })
                        .clicked()
                    {
                        app.vehicle_sim
                            .add_all_bus_stops(&app.layout, &app.catalogs, &sel_id, 5.0);
                    }
                }
            });

            if !bus_stops.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if is_de {
                        "Bushaltestellen (1-Klick hinzufügen):"
                    } else {
                        "Bus Stops (1-click add):"
                    })
                    .size(10.0)
                    .color(p.text_muted),
                );
                let mut add_bus_pid: Option<String> = None;
                let in_plan: std::collections::HashSet<String> = app.vehicle_sim.vehicles[v_idx]
                    .line_plan
                    .as_ref()
                    .map(|lp| lp.stops.iter().map(|s| s.piece_id.clone()).collect())
                    .unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    for (pid, idx) in &bus_stops {
                        let already = in_plan.contains(pid);
                        let lbl = if already {
                            format!("✓ H {idx}")
                        } else {
                            format!("+ H {idx}")
                        };
                        let chip_fill = if already {
                            Color32::from_rgba_unmultiplied(22, 163, 74, 34)
                        } else {
                            Color32::from_rgba_unmultiplied(250, 204, 21, 44)
                        };
                        let chip_border = if already {
                            Color32::from_rgb(21, 128, 61)
                        } else {
                            Color32::from_rgb(202, 138, 4)
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lbl).strong().size(10.0).color(p.text_main),
                                )
                                .fill(chip_fill)
                                .stroke(Stroke::new(1.0_f32, chip_border))
                                .corner_radius(CornerRadius::same(10)),
                            )
                            .clicked()
                        {
                            add_bus_pid = Some(pid.clone());
                        }
                    }
                });
                if let Some(pid) = add_bus_pid {
                    app.vehicle_sim
                        .add_line_stop(&app.layout, &app.catalogs, &sel_id, &pid, 5.0, false);
                }
            }

            if picking {
                ui.label(
                    RichText::new(if v_domain == VehicleDomain::Road {
                        if is_de {
                            "Straße im Stellwerk anklicken, um Haltestelle hinzuzufügen."
                        } else {
                            "Click any street on the Signal Box to add a road stop."
                        }
                    } else if is_de {
                        "Gleis im Stellwerk anklicken, um Bahnhof/Halt hinzuzufügen."
                    } else {
                        "Click any track on the Signal Box to add a train stop."
                    })
                    .size(10.0)
                    .color(Color32::from_rgb(56, 189, 248)),
                );
            }

            ui.add_space(6.0);

            // Stop List Editor (Name, Dwell, Reverse Direction toggle, Reorder, Delete)
            let mut remove_idx: Option<usize> = None;
            let mut move_op: Option<(usize, isize)> = None;
            let mut start_sim = false;
            let mut clear_all = false;

            egui::ScrollArea::vertical()
                .id_salt("automation_stops_scroll")
                .max_height((ui.available_height() - 105.0).max(90.0))
                .show(ui, |ui| {
                    let Some(lp) = app.vehicle_sim.vehicles[v_idx].line_plan.as_mut() else {
                        ui.label(
                            RichText::new(if is_de {
                                "Noch keine Halte. Füge mindestens 2 Halte hinzu."
                            } else {
                                "No stops yet. Add at least 2 stops to run."
                            })
                            .size(10.5)
                            .color(p.text_muted),
                        );
                        return;
                    };
                    let n_stops = lp.stops.len();
                    for (si, stop) in lp.stops.iter_mut().enumerate() {
                        let is_target = lp.active && lp.target_stop_idx == si;
                        Frame::new()
                            .fill(p.bg_card)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if is_target { p.primary } else { p.border_main },
                            ))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(7, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("#{}", si + 1))
                                            .strong()
                                            .monospace()
                                            .size(10.5)
                                            .color(if is_target {
                                                Color32::from_rgb(16, 185, 129)
                                            } else {
                                                p.primary
                                            }),
                                    );
                                    ui.add_sized(
                                        [105.0, 19.0],
                                        egui::TextEdit::singleline(&mut stop.name),
                                    );
                                    ui.add_sized(
                                        [46.0, 19.0],
                                        egui::DragValue::new(&mut stop.dwell_s)
                                            .range(0.5..=60.0)
                                            .speed(0.2)
                                            .suffix("s"),
                                    );
                                    // Direction reversal toggle per stop
                                    let rev_lbl = if stop.reverse_here {
                                        if is_de { "↔ Wenden" } else { "↔ Rev" }
                                    } else if is_de {
                                        "> Weiter"
                                    } else {
                                        "> Fwd"
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(rev_lbl)
                                                    .strong()
                                                    .size(9.5)
                                                    .color(if stop.reverse_here {
                                                        Color32::WHITE
                                                    } else {
                                                        p.text_main
                                                    }),
                                            )
                                            .fill(if stop.reverse_here {
                                                Color32::from_rgb(217, 119, 6)
                                            } else {
                                                p.bg_card
                                            })
                                            .corner_radius(CornerRadius::same(4)),
                                        )
                                        .on_hover_text(if is_de {
                                            "Richtungswechsel an diesem Halt ein-/ausschalten"
                                        } else {
                                            "Toggle whether vehicle reverses direction at this stop"
                                        })
                                        .clicked()
                                    {
                                        stop.reverse_here = !stop.reverse_here;
                                    }
                                    if si > 0 && ui.small_button("^").clicked() {
                                        move_op = Some((si, -1));
                                    }
                                    if si + 1 < n_stops && ui.small_button("v").clicked() {
                                        move_op = Some((si, 1));
                                    }
                                    if ui.small_button("×").clicked() {
                                        remove_idx = Some(si);
                                    }
                                });
                            });
                        ui.add_space(3.0);
                    }
                });

            if let Some((si, delta)) = move_op {
                if let Some(lp) = app.vehicle_sim.vehicles[v_idx].line_plan.as_mut() {
                    let ni = (si as isize + delta) as usize;
                    if ni < lp.stops.len() {
                        lp.stops.swap(si, ni);
                        lp.current_leg_pieces.clear();
                    }
                }
            }
            if let Some(ri) = remove_idx {
                if let Some(lp) = app.vehicle_sim.vehicles[v_idx].line_plan.as_mut() {
                    if ri < lp.stops.len() {
                        lp.stops.remove(ri);
                        lp.current_leg_pieces.clear();
                        if lp.stops.len() < 2 {
                            lp.active = false;
                        }
                        if lp.target_stop_idx >= lp.stops.len() {
                            lp.target_stop_idx = lp.stops.len().saturating_sub(1);
                        }
                    }
                }
            }

            ui.separator();

            // 4. Mode (Pendel vs Ring), Cruise Speed, and Start/Pause Controls
            if let Some(lp) = app.vehicle_sim.vehicles[v_idx].line_plan.as_mut() {
                ui.horizontal(|ui| {
                    let bounce_lbl = if is_de { "Pendel (1↔N)" } else { "Bounce (1↔N)" };
                    let loop_lbl = if is_de { "Ring (1-N-1)" } else { "Loop (1-N-1)" };
                    for (is_b, lbl) in [(true, bounce_lbl), (false, loop_lbl)] {
                        let act = lp.bounce_mode == is_b;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lbl)
                                        .strong()
                                        .size(10.0)
                                        .color(if act { Color32::WHITE } else { p.text_main }),
                                )
                                .fill(if act { p.primary_hover } else { p.bg_sidebar })
                                .stroke(Stroke::new(1.0_f32, p.border_main))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            lp.bounce_mode = is_b;
                        }
                    }
                });

                let mut pct = (lp.cruise_throttle * 100.0).round();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if is_de { "Tempo" } else { "Speed" }).size(10.5).color(p.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("{pct:.0}%")).strong().size(10.5).color(p.text_main));
                    });
                });
                if crate::theme::railbench_slider(ui, &mut pct, 25.0..=100.0, None, None).changed() {
                    lp.cruise_throttle = (pct / 100.0).clamp(0.25, 1.0);
                }

                let can_run = lp.stops.len() >= 2;
                ui.horizontal(|ui| {
                    let run_lbl = if lp.active {
                        if is_de { "Automatik: AN" } else { "Automation: ON" }
                    } else if is_de {
                        "Automatik starten"
                    } else {
                        "Start Automation"
                    };
                    if ui
                        .add_enabled(
                            can_run,
                            egui::Button::new(
                                RichText::new(run_lbl)
                                    .strong()
                                    .size(11.0)
                                    .color(if lp.active { Color32::WHITE } else { p.text_main }),
                            )
                            .fill(if lp.active { Color32::from_rgb(16, 185, 129) } else { p.bg_sidebar })
                            .stroke(Stroke::new(1.0_f32, p.border_main))
                            .corner_radius(CornerRadius::same(5)),
                        )
                        .clicked()
                    {
                        lp.active = !lp.active;
                        if lp.active {
                            start_sim = true;
                        }
                    }

                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_de { "Leeren" } else { "Clear" })
                                    .size(10.5)
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(185, 28, 28))
                            .corner_radius(CornerRadius::same(5)),
                        )
                        .clicked()
                    {
                        clear_all = true;
                    }
                });
            }
            if start_sim {
                app.vehicle_sim.vehicles[v_idx].shuttle_enabled = false;
                app.vehicle_sim.vehicles[v_idx].headlights = true;
                app.vehicle_sim.running = true;
                app.cab_ui.line_pick_stage = 0;
            }
            if clear_all {
                app.vehicle_sim.vehicles[v_idx].line_plan = None;
            }
}

fn draw_live_multi_stop_diagram(
    ui: &mut egui::Ui,
    lp: &TrainLinePlan,
    kmh: f64,
    is_de: bool,
    dark_mode: bool,
    p: crate::theme::RailbenchPalette,
) {
    let target_name = lp
        .target_stop()
        .map(|s| s.name.as_str())
        .unwrap_or("—");
    let (status_txt, status_col) = if !lp.active {
        (if is_de { "Pausiert".to_string() } else { "Paused".to_string() }, p.text_muted)
    } else if lp.dwell_remaining_s > 0.0 {
        (
            if is_de {
                format!("● Halt {target_name} · {:.1} s", lp.dwell_remaining_s)
            } else {
                format!("● Stop {target_name} · {:.1} s", lp.dwell_remaining_s)
            },
            Color32::from_rgb(245, 158, 11),
        )
    } else {
        (
            format!("▶ {target_name} · {kmh:.0} km/h"),
            Color32::from_rgb(16, 185, 129),
        )
    };

    Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(status_txt).strong().monospace().size(10.5).color(status_col));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let trips_lbl = if is_de {
                        format!("Fahrten: {}", lp.completed_trips)
                    } else {
                        format!("Trips: {}", lp.completed_trips)
                    };
                    ui.label(
                        RichText::new(trips_lbl)
                            .monospace()
                            .size(10.0)
                            .color(p.text_muted),
                    );
                });
            });

            let n = lp.stops.len();
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), Sense::hover());
            let painter = ui.painter_at(rect);
            let cy = rect.min.y + 13.0;
            let x0 = rect.min.x + 12.0;
            let x1 = rect.max.x - 12.0;
            let rail_col = if dark_mode {
                Color32::from_rgb(71, 85, 105)
            } else {
                Color32::from_rgb(180, 172, 158)
            };
            painter.line_segment([Pos2::new(x0, cy), Pos2::new(x1, cy)], Stroke::new(3.0_f32, rail_col));

            let stop_x = |i: usize| -> f32 {
                if n <= 1 {
                    x0
                } else {
                    x0 + (x1 - x0) * (i as f32 / (n - 1) as f32)
                }
            };

            // Draw stop nodes
            for (i, stop) in lp.stops.iter().enumerate() {
                let sx = stop_x(i);
                let is_t = i == lp.target_stop_idx;
                let col = if is_t && lp.active {
                    Color32::from_rgb(16, 185, 129)
                } else if stop.reverse_here {
                    Color32::from_rgb(217, 119, 6)
                } else {
                    Color32::from_rgb(2, 132, 199)
                };
                painter.circle_filled(Pos2::new(sx, cy), 6.5, col);
                painter.text(
                    Pos2::new(sx, cy),
                    egui::Align2::CENTER_CENTER,
                    format!("{}", i + 1),
                    FontId::monospace(8.5),
                    Color32::WHITE,
                );
                if stop.reverse_here {
                    painter.text(
                        Pos2::new(sx, cy + 12.0),
                        egui::Align2::CENTER_CENTER,
                        "↔",
                        FontId::proportional(9.5),
                        Color32::from_rgb(245, 158, 11),
                    );
                }
            }

            // Animated live train/car position marker between previous stop and target stop
            if lp.active && n >= 2 {
                let prev_i = if lp.bounce_mode {
                    if lp.ascending {
                        lp.target_stop_idx.saturating_sub(1)
                    } else {
                        (lp.target_stop_idx + 1).min(n - 1)
                    }
                } else if lp.target_stop_idx == 0 {
                    n - 1
                } else {
                    lp.target_stop_idx - 1
                };
                let px = stop_x(prev_i);
                let tx = stop_x(lp.target_stop_idx);
                let mx = px + (tx - px) * lp.leg_progress_01.clamp(0.0, 1.0);
                let dot_col = if lp.dwell_remaining_s > 0.0 {
                    Color32::from_rgb(245, 158, 11)
                } else {
                    Color32::from_rgb(248, 250, 252)
                };
                painter.circle_filled(
                    Pos2::new(mx, cy),
                    5.5,
                    Color32::from_rgba_unmultiplied(16, 185, 129, 130),
                );
                painter.circle_filled(Pos2::new(mx, cy), 3.2, dot_col);
            }
        });
}
