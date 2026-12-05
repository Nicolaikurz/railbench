use crate::export::{bom_model_inventory_key, compute_bom_inventory_totals_from_summary};

use super::*;

pub(super) fn draw_bom_tab(ui: &mut egui::Ui, app: &mut RailbenchApp) {
    let t = tr(app.lang);
    let p = palette(app.dark_mode);
    let is_de = app.lang == Lang::De;
    let boards = crate::board_tools::get_baseboards_slice(&app.layout);
    if let Some(ref mf) = app.bom_ui.module_filter {
        if !boards.iter().any(|b| b.id.as_deref() == Some(mf.as_str())) {
            app.bom_ui.module_filter = None;
        }
    }
    let filtered_layout = app
        .bom_ui
        .module_filter
        .as_deref()
        .map(|bid| crate::board_tools::modules::filter_layout_to_board(&app.layout, bid));
    let active_layout = filtered_layout.as_ref().unwrap_or(&app.layout);
    let sum = get_piece_list_summary(active_layout, &app.catalogs, is_de);
    let totals = compute_bom_inventory_totals_from_summary(&sum, &app.app_settings.owned_inventory);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} ({})", t.tab_bom.to_uppercase(), sum.total_objects))
                .strong()
                .size(11.0)
                .color(p.text_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("PDF").size(10.5).color(Color32::WHITE))
                        .fill(Color32::from_rgb(51, 65, 85))
                        .corner_radius(CornerRadius::same(6)),
                )
                .on_hover_text(if is_de { "Bauplan-Export & Drucken" } else { "Blueprint Export & Print" })
                .clicked()
            {
                app.show_export_dialog = true;
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("CSV").size(10.5).color(Color32::WHITE))
                        .fill(p.primary_hover)
                        .corner_radius(CornerRadius::same(6)),
                )
                .on_hover_text(t.export_csv)
                .clicked()
            {
                if let Some(bid) = app.bom_ui.module_filter.clone() {
                    let filtered =
                        crate::board_tools::modules::filter_layout_to_board(&app.layout, &bid);
                    let orig = std::mem::replace(&mut app.layout, filtered);
                    app.export_bom_csv_dialog();
                    app.layout = orig;
                } else {
                    app.export_bom_csv_dialog();
                }
            }
        });
    });
    if boards.len() >= 2 {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if is_de { "Modul:" } else { "Module:" })
                    .size(10.5)
                    .color(p.text_muted),
            );
            let sel_lbl = app
                .bom_ui
                .module_filter
                .as_deref()
                .and_then(|bid| boards.iter().find(|b| b.id.as_deref() == Some(bid)))
                .and_then(|b| b.name.as_deref())
                .unwrap_or(if is_de { "Alle Module" } else { "All Modules" });
            egui::ComboBox::from_id_salt("bom_module_filter")
                .width(165.0)
                .selected_text(sel_lbl)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            app.bom_ui.module_filter.is_none(),
                            if is_de { "Alle Module" } else { "All Modules" },
                        )
                        .clicked()
                    {
                        app.bom_ui.module_filter = None;
                    }
                    for b in &boards {
                        if let Some(ref bid) = b.id {
                            let bname = b.name.as_deref().unwrap_or(bid.as_str());
                            if ui
                                .selectable_label(app.bom_ui.module_filter.as_deref() == Some(bid.as_str()), bname)
                                .clicked()
                            {
                                app.bom_ui.module_filter = Some(bid.clone());
                            }
                        }
                    }
                });
        });
    }
    ui.add_space(6.0);

    if sum.total_objects > 0 {
        draw_inventory_summary_banner(ui, p, totals, is_de);
        ui.add_space(6.0);
    }

    // Category filter tabs & Missing filter toggle
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for (cid, lbl) in [
            ("all", if is_de { "Alle" } else { "All" }),
            ("tracks", if is_de { "Gleise" } else { "Tracks" }),
            ("roads", if is_de { "Straßen" } else { "Roads" }),
            ("buildings", if is_de { "Gebäude" } else { "Models" }),
        ] {
            let active = app.bom_ui.category == cid;
            let fill = if active { p.primary_hover } else { p.bg_card };
            let tc = if active { Color32::WHITE } else { p.text_muted };
            if ui
                .add(
                    egui::Button::new(RichText::new(lbl).size(11.0).color(tc))
                        .fill(fill)
                        .stroke(Stroke::new(1.0_f32, if active { p.primary } else { p.border_main }))
                        .corner_radius(CornerRadius::same(6)),
                )
                .clicked()
            {
                app.bom_ui.category = cid.into();
            }
        }
        if sum.total_objects > 0 {
            let active = app.bom_ui.only_missing;
            let amber = Color32::from_rgb(245, 158, 11);
            let fill = if active { amber } else { p.bg_card };
            let tc = if active { Color32::from_rgb(15, 23, 42) } else { p.text_muted };
            let stroke_col = if active { amber } else { p.border_main };
            let label = if is_de {
                if totals.missing > 0 {
                    format!("Nur fehlende ({})", totals.missing)
                } else {
                    "Nur fehlende".to_string()
                }
            } else if totals.missing > 0 {
                format!("Only missing ({})", totals.missing)
            } else {
                "Only missing".to_string()
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(label).size(10.5).strong().color(tc))
                        .fill(fill)
                        .stroke(Stroke::new(1.0_f32, stroke_col))
                        .corner_radius(CornerRadius::same(6)),
                )
                .on_hover_text(if is_de {
                    "Nur noch nicht komplett vorhandene Artikel anzeigen"
                } else {
                    "Show only items still missing from stock"
                })
                .clicked()
            {
                app.bom_ui.only_missing = !app.bom_ui.only_missing;
            }
        }
    });
    ui.add_space(6.0);

    let show_tracks = matches!(app.bom_ui.category.as_str(), "all" | "tracks");
    let show_roads = matches!(app.bom_ui.category.as_str(), "all" | "roads");
    let show_models = matches!(app.bom_ui.category.as_str(), "all" | "buildings");
    let only_missing = app.bom_ui.only_missing;
    let mut updated_entry: Option<(String, usize)> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        let list_w = ui.available_width().max(180.0);
        ui.set_width(list_w);
        let mut any_visible = false;

        if show_tracks && !sum.tracks.items.is_empty() {
            let visible_tracks: Vec<_> = sum
                .tracks
                .items
                .iter()
                .filter(|it| {
                    !only_missing || it.count > app.app_settings.owned_count(&it.catalog_id)
                })
                .collect();
            if !visible_tracks.is_empty() {
                any_visible = true;
                ui.label(
                    RichText::new(if is_de {
                        format!("GLEISE & WEICHEN ({})", sum.tracks.total_pieces)
                    } else {
                        format!("RAILWAY TRACKS ({})", sum.tracks.total_pieces)
                    })
                    .strong()
                    .size(10.0)
                    .color(p.text_muted),
                );
                ui.add_space(3.0);
                for it in visible_tracks {
                    let mut owned = app.app_settings.owned_count(&it.catalog_id);
                    if draw_bom_piece_row(ui, p, it, BomBadgeKind::Track, is_de, &mut owned) {
                        updated_entry = Some((it.catalog_id.clone(), owned));
                    }
                    ui.add_space(3.0);
                }
                ui.add_space(3.0);
            }
        }

        if show_roads && !sum.roads.items.is_empty() {
            let visible_roads: Vec<_> = sum
                .roads
                .items
                .iter()
                .filter(|it| {
                    !only_missing || it.count > app.app_settings.owned_count(&it.catalog_id)
                })
                .collect();
            if !visible_roads.is_empty() {
                any_visible = true;
                ui.label(
                    RichText::new(if is_de {
                        format!("STRASSEN & WEGE ({})", sum.roads.total_pieces)
                    } else {
                        format!("ROADS & STREETS ({})", sum.roads.total_pieces)
                    })
                    .strong()
                    .size(10.0)
                    .color(p.text_muted),
                );
                ui.add_space(3.0);
                for it in visible_roads {
                    let mut owned = app.app_settings.owned_count(&it.catalog_id);
                    if draw_bom_piece_row(ui, p, it, BomBadgeKind::Road, is_de, &mut owned) {
                        updated_entry = Some((it.catalog_id.clone(), owned));
                    }
                    ui.add_space(3.0);
                }
                ui.add_space(3.0);
            }
        }

        if show_models && !sum.buildings.is_empty() {
            let visible_models: Vec<_> = sum
                .buildings
                .iter()
                .filter(|bm| {
                    let key = bom_model_inventory_key(&bm.name);
                    !only_missing || bm.count > app.app_settings.owned_count(&key)
                })
                .collect();
            if !visible_models.is_empty() {
                any_visible = true;
                ui.label(
                    RichText::new(if is_de {
                        format!("GEBAEUDE & 3D-OBJEKTE ({})", sum.total_buildings)
                    } else {
                        format!("BUILDINGS & 3D OBJECTS ({})", sum.total_buildings)
                    })
                    .strong()
                    .size(10.0)
                    .color(p.text_muted),
                );
                ui.add_space(3.0);
                for bm in visible_models {
                    let key = bom_model_inventory_key(&bm.name);
                    let mut owned = app.app_settings.owned_count(&key);
                    if draw_bom_item_row(
                        ui,
                        p,
                        BomBadgeKind::Model,
                        "3D",
                        &bm.name,
                        bm.count,
                        is_de,
                        &mut owned,
                    ) {
                        updated_entry = Some((key, owned));
                    }
                    ui.add_space(3.0);
                }
            }
        }

        if !any_visible {
            let green = Color32::from_rgb(34, 197, 94);
            let (empty_msg, msg_color) = if sum.total_objects == 0 {
                (
                    if is_de {
                        "Noch keine Gleise oder Modelle im Plan."
                    } else {
                        "No tracks or models placed yet."
                    },
                    p.text_muted,
                )
            } else if only_missing && totals.missing == 0 {
                (
                    if is_de {
                        "Alle Artikel vorhanden (OK)"
                    } else {
                        "All items owned (OK)"
                    },
                    green,
                )
            } else if only_missing {
                (
                    if is_de {
                        "Alle Artikel dieser Kategorie sind vorhanden (OK)"
                    } else {
                        "All items in this category are owned (OK)"
                    },
                    green,
                )
            } else {
                (
                    if is_de {
                        "Keine Elemente in dieser Kategorie."
                    } else {
                        "No items in this category."
                    },
                    p.text_muted,
                )
            };
            ui.label(RichText::new(empty_msg).size(11.5).color(msg_color));
        }
    });

    if let Some((key, new_owned)) = updated_entry {
        app.app_settings.set_owned_count(&key, new_owned);
        app.save_settings_if_enabled();
    }
}

fn draw_inventory_summary_banner(
    ui: &mut egui::Ui,
    p: crate::theme::RailbenchPalette,
    totals: crate::export::BomInventoryTotals,
    is_de: bool,
) {
    let green = Color32::from_rgb(34, 197, 94);
    let amber = Color32::from_rgb(245, 158, 11);
    let all_owned = totals.missing == 0;

    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 6))
        .stroke(Stroke::new(1.0_f32, if all_owned { green } else { p.border_main }))
        .show(ui, |ui| {
            ui.columns(3, |cols| {
                cols[0].vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if is_de { "Benötigt" } else { "Needed" })
                            .size(9.5)
                            .color(p.text_muted),
                    );
                    ui.label(
                        RichText::new(format!("{}", totals.needed))
                            .strong()
                            .monospace()
                            .size(12.5)
                            .color(p.text_main),
                    );
                });
                cols[1].vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if is_de { "Vorhanden" } else { "Owned" })
                            .size(9.5)
                            .color(p.text_muted),
                    );
                    ui.label(
                        RichText::new(format!("{}", totals.owned_covered))
                            .strong()
                            .monospace()
                            .size(12.5)
                            .color(if all_owned { green } else { p.primary }),
                    );
                });
                cols[2].vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if is_de { "Fehlt" } else { "Missing" })
                            .size(9.5)
                            .color(p.text_muted),
                    );
                    let missing_txt = if all_owned {
                        "0 (OK)".to_string()
                    } else {
                        format!("{}", totals.missing)
                    };
                    ui.label(
                        RichText::new(missing_txt)
                            .strong()
                            .monospace()
                            .size(12.5)
                            .color(if all_owned { green } else { amber }),
                    );
                });
            });
        });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BomBadgeKind {
    Track,
    Road,
    Model,
}

const BOM_BADGE_W: f32 = 72.0;
const BOM_COUNT_W: f32 = 44.0;
const BOM_COL_GAP: f32 = 6.0;
const BOM_ROW_H: f32 = 22.0;

/// Compute the fixed-alignment `(badge_rect, name_rect, count_rect)` columns for a Part List row.
fn bom_row_column_rects(row_rect: egui::Rect) -> (egui::Rect, egui::Rect, egui::Rect) {
    let count_w = BOM_COUNT_W.min(row_rect.width());
    let badge_w = BOM_BADGE_W.min((row_rect.width() - count_w - BOM_COL_GAP).max(0.0));
    let badge_rect = egui::Rect::from_min_max(
        row_rect.min,
        egui::pos2(row_rect.min.x + badge_w, row_rect.max.y),
    );
    let count_rect = egui::Rect::from_min_max(
        egui::pos2(row_rect.max.x - count_w, row_rect.min.y),
        row_rect.max,
    );
    let name_left = (badge_rect.max.x + BOM_COL_GAP).min(count_rect.min.x);
    let name_right = (count_rect.min.x - BOM_COL_GAP).max(name_left);
    let name_rect = egui::Rect::from_min_max(
        egui::pos2(name_left, row_rect.min.y),
        egui::pos2(name_right, row_rect.max.y),
    );
    (badge_rect, name_rect, count_rect)
}

fn draw_bom_piece_row(
    ui: &mut egui::Ui,
    p: crate::theme::RailbenchPalette,
    it: &crate::export::PieceSummaryItem,
    kind: BomBadgeKind,
    is_de: bool,
    owned: &mut usize,
) -> bool {
    let display_name = if !it.name.is_empty() && it.name != it.catalog_id {
        it.name.as_str()
    } else {
        ""
    };
    draw_bom_item_row(ui, p, kind, &it.catalog_id, display_name, it.count, is_de, owned)
}

#[allow(clippy::too_many_arguments)]
fn draw_bom_item_row(
    ui: &mut egui::Ui,
    p: crate::theme::RailbenchPalette,
    kind: BomBadgeKind,
    badge_text: &str,
    name: &str,
    count: usize,
    is_de: bool,
    owned: &mut usize,
) -> bool {
    let mut changed = false;
    let missing = count.saturating_sub(*owned);
    let green = Color32::from_rgb(34, 197, 94);
    let amber = Color32::from_rgb(245, 158, 11);

    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 5))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            let inner_w = ui.available_width().max(160.0);
            let (row_rect, row_resp) =
                ui.allocate_exact_size(egui::vec2(inner_w, BOM_ROW_H), egui::Sense::hover());
            let (badge_rect, name_rect, count_rect) = bom_row_column_rects(row_rect);

            let (badge_bg, badge_border) = match kind {
                BomBadgeKind::Road => (
                    Color32::from_rgb(51, 65, 85),
                    Color32::from_rgb(100, 116, 139),
                ),
                BomBadgeKind::Model => (
                    Color32::from_rgb(67, 56, 202),
                    Color32::from_rgb(129, 140, 248),
                ),
                BomBadgeKind::Track => {
                    let bp = crate::blueprint_colors::get_track_blueprint_color(badge_text);
                    (bp.badge_bg_color32(), bp.border_color32())
                }
            };

            ui.painter().rect(
                badge_rect,
                CornerRadius::same(4),
                badge_bg,
                Stroke::new(1.0_f32, badge_border),
                egui::StrokeKind::Inside,
            );
            let badge_inner = badge_rect.shrink2(egui::vec2(4.0, 0.0));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(badge_inner)
                    .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(badge_text)
                                .strong()
                                .size(10.5)
                                .color(Color32::WHITE),
                        )
                        .truncate(),
                    );
                },
            );

            if !name.is_empty() && name_rect.width() > 4.0 {
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(name_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(name).size(11.5).color(p.text_main))
                                .truncate(),
                        );
                    },
                );
            }

            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(count_rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                |ui| {
                    ui.label(
                        RichText::new(format!("{count}x"))
                            .monospace()
                            .strong()
                            .size(11.5)
                            .color(p.primary),
                    );
                },
            );

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(
                    RichText::new(if is_de { "Bestand:" } else { "Owned:" })
                        .size(10.0)
                        .color(p.text_muted),
                );
                let mut val = *owned;
                let dv = ui.add_sized(
                    [44.0, 18.0],
                    egui::DragValue::new(&mut val).range(0..=9999).speed(0.2),
                );
                if dv.changed() {
                    *owned = val;
                    changed = true;
                }

                let is_complete = *owned >= count;
                let toggle_lbl = if is_complete {
                    "OK".to_string()
                } else {
                    format!("={count}")
                };
                let (btn_bg, btn_fg, btn_tip) = if is_complete {
                    (
                        Color32::from_rgba_unmultiplied(34, 197, 94, 42),
                        green,
                        if is_de { "Bestand auf 0 setzen" } else { "Reset owned to 0" },
                    )
                } else {
                    (
                        p.bg_card,
                        p.text_muted,
                        if is_de { "Als komplett vorhanden markieren" } else { "Mark all as owned" },
                    )
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(toggle_lbl).size(10.0).strong().color(btn_fg))
                            .fill(btn_bg)
                            .stroke(Stroke::new(1.0_f32, if is_complete { green } else { p.border_main }))
                            .corner_radius(CornerRadius::same(4)),
                    )
                    .on_hover_text(btn_tip)
                    .clicked()
                {
                    *owned = if is_complete { 0 } else { count };
                    changed = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if missing == 0 {
                        let done_txt = if inner_w >= 240.0 {
                            if is_de { "Komplett" } else { "Complete" }
                        } else {
                            "OK"
                        };
                        ui.label(RichText::new(done_txt).size(10.0).strong().color(green));
                    } else {
                        let miss_txt = if inner_w >= 240.0 {
                            if is_de {
                                format!("Fehlt: {missing}")
                            } else {
                                format!("Need: {missing}")
                            }
                        } else {
                            format!("-{missing}")
                        };
                        ui.label(
                            RichText::new(miss_txt)
                                .monospace()
                                .size(10.0)
                                .strong()
                                .color(amber),
                        );
                    }
                });
            });

            let tooltip = if name.is_empty() {
                format!("{badge_text} - {count}x")
            } else {
                format!("{badge_text} - {name} ({count}x)")
            };
            row_resp.on_hover_text(tooltip);
        });

    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_row_columns_align_uniformly_without_overlap() {
        for width in [160.0_f32, 240.0, 320.0, 480.0] {
            let row = egui::Rect::from_min_size(egui::pos2(12.0, 20.0), egui::vec2(width, BOM_ROW_H));
            let (badge, name, count) = bom_row_column_rects(row);
            assert_eq!(badge.min.x, row.min.x);
            assert_eq!(count.max.x, row.max.x);
            assert_eq!(count.width(), BOM_COUNT_W);
            assert!(badge.max.x <= name.min.x);
            assert!(name.max.x <= count.min.x);
            assert_eq!(badge.height(), BOM_ROW_H);
            assert_eq!(name.height(), BOM_ROW_H);
            assert_eq!(count.height(), BOM_ROW_H);
        }
    }

    #[test]
    fn bom_tab_renders_owned_vs_needed_without_prices_in_de_and_en() {
        let mut app = crate::RailbenchApp::default();
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 640.0));

        // 1. Populated layout (short/long track IDs, road, building)
        let e24188 = crate::catalog::find_entry(&app.catalogs, "24188")
            .expect("24188")
            .clone();
        let road_entry = app
            .catalogs
            .iter()
            .flat_map(|c| c.entries.iter())
            .find(|e| e.is_road == Some(true))
            .expect("road entry")
            .clone();
        app.place_catalog_entry(&e24188);
        app.place_catalog_entry(&e24188);
        app.place_catalog_entry(&road_entry);
        let station_name = "Very Long Bavarian Countryside Terminal Station Building";
        app.place_builtin_model("station", station_name, 320.0, 140.0, 130.0);

        // Partial & complete owned inventory cases
        app.app_settings.set_owned_count("24188", 1);
        app.app_settings
            .set_owned_count(&bom_model_inventory_key(station_name), 1);

        for only_missing in [false, true] {
            app.bom_ui.only_missing = only_missing;
            for lang in [crate::i18n::Lang::De, crate::i18n::Lang::En] {
                app.lang = lang;
                for cat in ["all", "tracks", "roads", "buildings"] {
                    app.bom_ui.category = cat.into();
                    let mut raw = egui::RawInput::default();
                    raw.screen_rect = Some(screen);
                    let _ = ctx.run(raw, |c| {
                        egui::SidePanel::left("bom_test_panel")
                            .show(c, |ui| draw_bom_tab(ui, &mut app));
                    });
                }
            }
        }

        // 2. Empty layout
        app.layout = crate::make_empty_layout();
        app.bom_ui.category = "all".into();
        app.bom_ui.only_missing = false;
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        let _ = ctx.run(raw, |c| {
            egui::SidePanel::left("bom_test_empty").show(c, |ui| draw_bom_tab(ui, &mut app));
        });
    }
}
