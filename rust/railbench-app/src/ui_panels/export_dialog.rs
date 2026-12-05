use super::export_preview::{draw_mini_plan_preview, parse_layer_swatch};
use super::*;
use crate::board_tools::get_baseboards_slice;
use crate::export::{compute_tile_grid_plan, get_piece_list_summary, PaperFormat};

pub(super) fn draw_export_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let is_de = app.lang == Lang::De;
    let p = palette(app.dark_mode);
    let mut open = app.show_export_dialog;
    let mut close_clicked = false;
    let mut trigger: Option<u8> = None;

    let title = if is_de {
        "Bauplan-Export & PDF Druckvorschau"
    } else {
        "Blueprint Export & PDF Print Preview"
    };
    egui::Window::new(title)
        .id(egui::Id::new("railbench_export_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .default_size([780.0, 520.0])
        .frame(crate::theme::railbench_window_frame(app.dark_mode))
        .show(ctx, |ui| {
            crate::theme::show_railbench_dialog_body(ui, app.dark_mode, title, Some(&mut open), 12, |ui| {
        // Compute selected layers in elevation order (matching Electron print.ts)
        let all_layers: Vec<(String, String, f64, Option<String>, usize)> = app
            .layout
            .layers
            .as_ref()
            .map(|ls| {
                ls.iter()
                    .map(|l| {
                        let cnt = app
                            .layout
                            .pieces
                            .iter()
                            .filter(|pc| pc.layer_id.as_deref().unwrap_or("layer-1") == l.id)
                            .count();
                        (l.id.clone(), l.name.clone(), l.height_mm.unwrap_or(0.0), l.color.clone(), cnt)
                    })
                    .collect()
            })
            .unwrap_or_else(|| {
                vec![(
                    "layer-1".into(),
                    if is_de { "Ebene 1" } else { "Layer 1" }.into(),
                    0.0,
                    None,
                    app.layout.pieces.len(),
                )]
            });

        let active_layer_pages: Vec<_> = if app.export_opts.include_layer_pages {
            let mut v: Vec<_> = all_layers
                .iter()
                .filter(|(id, _, _, _, _)| {
                    app.export_opts.selected_layer_ids.is_empty()
                        || app.export_opts.selected_layer_ids.contains(id)
                })
                .cloned()
                .collect();
            v.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
            v
        } else {
            Vec::new()
        };

        let tile_plan = if app.export_opts.tiled_1to1_mode {
            Some(compute_tile_grid_plan(&app.layout, &app.catalogs, &app.export_opts))
        } else {
            None
        };
        let total_pages = if let Some(ref tp) = tile_plan {
            let active_tiles = if app.export_opts.tile_skip_empty {
                tp.non_empty_count.max(1)
            } else {
                tp.tiles.len().max(1)
            };
            (app.export_opts.tile_include_index_page as usize) + active_tiles
        } else {
            (app.export_opts.include_overview as usize)
                + active_layer_pages.len()
                + (app.export_opts.separate_terrain_page as usize)
                + (app.export_opts.include_bom_page as usize)
        };

        let cfg_tab_id = egui::Id::new("export_dialog_cfg_tab");
        let mut cfg_tab: u8 = ctx.data(|d| d.get_temp(cfg_tab_id).unwrap_or(0));
        let pane_h = 408.0_f32;

        let draw_card = |ui: &mut egui::Ui, add_body: &mut dyn FnMut(&mut egui::Ui)| {
            Frame::new()
                .fill(p.bg_card)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .stroke(Stroke::new(1.0_f32, p.border_main))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    add_body(ui);
                });
        };

        ui.columns(2, |cols| {
            // LEFT COLUMN: Cohesive Modern Configuration Pane
            cols[0].vertical(|ui| {
                // 1. Segmented PDF Mode Switcher (Scaled Blueprint | 1:1 Poster Tiles)
                Frame::new()
                    .fill(p.bg_input)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(3))
                    .stroke(Stroke::new(1.0_f32, p.border_main))
                    .show(ui, |ui| {
                        ui.columns(2, |mcols| {
                            for (is_tiled, de, en) in [
                                (false, "Skalierter Bauplan", "Scaled Blueprint"),
                                (true, "1:1 Schablonendruck", "1:1 Poster Tiles"),
                            ] {
                                let ci = usize::from(is_tiled);
                                let active = app.export_opts.tiled_1to1_mode == is_tiled;
                                if mcols[ci]
                                    .add_sized(
                                        [mcols[ci].available_width(), 24.0],
                                        egui::Button::new(
                                            RichText::new(if is_de { de } else { en })
                                                .strong()
                                                .size(11.0)
                                                .color(if active { Color32::WHITE } else { p.text_sub }),
                                        )
                                        .fill(if active { p.primary_hover } else { Color32::TRANSPARENT })
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .clicked()
                                {
                                    app.export_opts.tiled_1to1_mode = is_tiled;
                                }
                            }
                        });
                    });
                ui.add_space(6.0);

                // 2. Clean 3-Tab Settings Switcher: Pages | Style | Paper
                super::panel_widgets::draw_segmented_3(
                    ui,
                    p,
                    &mut cfg_tab,
                    if is_de {
                        ["Seiten", "Optik", "Papier"]
                    } else {
                        ["Pages", "Style", "Paper"]
                    },
                );
                ctx.data_mut(|d| d.insert_temp(cfg_tab_id, cfg_tab));
                ui.add_space(7.0);

                egui::ScrollArea::vertical()
                    .id_salt("export_cfg_scroll")
                    .max_height(pane_h - 68.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;
                        match cfg_tab {
                            0 => {
                                // PAGES TAB
                                if app.export_opts.tiled_1to1_mode {
                                    if let Some(ref tp) = tile_plan {
                                        draw_card(ui, &mut |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(if is_de { "1:1 KACHEL-RASTER" } else { "1:1 TILE GRID" })
                                                        .strong()
                                                        .size(10.5)
                                                        .color(p.text_muted),
                                                );
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(
                                                        RichText::new(format!("{}×{} ({})", tp.cols, tp.rows, tp.non_empty_count))
                                                            .strong()
                                                            .size(11.0)
                                                            .color(p.primary),
                                                    );
                                                });
                                            });
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(if is_de { "Überlappung" } else { "Overlap" }).size(11.0).color(p.text_sub));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(
                                                        RichText::new(format!("{:.0} mm", app.export_opts.tile_overlap_mm))
                                                            .strong()
                                                            .size(11.0),
                                                    );
                                                });
                                            });
                                            crate::theme::railbench_slider_f64(
                                                ui,
                                                &mut app.export_opts.tile_overlap_mm,
                                                5.0..=30.0,
                                                None,
                                                None,
                                            );
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(if is_de { "Ebene:" } else { "Layer:" }).size(11.0).color(p.text_sub));
                                                let cur_lbl = app
                                                    .export_opts
                                                    .tile_layer_id
                                                    .as_deref()
                                                    .and_then(|id| all_layers.iter().find(|l| l.0 == id).map(|l| l.1.as_str()))
                                                    .unwrap_or(if is_de { "Alle" } else { "All" });
                                                egui::ComboBox::from_id_salt("export_tile_layer")
                                                    .width(ui.available_width())
                                                    .selected_text(cur_lbl)
                                                    .show_ui(ui, |ui| {
                                                        ui.selectable_value(
                                                            &mut app.export_opts.tile_layer_id,
                                                            None,
                                                            if is_de { "Alle" } else { "All" },
                                                        );
                                                        for (lid, lname, _, _, _) in &all_layers {
                                                            ui.selectable_value(
                                                                &mut app.export_opts.tile_layer_id,
                                                                Some(lid.clone()),
                                                                lname,
                                                            );
                                                        }
                                                    });
                                            });
                                            ui.add_space(4.0);
                                            ui.checkbox(
                                                &mut app.export_opts.tile_include_index_page,
                                                if is_de { "Kachel-Übersichtsplan (Seite 1)" } else { "Include Tile Key Overview (Page 1)" },
                                            );
                                            ui.checkbox(
                                                &mut app.export_opts.tile_skip_empty,
                                                if is_de { "Leere Kacheln überspringen" } else { "Skip Empty Tiles" },
                                            );
                                        });
                                    }
                                } else {
                                    // Layers Card
                                    draw_card(ui, &mut |ui| {
                                        ui.label(
                                            RichText::new(if is_de { "EBENEN" } else { "LAYERS TO PRINT" })
                                                .strong()
                                                .size(10.5)
                                                .color(p.text_muted),
                                        );
                                        ui.add_space(3.0);
                                        ui.checkbox(
                                            &mut app.export_opts.include_layer_pages,
                                            if is_de { "Separate Seite je Ebene" } else { "Separate Page per Layer" },
                                        );
                                        if app.export_opts.include_layer_pages {
                                            ui.add_space(3.0);
                                            for (lid, lname, lh, lcol, cnt) in &all_layers {
                                                let all_mode = app.export_opts.selected_layer_ids.is_empty();
                                                let mut checked = all_mode || app.export_opts.selected_layer_ids.contains(lid);
                                                ui.horizontal(|ui| {
                                                    if ui.checkbox(&mut checked, "").changed() {
                                                        if all_mode {
                                                            app.export_opts.selected_layer_ids = all_layers
                                                                .iter()
                                                                .filter(|(id, _, _, _, _)| id != lid)
                                                                .map(|(id, _, _, _, _)| id.clone())
                                                                .collect();
                                                        } else if checked {
                                                            app.export_opts.selected_layer_ids.push(lid.clone());
                                                            if app.export_opts.selected_layer_ids.len() >= all_layers.len() {
                                                                app.export_opts.selected_layer_ids.clear();
                                                            }
                                                        } else {
                                                            app.export_opts.selected_layer_ids.retain(|id| id != lid);
                                                        }
                                                    }
                                                    let (dot_r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                                                    ui.painter().circle_filled(dot_r.center(), 4.5, parse_layer_swatch(lcol.as_deref()));
                                                    ui.label(RichText::new(lname).strong().size(11.5));
                                                    let h_sign = if *lh > 0.0 { format!("+{lh:.0}") } else { format!("{lh:.0}") };
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        ui.label(
                                                            RichText::new(format!("{h_sign} mm · {cnt}"))
                                                                .size(10.5)
                                                                .color(p.text_muted),
                                                        );
                                                    });
                                                });
                                            }
                                        }
                                    });

                                    // Additional Pages Card
                                    draw_card(ui, &mut |ui| {
                                        ui.label(
                                            RichText::new(if is_de { "ZUSÄTZLICHE SEITEN" } else { "ADDITIONAL PAGES" })
                                                .strong()
                                                .size(10.5)
                                                .color(p.text_muted),
                                        );
                                        ui.add_space(3.0);
                                        ui.checkbox(
                                            &mut app.export_opts.include_overview,
                                            if is_de { "Gesamtübersicht einschließen" } else { "Include Full Overview Page" },
                                        );
                                        ui.checkbox(
                                            &mut app.export_opts.separate_terrain_page,
                                            if is_de { "Gelände & Berge auf eigener Seite" } else { "Move Terrain & Mountains to Separate Page" },
                                        );
                                        ui.checkbox(
                                            &mut app.export_opts.include_bom_page,
                                            if is_de { "Teileliste anhängen" } else { "Include Part List" },
                                        );
                                    });
                                }
                            }
                            1 => {
                                // STYLE TAB
                                draw_card(ui, &mut |ui| {
                                    ui.label(
                                        RichText::new(if is_de { "GRUNDPLATTEN & OBERFLÄCHE" } else { "BASEBOARDS & SURFACE" })
                                            .strong()
                                            .size(10.5)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(3.0);
                                    ui.checkbox(
                                        &mut app.export_opts.show_baseboards,
                                        if is_de { "Grundplatten / Tische zeichnen" } else { "Show Baseboards / Tables" },
                                    );
                                    if app.export_opts.show_baseboards && !app.export_opts.monochrome {
                                        ui.checkbox(
                                            &mut app.export_opts.show_board_surface,
                                            if is_de {
                                                "Plattenoberfläche zeigen (Grasmatte / Holz…)"
                                            } else {
                                                "Show Board Surface (Grass Mat / Wood…)"
                                            },
                                        );
                                        if app.export_opts.show_board_surface {
                                            let sel_txt = match app.export_opts.board_surface_layer_id.as_deref() {
                                                None => if is_de { "Alle Seiten" } else { "All Pages" }.to_string(),
                                                Some("__terrain__") => {
                                                    if is_de { "Nur Gelände / Übersicht" } else { "Terrain / Overview only" }.to_string()
                                                }
                                                Some(lid) => all_layers
                                                    .iter()
                                                    .find(|(id, _, _, _, _)| id == lid)
                                                    .map(|(_, nm, h, _, _)| format!("{nm} ({h:.0} mm)"))
                                                    .unwrap_or_else(|| lid.to_string()),
                                            };
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(if is_de { "Ebene:" } else { "Layer:" }).size(10.5).color(p.text_sub));
                                                egui::ComboBox::from_id_salt("export_board_surface_layer")
                                                    .width(ui.available_width())
                                                    .selected_text(sel_txt)
                                                    .show_ui(ui, |ui| {
                                                        if ui
                                                            .selectable_label(
                                                                app.export_opts.board_surface_layer_id.is_none(),
                                                                if is_de { "Alle Seiten" } else { "All Pages" },
                                                            )
                                                            .clicked()
                                                        {
                                                            app.export_opts.board_surface_layer_id = None;
                                                        }
                                                        if ui
                                                            .selectable_label(
                                                                app.export_opts.board_surface_layer_id.as_deref() == Some("__terrain__"),
                                                                if is_de { "Nur Gelände / Übersicht" } else { "Terrain / Overview only" },
                                                            )
                                                            .clicked()
                                                        {
                                                            app.export_opts.board_surface_layer_id = Some("__terrain__".into());
                                                        }
                                                        for (lid, lname, h_mm, _, _) in &all_layers {
                                                            if ui
                                                                .selectable_label(
                                                                    app.export_opts.board_surface_layer_id.as_deref() == Some(lid.as_str()),
                                                                    format!("{lname} ({h_mm:.0} mm)"),
                                                                )
                                                                .clicked()
                                                            {
                                                                app.export_opts.board_surface_layer_id = Some(lid.clone());
                                                            }
                                                        }
                                                    });
                                            });
                                        }
                                    }
                                });

                                draw_card(ui, &mut |ui| {
                                    ui.label(
                                        RichText::new(if is_de { "BAUPLAN-DETAILS" } else { "BLUEPRINT DETAILS" })
                                            .strong()
                                            .size(10.5)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(3.0);
                                    ui.checkbox(
                                        &mut app.export_opts.show_labels,
                                        if is_de { "Gleis-Artikelnummern beschriften" } else { "Show Track Part Numbers" },
                                    );
                                    ui.checkbox(
                                        &mut app.export_opts.show_models,
                                        if is_de { "Gebäude & 3D-Modelle zeichnen" } else { "Show Buildings & 3D Models" },
                                    );
                                    ui.checkbox(
                                        &mut app.export_opts.show_grid,
                                        if is_de { "CAD-Raster (100 / 500 mm)" } else { "Show CAD Grid (100 / 500 mm)" },
                                    );
                                    ui.checkbox(
                                        &mut app.export_opts.show_electrical,
                                        if is_de { "Elektrik- & Höhen-Markierungen" } else { "Show Electrical & Elevation Markers" },
                                    );
                                    ui.checkbox(
                                        &mut app.export_opts.ghost_other_layers,
                                        if is_de { "Andere Ebenen ausgegraut hinterlegen" } else { "Ghost Other Layers" },
                                    );
                                    ui.checkbox(
                                        &mut app.export_opts.monochrome,
                                        if is_de { "Schwarz-Weiß-Bauplan (Monochrom)" } else { "Black & White (Monochrome)" },
                                    );
                                });
                            }
                            _ => {
                                // PAPER & MODULE TAB
                                draw_card(ui, &mut |ui| {
                                    ui.label(
                                        RichText::new(if is_de { "PAPIERFORMAT" } else { "PAPER FORMAT" })
                                            .strong()
                                            .size(10.5)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(4.0);
                                    let mut fmt_idx: u8 = match app.export_opts.paper_format {
                                        PaperFormat::A4 => 0,
                                        PaperFormat::A3 => 1,
                                        PaperFormat::Letter => 2,
                                    };
                                    super::panel_widgets::draw_segmented_3(ui, p, &mut fmt_idx, ["A4", "A3", "Letter"]);
                                    app.export_opts.paper_format = match fmt_idx {
                                        1 => PaperFormat::A3,
                                        2 => PaperFormat::Letter,
                                        _ => PaperFormat::A4,
                                    };

                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(if is_de { "AUSRICHTUNG" } else { "ORIENTATION" })
                                            .strong()
                                            .size(10.5)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(4.0);
                                    Frame::new()
                                        .fill(p.bg_input)
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(Margin::same(3))
                                        .stroke(Stroke::new(1.0_f32, p.border_main))
                                        .show(ui, |ui| {
                                            ui.columns(2, |ocols| {
                                                for (is_land, de, en) in [
                                                    (true, "Querformat", "Landscape"),
                                                    (false, "Hochformat", "Portrait"),
                                                ] {
                                                    let ci = usize::from(!is_land);
                                                    let act = app.export_opts.landscape == is_land;
                                                    if ocols[ci]
                                                        .add_sized(
                                                            [ocols[ci].available_width(), 24.0],
                                                            egui::Button::new(
                                                                RichText::new(if is_de { de } else { en })
                                                                    .strong()
                                                                    .size(11.0)
                                                                    .color(if act { Color32::WHITE } else { p.text_sub }),
                                                            )
                                                            .fill(if act { p.primary } else { Color32::TRANSPARENT })
                                                            .stroke(Stroke::NONE)
                                                            .corner_radius(CornerRadius::same(6)),
                                                        )
                                                        .clicked()
                                                    {
                                                        app.export_opts.landscape = is_land;
                                                    }
                                                }
                                            });
                                        });
                                });

                                let boards_exp = get_baseboards_slice(&app.layout);
                                if boards_exp.len() >= 2 {
                                    draw_card(ui, &mut |ui| {
                                        ui.label(
                                            RichText::new(if is_de { "MODUL-BEREICH" } else { "MODULE SCOPE" })
                                                .strong()
                                                .size(10.5)
                                                .color(p.text_muted),
                                        );
                                        ui.add_space(4.0);
                                        let sel_lbl = app
                                            .bom_ui
                                            .export_module_filter
                                            .as_deref()
                                            .and_then(|bid| boards_exp.iter().find(|b| b.id.as_deref() == Some(bid)))
                                            .and_then(|b| b.name.as_deref())
                                            .unwrap_or(if is_de {
                                                "Gesamte Anlage (alle Module)"
                                            } else {
                                                "Full Layout (all modules)"
                                            });
                                        egui::ComboBox::from_id_salt("export_module_filter")
                                            .width(ui.available_width())
                                            .selected_text(sel_lbl)
                                            .show_ui(ui, |ui| {
                                                if ui
                                                    .selectable_label(
                                                        app.bom_ui.export_module_filter.is_none(),
                                                        if is_de {
                                                            "Gesamte Anlage (alle Module)"
                                                        } else {
                                                            "Full Layout (all modules)"
                                                        },
                                                    )
                                                    .clicked()
                                                {
                                                    app.bom_ui.export_module_filter = None;
                                                }
                                                for b in &boards_exp {
                                                    if let Some(ref bid) = b.id {
                                                        let bname = b.name.as_deref().unwrap_or(bid.as_str());
                                                        if ui
                                                            .selectable_label(
                                                                app.bom_ui.export_module_filter.as_deref() == Some(bid.as_str()),
                                                                bname,
                                                            )
                                                            .clicked()
                                                        {
                                                            app.bom_ui.export_module_filter = Some(bid.clone());
                                                        }
                                                    }
                                                }
                                            });
                                    });
                                }
                            }
                        }
                    });
            });

            // RIGHT COLUMN: Live Multi-Page Preview Pane (matching left column height cleanly)
            cols[1].vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if is_de { "SEITENVORSCHAU" } else { "PAGE PREVIEW" })
                            .strong()
                            .size(10.5)
                            .color(p.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let badge_txt = if is_de {
                            format!("{} Seiten", total_pages.max(1))
                        } else {
                            format!("{} page(s)", total_pages.max(1))
                        };
                        Frame::new()
                            .fill(p.primary_hover)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                ui.label(RichText::new(badge_txt).size(10.5).strong().color(Color32::WHITE));
                            });
                        let fmt_txt = format!(
                            "{} · {}",
                            app.export_opts.paper_format.label(),
                            if app.export_opts.landscape {
                                if is_de { "Quer" } else { "Land." }
                            } else if is_de {
                                "Hoch"
                            } else {
                                "Port."
                            }
                        );
                        Frame::new()
                            .fill(p.bg_card)
                            .stroke(Stroke::new(1.0_f32, p.border_main))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(RichText::new(fmt_txt).size(10.0).color(p.text_sub));
                            });
                    });
                });
                ui.add_space(6.0);

                let (pw_mm, ph_mm) = app.export_opts.paper_format.dimensions_mm(app.export_opts.landscape);
                let aspect = (pw_mm / ph_mm) as f32;
                let mut page_idx = 1usize;

                egui::ScrollArea::vertical()
                    .id_salt("export_preview_scroll")
                    .max_height(pane_h - 28.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(ref tp) = tile_plan {
                            Frame::new()
                                .fill(p.bg_card)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::same(6))
                                .stroke(Stroke::new(1.0_f32, p.border_main))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("{}×{}", tp.cols, tp.rows)).strong().color(p.primary));
                                        ui.label(
                                            RichText::new(if is_de {
                                                format!("1:1 Kachelraster ({} Seiten)", total_pages)
                                            } else {
                                                format!("1:1 Tile Grid ({} pages)", total_pages)
                                            })
                                            .strong()
                                            .size(12.0),
                                        );
                                    });
                                    draw_mini_plan_preview(
                                        ui,
                                        app,
                                        app.export_opts.tile_layer_id.as_deref(),
                                        false,
                                        aspect,
                                        Some(tp),
                                    );
                                    ui.label(
                                        RichText::new(if is_de {
                                            "Druckdialog auf 100% / Tatsaechliche Groesse stellen — Kacheln mit Passkreuzen & 100 mm Kontrollmass."
                                        } else {
                                            "Set print dialog to 100% / Actual Size — sheets include alignment crosshairs & 100 mm check ruler."
                                        })
                                        .size(10.0)
                                        .color(p.text_muted),
                                    );
                                });
                        } else if app.export_opts.include_overview {
                            Frame::new()
                                .fill(p.bg_card)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::same(6))
                                .stroke(Stroke::new(1.0_f32, p.border_main))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("#{page_idx}")).strong().color(p.primary));
                                        ui.label(RichText::new(if is_de { "Gesamtuebersicht" } else { "Overall Layout Overview" }).strong().size(12.0));
                                    });
                                    draw_mini_plan_preview(ui, app, None, false, aspect, None);
                                });
                            ui.add_space(6.0);
                            page_idx += 1;
                        }

                        if tile_plan.is_none() {
                        for (lid, lname, lh, lcol, cnt) in &active_layer_pages {
                            Frame::new()
                                .fill(p.bg_card)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::same(6))
                                .stroke(Stroke::new(1.0_f32, p.border_main))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("#{page_idx}")).strong().color(parse_layer_swatch(lcol.as_deref())));
                                        ui.label(RichText::new(lname).strong().size(12.0));
                                        ui.label(RichText::new(format!("{lh:.0} mm · {cnt}")).size(11.0).color(p.text_muted));
                                    });
                                    draw_mini_plan_preview(ui, app, Some(lid.as_str()), false, aspect, None);
                                });
                            ui.add_space(6.0);
                            page_idx += 1;
                        }

                        if app.export_opts.separate_terrain_page {
                            Frame::new()
                                .fill(p.bg_card)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::same(6))
                                .stroke(Stroke::new(1.0_f32, p.border_main))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("#{page_idx}")).strong().color(Color32::from_rgb(140, 92, 44)));
                                        ui.label(
                                            RichText::new(if is_de {
                                                "Gelände & Topografie"
                                            } else {
                                                "Terrain & Topography"
                                            })
                                            .strong()
                                            .size(12.0),
                                        );
                                    });
                                    draw_mini_plan_preview(ui, app, None, true, aspect, None);
                                });
                            ui.add_space(6.0);
                            page_idx += 1;
                        }

                        if app.export_opts.include_bom_page {
                            let sum = get_piece_list_summary(&app.layout, &app.catalogs, is_de);
                            Frame::new()
                                .fill(p.bg_card)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::same(6))
                                .stroke(Stroke::new(1.0_f32, p.border_main))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("#{page_idx}")).strong().color(p.text_success));
                                        ui.label(RichText::new(if is_de { "Teileliste" } else { "Part List" }).strong().size(12.0));
                                    });
                                    Frame::new()
                                        .fill(Color32::WHITE)
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(Margin::same(6))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            for it in sum.tracks.items.iter().take(4) {
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new(&it.catalog_id).strong().size(10.5).color(Color32::from_rgb(15, 23, 42)));
                                                    ui.label(RichText::new(it.name.chars().take(26).collect::<String>()).size(10.0).color(Color32::from_rgb(51, 65, 85)));
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        ui.label(RichText::new(format!("{}x", it.count)).strong().size(10.5).color(Color32::from_rgb(15, 23, 42)));
                                                    });
                                                });
                                            }
                                            if sum.tracks.items.len() > 4 {
                                                ui.label(RichText::new(format!("… +{} more items", sum.tracks.items.len() - 4)).size(10.0).color(Color32::from_rgb(100, 116, 139)));
                                            }
                                        });
                                });
                        }
                        }
                    });
            });
        });

        ui.add_space(8.0);
        ui.separator();
        ui.horizontal(|ui| {
            // Secondary formats grouped cleanly on the left
            if ui.button("SVG (1:1 mm)…").clicked() {
                trigger = Some(2);
            }
            if ui.button("XML…").clicked() {
                trigger = Some(3);
            }
            if ui
                .button("CSV…")
                .on_hover_text(if is_de { "Teileliste (CSV)" } else { "Part List (CSV)" })
                .clicked()
            {
                trigger = Some(4);
            }

            // Primary actions + Close right-aligned
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if is_de { "PDF exportieren…" } else { "Export PDF…" })
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(p.primary_hover),
                    )
                    .clicked()
                {
                    trigger = Some(1);
                }
                if ui
                    .button(if is_de { "Drucken…" } else { "Print…" })
                    .on_hover_text(if is_de { "Drucken / PDF öffnen" } else { "Print / Open PDF" })
                    .clicked()
                {
                    trigger = Some(5);
                }
                if ui.button(if is_de { "Schließen" } else { "Close" }).clicked() {
                    close_clicked = true;
                }
            });
        });
            });
    });

    app.show_export_dialog = open && !close_clicked;
    if let Some(t_code) = trigger {
        let orig_layout = app.bom_ui.export_module_filter.clone().map(|bid| {
            let filtered = crate::board_tools::modules::filter_layout_to_board(&app.layout, &bid);
            std::mem::replace(&mut app.layout, filtered)
        });
        match t_code {
            1 => app.export_pdf_dialog(),
            2 => app.export_svg_dialog(),
            3 => app.export_xml_dialog(),
            4 => app.export_bom_csv_dialog(),
            5 => app.print_or_open_pdf(),
            _ => {}
        }
        if let Some(orig) = orig_layout {
            app.layout = orig;
        }
    }
}
