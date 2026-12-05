use super::panel_widgets::{draw_brush_glyph, draw_segmented_3, draw_stamp_preview};
use super::*;
use eframe::egui::{CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind};

pub(super) fn draw_terrain_tab(ui: &mut egui::Ui, app: &mut RailbenchApp) {
    let p = palette(app.dark_mode);
    let is_de = app.lang == Lang::De;

    let subpage_id = egui::Id::new("terrain_tab_subpage");
    let mut subpage: u8 = ui.ctx().data(|d| d.get_temp(subpage_id).unwrap_or(0));

    draw_segmented_3(
        ui,
        p,
        &mut subpage,
        if is_de {
            ["Formen", "Stempel", "Tunnel"]
        } else {
            ["Sculpt", "Stamps", "Tunnels"]
        },
    );
    ui.ctx().data_mut(|d| d.insert_temp(subpage_id, subpage));
    ui.add_space(6.0);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        match subpage {
            0 => draw_terrain_sculpt_page(ui, app, p, is_de),
            1 => draw_terrain_stamps_page(ui, app, p, is_de),
            _ => draw_terrain_tunnels_inspector_page(ui, app, p, is_de),
        }
    });
}

fn draw_terrain_sculpt_page(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
) {
    let (_active_lid, active_y0, active_editable, active_name) =
        terrain_tools::active_layer_info(&app.layout);

    // Compact active layer + 3D sculpt action header
    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(
            if app.terrain_brush.active { 1.4_f32 } else { 1.0_f32 },
            if app.terrain_brush.active {
                Color32::from_rgb(34, 197, 94)
            } else {
                p.border_main
            },
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{active_name} ({active_y0:.0} mm)"))
                        .size(10.5)
                        .strong()
                        .color(if active_editable { p.primary } else { p.text_warning }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.terrain_brush.active
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if is_de { "Beenden" } else { "Stop" })
                                        .size(10.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(185, 28, 28))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                    {
                        app.terrain_brush.set_active(false, None, None);
                    }
                    let sculpt_3d_active =
                        app.is_3d_mode && app.terrain_brush.active && app.terrain_brush.is_heightfield_mode();
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_de { "3D Formen" } else { "Sculpt 3D" })
                                    .size(10.5)
                                    .strong()
                                    .color(if sculpt_3d_active { Color32::WHITE } else { p.text_main }),
                            )
                            .fill(if sculpt_3d_active {
                                Color32::from_rgb(2, 132, 199)
                            } else {
                                p.bg_input
                            })
                            .stroke(Stroke::new(1.0, p.border_main))
                            .corner_radius(CornerRadius::same(5)),
                        )
                        .on_hover_text(if is_de {
                            "Direkt in der 3D-Ansicht modellieren (Shift: Glätten, Alt: Invertieren)"
                        } else {
                            "Switch to 3D viewport and sculpt heightfield live"
                        })
                        .clicked()
                    {
                        app.is_3d_mode = true;
                        app.measure_mode = false;
                        app.sketcher.stop();
                        if !app.terrain_brush.active || !app.terrain_brush.is_heightfield_mode() {
                            app.terrain_brush.set_active(true, Some(TerrainBrushMode::SculptRaise), None);
                        }
                    }
                });
            });

            if !active_editable {
                ui.add_space(3.0);
                ui.label(
                    RichText::new(if is_de {
                        "Aktive Ebene ist gesperrt oder ausgeblendet."
                    } else {
                        "Active layer is locked or hidden."
                    })
                    .size(10.0)
                    .color(p.text_warning),
                );
            }

            ui.add_space(8.0);

            // Uniform 2-column Brush Tool Grid
            let tools: &[(TerrainBrushMode, &str, &str, &str, Color32)] = &[
                (
                    TerrainBrushMode::SculptRaise,
                    if is_de { "Berg +" } else { "Raise" },
                    if is_de { "Gelände organisch anheben (Alt: Absenken)" } else { "Raise terrain organically (Alt: Lower)" },
                    "raise",
                    Color32::from_rgb(22, 163, 74),
                ),
                (
                    TerrainBrushMode::SculptLower,
                    if is_de { "Tal -" } else { "Lower" },
                    if is_de { "Täler und Flussbetten absenken" } else { "Carve valleys and basins downward" },
                    "lower",
                    Color32::from_rgb(234, 88, 12),
                ),
                (
                    TerrainBrushMode::SculptSmooth,
                    if is_de { "Glätten" } else { "Smooth" },
                    if is_de { "Hänge weich überblenden" } else { "Soften slopes and ridges" },
                    "smooth",
                    Color32::from_rgb(14, 116, 144),
                ),
                (
                    TerrainBrushMode::SculptFlatten,
                    "Plateau",
                    if is_de { "Auf geklickte Höhe einebnen" } else { "Flatten terrain to clicked height" },
                    "flatten",
                    Color32::from_rgb(202, 138, 4),
                ),
                (
                    TerrainBrushMode::SculptGrade,
                    if is_de { "Bahndamm" } else { "Grade Track" },
                    if is_de { "Gelände bis unter erhöhte Gleise anheben" } else { "Build embankment up to elevated tracks" },
                    "grade",
                    Color32::from_rgb(126, 34, 206),
                ),
                (
                    TerrainBrushMode::SculptBiome,
                    if is_de { "Biom malen" } else { "Paint Biome" },
                    if is_de { "Gras, Wald, Fels, Schnee, Sand, Erde oder Wasser malen" } else { "Paint grass, forest, rock, snow, sand, dirt, or water" },
                    "biome",
                    Color32::from_rgb(13, 148, 136),
                ),
                (
                    TerrainBrushMode::SculptReset,
                    if is_de { "Radieren" } else { "Reset" },
                    if is_de { "Gelände lokal auf Holzplatte zurücksetzen" } else { "Reset terrain back to bare baseboard" },
                    "reset",
                    Color32::from_rgb(185, 28, 28),
                ),
            ];

            let cur_active = app.terrain_brush.active;
            let cur_mode = app.terrain_brush.mode;
            let gap = 5.0;
            let tile_w = ((ui.available_width() - gap) / 2.0).max(96.0);
            let tile_h = 30.0;

            for pair in tools.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &(mode, lbl, tip, _key, accent) in pair {
                        let active = cur_active
                            && (cur_mode == mode
                                || (mode == TerrainBrushMode::SculptReset
                                    && cur_mode == TerrainBrushMode::Erase));
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(tile_w, tile_h), Sense::click());
                        let fill = if active {
                            accent
                        } else if resp.hovered() {
                            p.bg_card_hover
                        } else {
                            p.bg_sidebar
                        };
                        let stroke_col = if active {
                            accent
                        } else if resp.hovered() {
                            p.primary
                        } else {
                            p.border_main
                        };
                        ui.painter().rect(
                            rect,
                            CornerRadius::same(6),
                            fill,
                            Stroke::new(1.0, stroke_col),
                            StrokeKind::Inside,
                        );
                        let fg = if active { Color32::WHITE } else { p.text_main };
                        let glyph_rect = Rect::from_min_size(
                            Pos2::new(rect.min.x + 7.0, rect.center().y - 8.0),
                            egui::vec2(16.0, 16.0),
                        );
                        draw_brush_glyph(
                            ui.painter(),
                            glyph_rect,
                            mode,
                            if active { Color32::WHITE } else { accent },
                        );
                        ui.painter().text(
                            Pos2::new(glyph_rect.max.x + 6.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            lbl,
                            egui::FontId::proportional(11.5),
                            fg,
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.on_hover_text(tip).clicked() {
                            let target = app.active_terrain_id.clone();
                            app.terrain_brush.toggle(mode, target);
                            if app.terrain_brush.active {
                                app.measure_mode = false;
                                app.sketcher.stop();
                            }
                        }
                    }
                });
                ui.add_space(4.0);
            }

            if app.terrain_brush.active {
                let hint = match app.terrain_brush.mode {
                    TerrainBrushMode::SculptFlatten => {
                        if is_de {
                            "Startpunkt setzt Zielhöhe · Shift: Glätten · Rechtsklick: Orbit/Ende."
                        } else {
                            "Click sets plateau height · Shift: Smooth · Right-drag: Orbit."
                        }
                    }
                    TerrainBrushMode::SculptGrade => {
                        if is_de {
                            "Über erhöhte Gleise ziehen für einen natürlichen Bahndamm."
                        } else {
                            "Stroke along elevated tracks to raise a smooth embankment."
                        }
                    }
                    TerrainBrushMode::SculptBiome => {
                        if is_de {
                            "Unten ein Biom wählen und malen (Wasser gräbt Becken)."
                        } else {
                            "Pick a biome swatch below and paint (Water carves a basin)."
                        }
                    }
                    _ => {
                        if is_de {
                            "Ziehen zum Formen · Shift: Glätten · Alt: Invertieren · Shift/Ctrl+Rad."
                        } else {
                            "Drag to sculpt · Shift: Smooth · Alt: Invert · Shift/Ctrl+Wheel."
                        }
                    }
                };
                ui.label(RichText::new(hint).size(10.0).color(p.text_success));
            }
        });

    ui.add_space(8.0);

    // Brush Parameters Card (clean sliders + contextual biome swatches)
    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if is_de { "PINSEL-EINSTELLUNGEN" } else { "BRUSH SETTINGS" })
                    .strong()
                    .size(10.5)
                    .color(p.text_muted),
            );
            ui.add_space(5.0);

            // Radius slider
            ui.horizontal(|ui| {
                ui.label(RichText::new("Radius").size(11.0).color(p.text_sub));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.0} mm", app.terrain_brush.radius))
                            .strong()
                            .size(11.0)
                            .color(p.text_main),
                    );
                });
            });
            crate::theme::railbench_slider_f64(
                ui,
                &mut app.terrain_brush.radius,
                40.0..=600.0,
                None,
                None,
            );
            ui.add_space(3.0);

            // Strength slider
            let mut pct = (app.terrain_brush.strength * 100.0).round();
            ui.horizontal(|ui| {
                ui.label(RichText::new(if is_de { "Stärke" } else { "Strength" }).size(11.0).color(p.text_sub));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{pct:.0}%")).strong().size(11.0).color(p.text_main));
                });
            });
            if crate::theme::railbench_slider(ui, &mut pct, 10.0..=100.0, None, None).changed() {
                app.terrain_brush.strength = (pct / 100.0).clamp(0.10, 1.0);
            }

            // Contextual Max Height slider (only relevant when raising/lowering/grading)
            let show_height = !app.terrain_brush.active
                || matches!(
                    app.terrain_brush.mode,
                    TerrainBrushMode::SculptRaise
                        | TerrainBrushMode::SculptLower
                        | TerrainBrushMode::SculptGrade
                );
            if show_height {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if is_de { "Max. Höhe" } else { "Max Height" }).size(11.0).color(p.text_sub));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:.0} mm", app.terrain_brush.height))
                                .strong()
                                .size(11.0)
                                .color(p.text_main),
                        );
                    });
                });
                crate::theme::railbench_slider_f64(
                    ui,
                    &mut app.terrain_brush.height,
                    40.0..=560.0,
                    None,
                    None,
                );
            }

            // Clickable 8-color Biome Swatches (always shown in Biome mode, or compactly below)
            let biome_swatches: &[(u8, &str, Color32)] = &[
                (0, if is_de { "Auto (Höhe & Neigung)" } else { "Auto (Elevation & Slope)" }, Color32::from_rgb(100, 116, 139)),
                (1, if is_de { "Gras / Wiese" } else { "Grass / Meadow" }, Color32::from_rgb(34, 197, 94)),
                (2, if is_de { "Wald / Tannen" } else { "Forest" }, Color32::from_rgb(21, 128, 61)),
                (3, if is_de { "Fels / Granit" } else { "Rock / Cliff" }, Color32::from_rgb(120, 113, 108)),
                (4, if is_de { "Schnee / Gipfel" } else { "Snow" }, Color32::from_rgb(241, 245, 249)),
                (5, "Sand", Color32::from_rgb(234, 179, 8)),
                (6, if is_de { "Erde" } else { "Dirt" }, Color32::from_rgb(146, 64, 14)),
                (7, if is_de { "Wasser" } else { "Water" }, Color32::from_rgb(14, 165, 233)),
            ];
            let cur_biome_lbl = biome_swatches
                .iter()
                .find(|(b, _, _)| *b == app.terrain_brush.biome)
                .map(|(_, l, _)| *l)
                .unwrap_or("Auto");

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(if is_de { "Biom:" } else { "Biome:" }).size(11.0).color(p.text_sub));
                ui.label(RichText::new(cur_biome_lbl).strong().size(10.5).color(p.text_main));
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                for &(b, lbl, col) in biome_swatches {
                    let sel = app.terrain_brush.biome == b;
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 22.0), Sense::click());
                    ui.painter().rect_filled(rect, CornerRadius::same(5), col);
                    if b == 0 {
                        // Diagonal split badge for Auto
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "A",
                            egui::FontId::proportional(11.0),
                            Color32::WHITE,
                        );
                    }
                    let stroke = if sel {
                        Stroke::new(2.2, p.primary)
                    } else {
                        Stroke::new(1.0, p.border_main)
                    };
                    ui.painter().rect_stroke(rect, CornerRadius::same(5), stroke, StrokeKind::Inside);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.on_hover_text(lbl).clicked() {
                        app.terrain_brush.biome = b;
                    }
                }
            });

            ui.add_space(6.0);
            ui.checkbox(
                &mut app.terrain_brush.auto_tunnel,
                if is_de {
                    "Gleise & Straßen automatisch tunneln"
                } else {
                    "Auto-tunnel intersecting tracks & roads"
                },
            );
        });

    ui.add_space(8.0);

    // Quick Heightfield Utilities
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(if is_de { "Platte begrünen" } else { "Fill Board Grass" })
            .clicked()
        {
            app.push_undo();
            if terrain_tools::fill_heightfield_biome(&mut app.layout, railbench_core::terrain::BIOME_GRASS) {
                app.mark_layout_dirty();
            }
        }
        if terrain_tools::active_layer_heightfield(&app.layout).is_some() {
            if ui.button(if is_de { "Alles glätten" } else { "Smooth All" }).clicked() {
                app.push_undo();
                if terrain_tools::smooth_entire_heightfield(&mut app.layout) {
                    app.mark_layout_dirty();
                }
            }
            if ui.button(if is_de { "Höhenfeld leeren" } else { "Clear Field" }).clicked() {
                app.push_undo();
                if terrain_tools::clear_heightfield(&mut app.layout) {
                    app.mark_layout_dirty();
                }
            }
        }
    });
}

fn draw_terrain_stamps_page(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
) {
    ui.label(
        RichText::new(if is_de { "BERG-VORLAGEN (HÖHENFELD)" } else { "MOUNTAIN PRESETS (HEIGHTFIELD)" })
            .strong()
            .size(10.5)
            .color(p.text_muted),
    );
    ui.add_space(4.0);

    let max_h = app.terrain_brush.height as f32;
    for (preset, name_de, name_en, desc_de, desc_en) in [
        ("single", "Alpenberg", "Mountain Peak", "Einzelner Gipfel im Zentrum", "Single peak in center"),
        ("corner", "Eck-Massiv", "Corner Massif", "Bergmassiv für die Anlagenecke", "Corner mountain massif"),
        ("ridge", "Kulissen-Kette", "Backdrop Ridge", "Gebirgskette am hinteren Rand", "Mountain ridge along back edge"),
    ] {
        let name = if is_de { name_de } else { name_en };
        let desc = if is_de { desc_de } else { desc_en };
        let resp = Frame::new()
            .fill(p.bg_card)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(8, 6))
            .stroke(Stroke::new(1.0_f32, p.border_main))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (thumb, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::hover());
                    draw_stamp_preview(ui.painter(), thumb, preset, p.bg_input, p.border_main);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(name).strong().size(12.0).color(p.text_main));
                        ui.label(RichText::new(desc).size(10.0).color(p.text_muted));
                    });
                });
            })
            .response
            .interact(Sense::click());
        if resp.hovered() {
            ui.painter().rect_stroke(resp.rect, CornerRadius::same(8), Stroke::new(1.2, p.primary), StrokeKind::Inside);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            app.push_undo();
            if terrain_tools::stamp_preset_into_heightfield(&mut app.layout, preset, max_h) {
                if app.terrain_brush.auto_tunnel {
                    terrain_tools::apply_auto_tunnel_for_heightfield(&mut app.layout);
                }
                app.mark_layout_dirty();
            }
        }
        ui.add_space(4.0);
    }

    ui.add_space(6.0);
    ui.label(
        RichText::new(if is_de { "WASSER & LANDSCHAFT" } else { "WATER & LANDSCAPE" })
            .strong()
            .size(10.5)
            .color(p.text_muted),
    );
    ui.add_space(4.0);

    let stamps: &[(&str, &str, &str, &str, f64, f64, f64)] = &[
        ("hill", "meadow", "Wiese", "Meadow", 560.0, 420.0, 22.0),
        ("water", "lake", "See", "Alpine Lake", 480.0, 360.0, 6.0),
        ("water", "river", "Fluss", "River", 680.0, 180.0, 6.0),
        ("sand", "sand", "Sandstrand", "Sand Beach", 460.0, 320.0, 12.0),
        ("dirt", "dirt", "Erde / Hügel", "Dirt Mound", 460.0, 320.0, 14.0),
    ];

    let gap = 6.0;
    let card_w = ((ui.available_width() - gap) / 2.0).max(100.0);
    for pair in stamps.chunks(2) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &(gtype, prev_key, name_de, name_en, w, d, h) in pair {
                let name = if is_de { name_de } else { name_en };
                let resp = Frame::new()
                    .fill(p.bg_card)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(7))
                    .stroke(Stroke::new(1.0_f32, p.border_main))
                    .show(ui, |ui| {
                        ui.set_width(card_w - 16.0);
                        ui.horizontal(|ui| {
                            let (thumb, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::hover());
                            draw_stamp_preview(ui.painter(), thumb, prev_key, p.bg_input, p.border_main);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(RichText::new(name).strong().size(11.5).color(p.text_main));
                                ui.label(
                                    RichText::new(format!("{w:.0}×{d:.0}"))
                                        .size(9.5)
                                        .color(p.text_muted),
                                );
                            });
                        });
                    })
                    .response
                    .interact(Sense::click());
                if resp.hovered() {
                    ui.painter().rect_stroke(resp.rect, CornerRadius::same(8), Stroke::new(1.2, p.primary), StrokeKind::Inside);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    app.place_ground_terrain(gtype, name, w, d, h);
                }
            }
        });
        ui.add_space(5.0);
    }
}

fn draw_terrain_tunnels_inspector_page(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
) {
    let style_label = |st: &str| -> &'static str {
        match (st, is_de) {
            ("rocky", true) => "Felsmassiv",
            ("rocky", false) => "Rocky Massif",
            ("forest", true) => "Waldgebirge",
            ("forest", false) => "Forested Ridge",
            ("meadow", true) => "Gras-Hügel",
            ("meadow", false) => "Meadow Hill",
            (_, true) => "Alpen (Schnee & Fels)",
            (_, false) => "Alpine (Snow & Rock)",
        }
    };
    let ground_label = |gt: &str| -> &'static str {
        match (gt, is_de) {
            ("water", true) => "Wasser",
            ("water", false) => "Water",
            ("sand", _) => "Sand",
            ("dirt", true) => "Erde",
            ("dirt", false) => "Dirt",
            (_, true) => "Hügel (Gras)",
            (_, false) => "Hill (Grass)",
        }
    };

    // Track & Road Tunnels Card
    let tunneled_cnt = app
        .layout
        .pieces
        .iter()
        .filter(|pc| pc.has_tunnel == Some(true))
        .count();
    let sel_track_cnt = app
        .layout
        .pieces
        .iter()
        .filter(|pc| app.selected.contains(&pc.id))
        .count();

    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if is_de {
                    format!("Gleis- & Straßen-Tunnel ({tunneled_cnt} aktiv)")
                } else {
                    format!("Track & Street Tunnels ({tunneled_cnt} active)")
                })
                .strong()
                .size(11.5)
                .color(p.text_main),
            );
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        sel_track_cnt > 0,
                        egui::Button::new(if is_de {
                            format!("Auswahl als Tunnel ({sel_track_cnt}) [T]")
                        } else {
                            format!("Toggle Selection ({sel_track_cnt}) [T]")
                        }),
                    )
                    .clicked()
                {
                    app.toggle_selected_tunnel();
                }
                if ui
                    .button(if is_de { "Auto-Tunnel (Berge)" } else { "Auto-Tunnel (Mountains)" })
                    .clicked()
                {
                    app.auto_tunnel_all_mountains();
                }
                if tunneled_cnt > 0 && ui.button(if is_de { "Alle lösen" } else { "Clear All" }).clicked() {
                    app.clear_all_tunnels();
                }
            });
        });

    ui.add_space(10.0);

    // Terrain Items Inspector
    let terrain_items: Vec<(String, String, bool)> = app
        .layout
        .models
        .as_ref()
        .map(|ms| {
            ms.iter()
                .filter(|m| matches!(m.builtin_id.as_deref(), Some("mountain") | Some("ground-terrain")))
                .map(|m| {
                    (
                        m.id.clone(),
                        m.name.clone(),
                        m.builtin_id.as_deref() == Some("ground-terrain"),
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    if terrain_items.is_empty() {
        Frame::new()
            .fill(p.bg_card)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .stroke(Stroke::new(1.0_f32, p.border_main))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(if is_de {
                        "Keine separaten Gelände-Objekte platziert. Nutze den Stempel-Tab für Seen, Flüsse oder Wiesen."
                    } else {
                        "No separate landscape objects placed yet. Use the Stamps tab to add lakes, rivers, or meadows."
                    })
                    .size(10.5)
                    .color(p.text_muted),
                );
            });
        return;
    }

    if let Some((sel_tid, _, _)) = terrain_items.iter().find(|(id, _, _)| app.selected.contains(id)) {
        app.active_terrain_id = Some(sel_tid.clone());
    }
    let cur_id = app
        .active_terrain_id
        .clone()
        .filter(|aid| terrain_items.iter().any(|(id, _, _)| id == aid))
        .unwrap_or_else(|| terrain_items.last().unwrap().0.clone());
    app.active_terrain_id = Some(cur_id.clone());

    ui.label(
        RichText::new(if is_de {
            format!("GELÄNDE-INSPEKTOR ({})", terrain_items.len())
        } else {
            format!("TERRAIN INSPECTOR ({})", terrain_items.len())
        })
        .strong()
        .size(10.5)
        .color(p.text_muted),
    );
    ui.add_space(4.0);

    let mut item_changed = false;
    let mut req_center = false;
    let mut req_delete = false;
    let mut req_smooth = false;
    let mut req_autotunnel = false;
    let mut cur_snapshot_mtn: Option<railbench_core::types::Model3D> = None;

    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if terrain_items.len() > 1 {
                let cur_lbl = terrain_items
                    .iter()
                    .find(|(id, _, _)| id == &cur_id)
                    .map(|(_, nm, _)| nm.as_str())
                    .unwrap_or("Terrain");
                ui.horizontal(|ui| {
                    ui.label(if is_de { "Objekt:" } else { "Item:" });
                    egui::ComboBox::from_id_salt("terrain_inspector_sel")
                        .width(ui.available_width())
                        .selected_text(cur_lbl)
                        .show_ui(ui, |ui| {
                            for (tid, tnm, is_gt) in &terrain_items {
                                let disp = format!("{} {tnm}", if *is_gt { "[G]" } else { "[M]" });
                                if ui.selectable_label(*tid == cur_id, disp).clicked() {
                                    app.active_terrain_id = Some(tid.clone());
                                    app.selected.clear();
                                    app.selected.insert(tid.clone());
                                }
                            }
                        });
                });
            }

            if let Some(models) = &mut app.layout.models {
                if let Some(item) = models.iter_mut().find(|m| m.id == cur_id) {
                    let is_gt = item.builtin_id.as_deref() == Some("ground-terrain");
                    if is_gt {
                        let cur_gt = item.ground_terrain_type.clone().unwrap_or_else(|| "hill".into());
                        ui.horizontal(|ui| {
                            ui.label(if is_de { "Typ:" } else { "Type:" });
                            egui::ComboBox::from_id_salt("insp_ground_type")
                                .width(ui.available_width())
                                .selected_text(ground_label(&cur_gt))
                                .show_ui(ui, |ui| {
                                    for gt in ["hill", "water", "sand", "dirt"] {
                                        if ui.selectable_label(cur_gt == gt, ground_label(gt)).clicked() {
                                            item.ground_terrain_type = Some(gt.into());
                                            item_changed = true;
                                        }
                                    }
                                });
                        });
                    } else {
                        let cur_st = item.mountain_style.clone().unwrap_or_else(|| "alpine".into());
                        ui.horizontal(|ui| {
                            ui.label(if is_de { "Biom:" } else { "Biome:" });
                            egui::ComboBox::from_id_salt("insp_mtn_style")
                                .width(ui.available_width())
                                .selected_text(style_label(&cur_st))
                                .show_ui(ui, |ui| {
                                    for st in ["alpine", "rocky", "forest", "meadow"] {
                                        if ui.selectable_label(cur_st == st, style_label(st)).clicked() {
                                            item.mountain_style = Some(st.into());
                                            app.terrain_brush.style = st.into();
                                            item_changed = true;
                                        }
                                    }
                                });
                        });
                    }

                    ui.horizontal(|ui| {
                        ui.label("X:");
                        item_changed |= ui.add(egui::DragValue::new(&mut item.transform.x).speed(5.0).suffix(" mm")).changed();
                        ui.label("Y:");
                        item_changed |= ui.add(egui::DragValue::new(&mut item.transform.y).speed(5.0).suffix(" mm")).changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label(if is_de { "B:" } else { "W:" });
                        item_changed |= ui.add(egui::DragValue::new(&mut item.width).range(60.0..=6000.0).speed(10.0).suffix(" mm")).changed();
                        ui.label(if is_de { "T:" } else { "D:" });
                        item_changed |= ui.add(egui::DragValue::new(&mut item.depth).range(60.0..=6000.0).speed(10.0).suffix(" mm")).changed();
                    });
                    let (h_min, h_max) = if is_gt { (2.0, 120.0) } else { (10.0, 600.0) };
                    let prev_h = item.height.max(1.0);
                    ui.horizontal(|ui| {
                        ui.label(if is_de { "Höhe:" } else { "Height:" });
                        if ui.add(egui::DragValue::new(&mut item.height).range(h_min..=h_max).speed(4.0).suffix(" mm")).changed() {
                            let ratio = item.height / prev_h;
                            if let Some(nodes) = &mut item.mountain_path {
                                for n in nodes.iter_mut() {
                                    n.height = (n.height * ratio).round().clamp(h_min, h_max);
                                }
                            }
                            item_changed = true;
                        }
                        ui.label("Rot:");
                        if ui.add(egui::DragValue::new(&mut item.transform.rotation).speed(2.0).suffix("°")).changed() {
                            item.transform.rotation = item.transform.rotation.rem_euclid(360.0);
                            item_changed = true;
                        }
                    });

                    if !is_gt {
                        if item.mountain_path.as_ref().is_some_and(|mp| mp.len() >= 3)
                            && ui
                                .button(if is_de { "Gebirgskamm glätten" } else { "Smooth Mountain Ridge" })
                                .clicked()
                        {
                            req_smooth = true;
                        }
                        cur_snapshot_mtn = Some(item.clone());
                    }
                }
            }

            if let Some(ref m_snap) = cur_snapshot_mtn {
                let col_cnt = terrain_tools::count_mountain_tunnel_collisions(
                    m_snap,
                    &app.layout,
                    &app.catalogs,
                );
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    let status_col = if col_cnt > 0 { p.text_success } else { p.text_muted };
                    ui.label(
                        RichText::new(if col_cnt > 0 {
                            if is_de {
                                format!("Tunnel aktiv ({col_cnt} Abschnitte)")
                            } else {
                                format!("Tunnel active ({col_cnt} span(s))")
                            }
                        } else if is_de {
                            "Keine Gleiskreuzung".to_string()
                        } else {
                            "No track crossings".to_string()
                        })
                        .size(10.5)
                        .color(status_col),
                    );
                    if ui.small_button("Auto-Tunnel").clicked() {
                        req_autotunnel = true;
                    }
                });
            }

            ui.add_space(5.0);
            ui.horizontal(|ui| {
                if ui
                    .button(if is_de { "Zentrieren" } else { "Center" })
                    .clicked()
                {
                    req_center = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_de { "Löschen" } else { "Delete" }).color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(185, 28, 28)),
                        )
                        .clicked()
                    {
                        req_delete = true;
                    }
                });
            });
        });

    if req_smooth {
        app.push_undo();
        if let Some(models) = &mut app.layout.models {
            if let Some(m) = models.iter_mut().find(|m| m.id == cur_id) {
                if terrain_tools::smooth_mountain_path(m) {
                    item_changed = true;
                }
            }
        }
    }
    if req_autotunnel {
        if let Some(m_clone) = cur_snapshot_mtn {
            app.push_undo();
            terrain_tools::apply_auto_tunnel_for_mountain(&m_clone, &mut app.layout);
            item_changed = true;
        }
    }
    if req_center {
        app.center_terrain_item_on_board(&cur_id);
    }
    if req_delete {
        app.push_undo();
        if let Some(models) = &mut app.layout.models {
            models.retain(|m| m.id != cur_id);
        }
        app.selected.remove(&cur_id);
        app.active_terrain_id = None;
        app.mark_layout_dirty();
    } else if item_changed {
        app.mark_layout_dirty();
    }
}
