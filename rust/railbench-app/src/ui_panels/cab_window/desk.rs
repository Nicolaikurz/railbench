use super::*;
use crate::vehicle_sim::WagonGroup;

pub(super) fn draw_cab_control_desk(
    vp_ctx: &egui::Context,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
    active_idx: Option<usize>,
    actions: &mut CabActions,
) {
    egui::SidePanel::right("cab_control_desk")
        .default_width(308.0)
        .width_range(268.0..=420.0)
        .resizable(!app.bars_locked)
        .frame(
            Frame::new()
                .fill(p.bg_sidebar)
                .inner_margin(Margin::same(10))
                .stroke(Stroke::new(1.0_f32, p.border_main)),
        )
        .show(vp_ctx, |ui| {
            // Segmented sidebar tab switcher: Drive | Automation
            let active_auto_cnt = app
                .vehicle_sim
                .vehicles
                .iter()
                .filter(|v| v.line_plan.as_ref().is_some_and(|lp| lp.active))
                .count();
            Frame::new()
                .fill(p.bg_card)
                .stroke(Stroke::new(1.0_f32, p.border_main))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::same(3))
                .show(ui, |ui| {
                    ui.columns(2, |cols| {
                        let drv_act = !app.cab_ui.show_automation_panel;
                        let auto_act = app.cab_ui.show_automation_panel;
                        let drv_lbl = if is_de { "Fahren" } else { "Drive" };
                        let auto_lbl = if active_auto_cnt > 0 {
                            if is_de {
                                format!("Automatik ({active_auto_cnt})")
                            } else {
                                format!("Automation ({active_auto_cnt})")
                            }
                        } else if is_de {
                            "Automatik".to_string()
                        } else {
                            "Automation".to_string()
                        };
                        if cols[0]
                            .add_sized(
                                [cols[0].available_width(), 24.0],
                                egui::Button::new(
                                    RichText::new(drv_lbl)
                                        .strong()
                                        .size(11.5)
                                        .color(if drv_act { Color32::WHITE } else { p.text_sub }),
                                )
                                .fill(if drv_act { p.primary_hover } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            app.cab_ui.show_automation_panel = false;
                            app.cab_ui.line_pick_stage = 0;
                        }
                        if cols[1]
                            .add_sized(
                                [cols[1].available_width(), 24.0],
                                egui::Button::new(
                                    RichText::new(auto_lbl)
                                        .strong()
                                        .size(11.5)
                                        .color(if auto_act { Color32::WHITE } else { p.text_sub }),
                                )
                                .fill(if auto_act { p.primary_hover } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            app.cab_ui.show_automation_panel = true;
                            if app.cab_ui.view_layout == 0 {
                                app.cab_ui.view_layout = 2;
                            }
                        }
                    });
                });
            ui.add_space(7.0);

            if app.cab_ui.show_automation_panel {
                super::line_plan_ui::draw_automation_tab_contents(ui, app, p);
                return;
            }

            let has_rail = app.layout.pieces.iter().any(|pc| {
                crate::vehicle_sim::VehicleSimState::piece_matches_domain(
                    &app.catalogs,
                    pc,
                    VehicleDomain::Rail,
                ) && pc.connectors.len() >= 2
            });
            let has_road = app.layout.pieces.iter().any(|pc| {
                crate::vehicle_sim::VehicleSimState::piece_matches_domain(
                    &app.catalogs,
                    pc,
                    VehicleDomain::Road,
                ) && pc.connectors.len() >= 2
            });

            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;

                // 1. Unified Fleet Switcher + "+ Spawn" Popover Bar
                draw_vehicle_selector_bar(ui, app, p, is_de, active_idx, has_rail, has_road, actions);

                // 2. Focused Active Vehicle Drive Card
                if let Some(idx) = active_idx.filter(|&i| i < app.vehicle_sim.vehicles.len()) {
                    draw_active_vehicle_card(ui, app, p, is_de, idx, actions);
                } else {
                    draw_desk_card(ui, p, |ui| {
                        ui.label(
                            RichText::new(if is_de {
                                "Kein Fahrzeug aktiv. Oben auf '+' klicken, um eine Lok oder ein Straßenfahrzeug zu platzieren."
                            } else {
                                "No active vehicle. Click '+' above to spawn a locomotive or road vehicle."
                            })
                            .size(11.0)
                            .color(p.text_muted),
                        );
                    });
                }

                // 3. Quick Turnouts Accordion — ONLY in Cab-only mode (Signal Box already has them in Split/Signal Box)
                if app.cab_ui.view_layout == 0 {
                    draw_cab_only_turnouts_card(ui, app, p, is_de, actions);
                }

                // 4. Contextual Uncoupler & Turntable / Transfer Table Cards (only shown if layout has them)
                super::viewport_and_controls::draw_uncoupler_controls(ui, app, p, is_de, actions);
                super::viewport_and_controls::draw_turntable_transfer_controls(ui, app, p, is_de);
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_vehicle_selector_bar(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
    active_idx: Option<usize>,
    has_rail: bool,
    has_road: bool,
    actions: &mut CabActions,
) {
    let scale_str = app.layout.scale.clone();
    let active_label = active_idx
        .and_then(|i| app.vehicle_sim.vehicles.get(i))
        .map(|v| {
            let kmh = v.scale_speed_kmh(&scale_str);
            if !v.kind.is_locomotive() && v.domain == VehicleDomain::Rail {
                format!("{} · {}", v.name, if is_de { "Abgest." } else { "Parked" })
            } else {
                format!("{} · {:.0} km/h", v.name, kmh)
            }
        })
        .unwrap_or_else(|| {
            if is_de {
                "Kein Fahrzeug".to_string()
            } else {
                "No Vehicle".to_string()
            }
        });

    ui.horizontal(|ui| {
        let combo_w = (ui.available_width() - 36.0).max(120.0);
        egui::ComboBox::from_id_salt("cab_fleet_selector_combo")
            .width(combo_w)
            .selected_text(RichText::new(active_label).strong().size(11.5).color(p.text_main))
            .show_ui(ui, |ui| {
                if app.vehicle_sim.vehicles.is_empty() {
                    ui.label(
                        RichText::new(if is_de { "Fuhrpark leer" } else { "Fleet is empty" })
                            .size(11.0)
                            .color(p.text_muted),
                    );
                } else {
                    for (i, v) in app.vehicle_sim.vehicles.iter().enumerate() {
                        let is_cur = active_idx == Some(i);
                        let kmh = v.scale_speed_kmh(&scale_str);
                        let lbl = if !v.kind.is_locomotive() && v.domain == VehicleDomain::Rail {
                            format!("{} ({})", v.name, if is_de { "Abgest." } else { "Parked" })
                        } else if v.blocked_ahead {
                            format!("{} ({})", v.name, if is_de { "Halt" } else { "Blocked" })
                        } else {
                            format!("{} · {:.0} km/h", v.name, kmh)
                        };
                        if ui.selectable_label(is_cur, lbl).clicked() {
                            app.vehicle_sim.selected_vehicle_id = Some(v.id.clone());
                            app.cab_ui.look_yaw = 0.0;
                            app.cab_ui.look_pitch = 0.0;
                        }
                    }
                }
            });

        // Compact "+ Spawn" popover button
        ui.menu_button(
            RichText::new("+").strong().size(13.5).color(p.primary),
            |ui| {
                ui.set_min_width(165.0);
                ui.label(
                    RichText::new(if is_de { "SCHIENE" } else { "RAIL" })
                        .strong()
                        .size(10.0)
                        .color(p.text_muted),
                );
                for &(kind, lbl_de, lbl_en) in &[
                    (VehicleKind::Br243, "E-Lok BR 243", "BR 243 Electric"),
                    (VehicleKind::Br96Mallet, "Dampflok BR 96", "BR 96 Mallet Steam"),
                    (VehicleKind::V60Diesel, "Diesellok V 60", "V 60 Diesel"),
                ] {
                    if ui
                        .add_enabled(has_rail, egui::Button::new(if is_de { lbl_de } else { lbl_en }))
                        .on_disabled_hover_text(if is_de {
                            "Zuerst mindestens ein Gleis platzieren."
                        } else {
                            "Place at least one rail track piece first."
                        })
                        .clicked()
                    {
                        actions.spawn = Some(kind);
                        ui.close_menu();
                    }
                }
                ui.separator();
                ui.label(
                    RichText::new(if is_de { "STRASSE" } else { "ROAD" })
                        .strong()
                        .size(10.0)
                        .color(p.text_muted),
                );
                for &(kind, lbl_de, lbl_en) in &[
                    (VehicleKind::Sedan, "PKW / Limousine", "Sedan"),
                    (VehicleKind::Truck, "Liefer-LKW", "Delivery Truck"),
                    (VehicleKind::Bus, "Stadtbus", "City Bus"),
                ] {
                    if ui
                        .add_enabled(has_road, egui::Button::new(if is_de { lbl_de } else { lbl_en }))
                        .on_disabled_hover_text(if is_de {
                            "Zuerst mindestens eine Straße platzieren."
                        } else {
                            "Place at least one street piece first."
                        })
                        .clicked()
                    {
                        actions.spawn = Some(kind);
                        ui.close_menu();
                    }
                }
            },
        )
        .response
        .on_hover_text(if is_de { "Fahrzeug hinzufügen" } else { "Spawn vehicle" });
    });
}

fn draw_active_vehicle_card(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
    idx: usize,
    actions: &mut CabActions,
) {
    let scale_str = app.layout.scale.clone();
    let sim_running = app.vehicle_sim.running;
    let has_nearby_couple = app
        .vehicle_sim
        .vehicles
        .get(idx)
        .filter(|v| v.kind.is_locomotive() && v.coupled_cars.len() < 8)
        .and_then(|v| app.vehicle_sim.find_nearby_coupleable_cut(&v.id, &app.layout))
        .is_some();

    let mut start_sim = false;
    let v = &mut app.vehicle_sim.vehicles[idx];
    let kmh = v.scale_speed_kmh(&scale_str);
    let tons = v.total_mass_tons();

    draw_desk_card(ui, p, |ui| {
        // Compact status + inline telemetry + 2D / Delete actions
        ui.horizontal(|ui| {
            let (st_lbl, st_col) = if !v.kind.is_locomotive() && v.domain == VehicleDomain::Rail {
                (if is_de { "ABGEST." } else { "PARKED" }, Color32::from_rgb(71, 85, 105))
            } else if v.stopped_at_signal {
                ("SIGNAL", Color32::from_rgb(220, 38, 38))
            } else if v.shuttle_wait_remaining_s > 0.0 {
                (if is_de { "PAUSE" } else { "DWELL" }, Color32::from_rgb(2, 132, 199))
            } else if v.blocked_ahead {
                (if is_de { "HALT" } else { "BLOCKED" }, Color32::from_rgb(217, 119, 6))
            } else if v.caution_speed_limit && sim_running {
                ("Hp2", Color32::from_rgb(217, 119, 6))
            } else if sim_running && kmh > 0.5 {
                (if is_de { "FAHRT" } else { "MOVING" }, Color32::from_rgb(22, 163, 74))
            } else {
                (if is_de { "STAND" } else { "STOP" }, Color32::from_rgb(100, 116, 139))
            };
            Frame::new()
                .fill(st_col)
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(5, 1))
                .show(ui, |ui| {
                    ui.label(RichText::new(st_lbl).strong().size(9.5).color(Color32::WHITE));
                });

            ui.label(
                RichText::new(format!("{kmh:.0} km/h"))
                    .strong()
                    .monospace()
                    .size(12.0)
                    .color(p.primary),
            );
            let grade_col = if v.grade_pct.abs() > 3.5 {
                p.text_danger
            } else if v.grade_pct.abs() > 1.5 {
                p.text_warning
            } else {
                p.text_muted
            };
            ui.label(
                RichText::new(format!("{:+.1}% · {tons:.0} t", v.grade_pct))
                    .monospace()
                    .size(10.5)
                    .color(grade_col),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button_sized(
                    ui,
                    Icon::Trash,
                    egui::vec2(22.0, 22.0),
                    false,
                    p.bg_sidebar,
                    Color32::from_rgb(220, 38, 38),
                    Color32::from_rgb(220, 38, 38),
                    p.text_sub,
                    if is_de { "Fahrzeug entfernen" } else { "Remove vehicle" },
                )
                .clicked()
                {
                    actions.remove_id = Some(v.id.clone());
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("2D").strong().size(10.5).color(p.text_main))
                            .fill(p.bg_sidebar)
                            .stroke(Stroke::new(1.0_f32, p.border_main))
                            .min_size(egui::vec2(26.0, 22.0))
                            .corner_radius(CornerRadius::same(5)),
                    )
                    .on_hover_text(if is_de { "In 2D-Ansicht fokussieren" } else { "Focus in 2D view" })
                    .clicked()
                {
                    actions.focus_pt = Some((v.world_x, v.world_y));
                }
            });
        });

        if !v.kind.is_locomotive() && v.domain == VehicleDomain::Rail {
            ui.label(
                RichText::new(if is_de {
                    format!(
                        "Abgestellte Wagengruppe ({} Wagen). Mit einer Lok heranfahren und 'Ankuppeln' (C) klicken.",
                        1 + v.coupled_cars.len()
                    )
                } else {
                    format!(
                        "Parked wagon cut ({} car(s)). Back a locomotive up to couple (C).",
                        1 + v.coupled_cars.len()
                    )
                })
                .size(11.0)
                .color(p.text_muted),
            );
            return;
        }

        // Throttle: full-width slider + right-aligned % and Stop button
        let mut stop_now = false;
        let throttle_resp = ui
            .vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if is_de { "FAHRREGLER" } else { "THROTTLE" })
                            .strong()
                            .size(10.0)
                            .color(p.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Stop")
                                        .strong()
                                        .size(10.0)
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(185, 28, 28))
                                .stroke(Stroke::NONE)
                                .min_size(egui::vec2(38.0, 20.0))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .on_hover_text(if is_de { "Sofort anhalten (Leertaste)" } else { "Stop vehicle (Space)" })
                            .clicked()
                        {
                            stop_now = true;
                        }
                        ui.label(
                            RichText::new(format!("{:.0}%", v.throttle * 100.0))
                                .strong()
                                .monospace()
                                .size(11.5)
                                .color(p.primary),
                        );
                    });
                });
                if stop_now {
                    v.throttle = 0.0;
                    v.velocity_mm_s = 0.0;
                    v.current_speed_mm_s = 0.0;
                }

                let slider_resp = crate::theme::railbench_slider(
                    ui,
                    &mut v.throttle,
                    0.0..=1.0,
                    Some(Color32::from_rgb(56, 189, 248)),
                    None,
                )
                .on_hover_text(if is_de {
                    "Ziehen oder Mausrad zum Regeln (Shift = fein)"
                } else {
                    "Drag or scroll wheel to adjust (Shift = fine)"
                });
                if slider_resp.changed() && v.throttle > 0.0 {
                    start_sim = true;
                }
            })
            .response;
        if let Some(new_thr) = crate::viewer3d::consume_throttle_wheel(ui, throttle_resp.rect, v.throttle) {
            if new_thr > v.throttle && new_thr > 0.0 {
                start_sim = true;
            }
            v.throttle = new_thr;
        }

        // Direction segmented toggle
        ui.columns(2, |cols| {
            let rev_active = v.reverse;
            let fwd_active = !v.reverse;
            if cols[0]
                .add_sized(
                    [cols[0].available_width(), 25.0],
                    egui::Button::new(
                        RichText::new(if is_de { "< Rückwärts" } else { "< Reverse" })
                            .strong()
                            .size(11.0)
                            .color(if rev_active { Color32::WHITE } else { p.text_main }),
                    )
                    .fill(if rev_active { p.primary_hover } else { p.bg_sidebar })
                    .stroke(Stroke::new(1.0_f32, if rev_active { p.primary } else { p.border_main }))
                    .corner_radius(CornerRadius::same(6)),
                )
                .on_hover_text(if is_de { "Fahrtrichtung umkehren (R)" } else { "Reverse direction (R)" })
                .clicked()
            {
                v.reverse = true;
            }
            if cols[1]
                .add_sized(
                    [cols[1].available_width(), 25.0],
                    egui::Button::new(
                        RichText::new(if is_de { "Vorwärts >" } else { "Forward >" })
                            .strong()
                            .size(11.0)
                            .color(if fwd_active { Color32::WHITE } else { p.text_main }),
                    )
                    .fill(if fwd_active { p.primary_hover } else { p.bg_sidebar })
                    .stroke(Stroke::new(1.0_f32, if fwd_active { p.primary } else { p.border_main }))
                    .corner_radius(CornerRadius::same(6)),
                )
                .on_hover_text(if is_de { "Vorwärts fahren (R)" } else { "Drive forward (R)" })
                .clicked()
            {
                v.reverse = false;
            }
        });

        // Compact Feature Pill Row: Lights | Panto/Steam | Shuttle
        let has_aux = matches!(v.kind, VehicleKind::Br243 | VehicleKind::Br96Mallet);
        let is_rail = v.domain == VehicleDomain::Rail;
        let col_cnt = 1 + usize::from(has_aux) + usize::from(is_rail);
        ui.columns(col_cnt, |cols| {
            let mut ci = 0;
            if cols[ci]
                .add_sized(
                    [cols[ci].available_width(), 23.0],
                    egui::Button::new(
                        RichText::new(if is_de { "Licht" } else { "Lights" })
                            .strong()
                            .size(10.5)
                            .color(if v.headlights { Color32::WHITE } else { p.text_main }),
                    )
                    .fill(if v.headlights { Color32::from_rgb(202, 138, 4) } else { p.bg_sidebar })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if v.headlights { Color32::from_rgb(234, 179, 8) } else { p.border_main },
                    ))
                    .corner_radius(CornerRadius::same(5)),
                )
                .on_hover_text(if is_de { "Spitzenlicht umschalten (L)" } else { "Toggle headlights (L)" })
                .clicked()
            {
                v.headlights = !v.headlights;
            }
            ci += 1;

            if has_aux {
                let (lbl, active) = match v.kind {
                    VehicleKind::Br243 => (if is_de { "Bügel" } else { "Panto" }, v.pantograph_up),
                    _ => (if is_de { "Dampf" } else { "Steam" }, v.steam_on),
                };
                if cols[ci]
                    .add_sized(
                        [cols[ci].available_width(), 23.0],
                        egui::Button::new(
                            RichText::new(lbl)
                                .strong()
                                .size(10.5)
                                .color(if active { Color32::WHITE } else { p.text_main }),
                        )
                        .fill(if active { p.primary_hover } else { p.bg_sidebar })
                        .stroke(Stroke::new(1.0_f32, if active { p.primary } else { p.border_main }))
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .clicked()
                {
                    if v.kind == VehicleKind::Br243 {
                        v.pantograph_up = !v.pantograph_up;
                    } else {
                        v.steam_on = !v.steam_on;
                    }
                }
                ci += 1;
            }

            if is_rail {
                let sh_act = v.shuttle_enabled;
                if cols[ci]
                    .add_sized(
                        [cols[ci].available_width(), 23.0],
                        egui::Button::new(
                            RichText::new(if is_de { "Pendel" } else { "Shuttle" })
                                .strong()
                                .size(10.5)
                                .color(if sh_act { Color32::WHITE } else { p.text_main }),
                        )
                        .fill(if sh_act { Color32::from_rgb(16, 185, 129) } else { p.bg_sidebar })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if sh_act { Color32::from_rgb(52, 211, 153) } else { p.border_main },
                        ))
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .on_hover_text(if is_de {
                        "Pendelzug-Automatik: wendet selbstständig am Gleisende"
                    } else {
                        "Automatic shuttle mode: dwells & reverses at track ends"
                    })
                    .clicked()
                {
                    v.shuttle_enabled = !v.shuttle_enabled;
                    v.shuttle_wait_remaining_s = 0.0;
                    if v.shuttle_enabled {
                        if v.throttle < 0.05 {
                            v.throttle = v.shuttle_cruise_throttle.max(0.45);
                        }
                        v.shuttle_cruise_throttle = v.throttle;
                        start_sim = true;
                    }
                }
            }
        });

        // Show Dwell input ONLY when Shuttle is enabled
        if is_rail && v.shuttle_enabled {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if is_de { "Wendepause:" } else { "Shuttle Dwell:" })
                        .size(10.5)
                        .color(p.text_muted),
                );
                ui.add_sized(
                    [54.0, 20.0],
                    egui::DragValue::new(&mut v.shuttle_dwell_s)
                        .range(1.0..=30.0)
                        .speed(0.2)
                        .suffix(" s"),
                );
                if v.shuttle_wait_remaining_s > 0.0 {
                    ui.label(
                        RichText::new(format!("{:.1} s", v.shuttle_wait_remaining_s))
                            .strong()
                            .monospace()
                            .size(10.5)
                            .color(p.primary),
                    );
                }
            });
        }

        // Compact Wagons section (only expands details when wagons exist or nearby cut can couple)
        if v.kind.is_locomotive() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} ({})",
                        if is_de { "WAGEN" } else { "WAGONS" },
                        v.coupled_cars.len()
                    ))
                    .strong()
                    .size(10.0)
                    .color(p.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (is_freight, label) in [
                        (true, if is_de { "+ Güter ⏷" } else { "+ Freight ⏷" }),
                        (false, if is_de { "+ Person ⏷" } else { "+ Coach ⏷" }),
                    ] {
                        ui.menu_button(RichText::new(label).size(11.0), |ui| {
                            ui.set_min_width(230.0);
                            let std_kind =
                                if is_freight { VehicleKind::FreightCar } else { VehicleKind::PassengerCoach };
                            let mut choices = vec![std_kind];
                            for g in WagonGroup::ALL {
                                choices.push(if is_freight { g.freight_kind() } else { g.passenger_kind() });
                            }
                            for wk in choices {
                                let def = wk.def();
                                let name = if is_de { def.name_de } else { def.name_en };
                                let resp = ui.button(name).on_hover_text(match wk.wagon_group() {
                                    Some(g) => {
                                        if is_de {
                                            format!(
                                                "NEM 103 Wagengruppe {}: Kasten ≤ {:.1} m, Drehzapfenabstand ≤ {:.1} m\nH0: {:.0} mm über Puffer, Drehzapfen {:.1} mm",
                                                g.letter(),
                                                g.max_body_length_m(),
                                                g.max_pivot_distance_m(),
                                                def.length_h0_mm,
                                                def.bogie_half_span_h0_mm * 2.0
                                            )
                                        } else {
                                            format!(
                                                "NEM 103 car group {}: body ≤ {:.1} m, bogie pivots ≤ {:.1} m\nH0: {:.0} mm over buffers, pivots {:.1} mm",
                                                g.letter(),
                                                g.max_body_length_m(),
                                                g.max_pivot_distance_m(),
                                                def.length_h0_mm,
                                                def.bogie_half_span_h0_mm * 2.0
                                            )
                                        }
                                    }
                                    None => {
                                        if is_de {
                                            format!("Standardwagen: {:.0} mm über Puffer", def.length_h0_mm)
                                        } else {
                                            format!("Standard car: {:.0} mm over buffers", def.length_h0_mm)
                                        }
                                    }
                                });
                                if resp.clicked() {
                                    actions.add_wagon = Some((v.id.clone(), wk));
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                });
            });

            if !v.coupled_cars.is_empty() || has_nearby_couple {
                if !v.coupled_cars.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                        for (ci, wk) in v.coupled_cars.iter().enumerate() {
                            let short = wk.short_label(is_de);
                            let chip_resp = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!("#{} {} ×", ci + 1, short))
                                            .strong()
                                            .size(10.0)
                                            .color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(109, 40, 217))
                                    .stroke(Stroke::NONE)
                                    .min_size(egui::vec2(0.0, 21.0))
                                    .corner_radius(CornerRadius::same(5)),
                                )
                                .on_hover_text(if is_de {
                                    "Linksklick: Ab dieser Stelle abkuppeln\nRechtsklick: Diesen Wagen löschen"
                                } else {
                                    "Left-click: Disconnect from this coupler\nRight-click: Delete this wagon"
                                });
                            if chip_resp.secondary_clicked() {
                                actions.remove_wagon_at = Some((v.id.clone(), ci));
                            } else if chip_resp.clicked() {
                                actions.uncouple_at = Some((v.id.clone(), ci));
                            }
                        }
                    });
                }

                ui.horizontal(|ui| {
                    if !v.coupled_cars.is_empty()
                        && ui
                            .small_button(if is_de { "Letzten abk." } else { "Uncouple" })
                            .on_hover_text(if is_de { "Letzten Wagen abkuppeln (U)" } else { "Disconnect last wagon (U)" })
                            .clicked()
                    {
                        actions.uncouple_at = Some((v.id.clone(), v.coupled_cars.len() - 1));
                    }
                    if v.coupled_cars.len() >= 2
                        && ui
                            .small_button(if is_de { "Alle abk." } else { "All" })
                            .on_hover_text(if is_de { "Alle abkuppeln (Shift+U)" } else { "Disconnect all (Shift+U)" })
                            .clicked()
                    {
                        actions.uncouple_at = Some((v.id.clone(), 0));
                    }
                    if !v.coupled_cars.is_empty()
                        && ui
                            .small_button(
                                RichText::new(if is_de { "Letzten lösch." } else { "Delete last" })
                                    .color(p.text_danger),
                            )
                            .on_hover_text(if is_de {
                                "Letzten Wagen komplett entfernen (ohne Abkuppeln)"
                            } else {
                                "Delete the last wagon from the train (without leaving it on the track)"
                            })
                            .clicked()
                    {
                        actions.remove_last_wagon_id = Some(v.id.clone());
                    }
                    if has_nearby_couple
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if is_de { "Ankuppeln" } else { "Couple" })
                                        .strong()
                                        .size(10.5)
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(22, 163, 74))
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .on_hover_text(if is_de { "Wagen ankuppeln (C)" } else { "Couple nearby wagons (C)" })
                            .clicked()
                    {
                        actions.couple_nearby_id = Some(v.id.clone());
                    }
                });
            }
        }
    });

    if start_sim {
        app.vehicle_sim.running = true;
    }
}

fn draw_cab_only_turnouts_card(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
    actions: &mut CabActions,
) {
    let turnouts: Vec<(String, String, usize, bool)> = app
        .layout
        .pieces
        .iter()
        .filter_map(|pc| {
            let e = crate::catalog::find_entry(&app.catalogs, &pc.catalog_id)?;
            if crate::is_turnout_kind(&e.kind) && pc.connectors.len() >= 3 {
                Some((
                    pc.id.clone(),
                    pc.catalog_id.clone(),
                    crate::turnout_state_count(&e.kind, pc.connectors.len()),
                    e.kind == "double-slip",
                ))
            } else {
                None
            }
        })
        .collect();
    if turnouts.is_empty() {
        return;
    }

    draw_desk_card(ui, p, |ui| {
        egui::CollapsingHeader::new(
            RichText::new(if is_de {
                format!("WEICHEN ({})", turnouts.len())
            } else {
                format!("TURNOUTS ({})", turnouts.len())
            })
            .strong()
            .size(10.5)
            .color(p.text_muted),
        )
        .id_salt("cab_only_turnouts_accordion")
        .default_open(false)
        .show(ui, |ui| {
            if !app.vehicle_sim.turnout_states.is_empty()
                && ui.small_button(if is_de { "Alle gerade" } else { "All Straight" }).clicked()
            {
                app.vehicle_sim.turnout_states.clear();
            }
            for row in turnouts.iter().take(18).collect::<Vec<_>>().chunks(3) {
                ui.columns(3, |cols| {
                    for (ci, (tid, cid, br_cnt, is_dkw)) in row.iter().enumerate() {
                        let st = app.vehicle_sim.turnout_states.get(tid).copied().unwrap_or(0) % (*br_cnt).max(2);
                        let lbl = if *is_dkw {
                            if st == 0 { format!("{cid} X") } else { format!("{cid} )(") }
                        } else if st == 0 {
                            format!("{cid} |")
                        } else if *br_cnt >= 3 && st == 1 {
                            format!("{cid} /L")
                        } else if *br_cnt >= 3 && st == 2 {
                            format!("{cid} \\R")
                        } else {
                            format!("{cid} /{st}")
                        };
                        let (fill, stroke_col, txt_col) = if st != 0 {
                            (Color32::from_rgb(217, 119, 6), Color32::from_rgb(245, 158, 11), Color32::WHITE)
                        } else if app.dark_mode {
                            (Color32::from_rgb(12, 74, 110), p.primary, Color32::WHITE)
                        } else {
                            (p.bg_sidebar, p.primary, p.text_main)
                        };
                        let btn = egui::Button::new(RichText::new(lbl).strong().size(10.5).color(txt_col))
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, stroke_col))
                            .corner_radius(CornerRadius::same(5));
                        if cols[ci].add_sized([cols[ci].available_width(), 24.0], btn).clicked() {
                            actions.toggle_turnout = Some((tid.clone(), *br_cnt));
                        }
                    }
                });
            }
        });
    });
}

pub(super) fn draw_desk_card(
    ui: &mut egui::Ui,
    p: crate::theme::RailbenchPalette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(9))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}
