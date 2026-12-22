use super::panel_widgets::{
    draw_board_material_swatches, draw_board_shape_icon, draw_segmented_3,
};
use super::*;
use eframe::egui::{CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind};

pub(super) fn draw_board_tab(ui: &mut egui::Ui, app: &mut RailbenchApp) {
    let p = palette(app.dark_mode);
    let is_de = app.lang == Lang::De;
    board_tools::ensure_baseboards(&mut app.layout);

    let boards_snapshot = board_tools::get_baseboards_slice(&app.layout);
    let active_id = app
        .active_board_id
        .clone()
        .filter(|id| boards_snapshot.iter().any(|b| b.id.as_deref() == Some(id.as_str())))
        .or_else(|| boards_snapshot.first().and_then(|b| b.id.clone()))
        .unwrap_or_else(|| "board-1".into());
    app.active_board_id = Some(active_id.clone());

    let subpage_id = egui::Id::new("board_tab_subpage");
    let mut subpage: u8 = ui.ctx().data(|d| d.get_temp(subpage_id).unwrap_or(0));

    draw_segmented_3(
        ui,
        p,
        &mut subpage,
        if is_de {
            ["Tisch", "Platten", "Module"]
        } else {
            ["Table", "Sub-Plates", "Modules"]
        },
    );
    ui.ctx().data_mut(|d| d.insert_temp(subpage_id, subpage));
    ui.add_space(6.0);

    let mut changed = false;

    let scroll_max_w = ui.available_width();
    egui::ScrollArea::vertical()
        .max_width(scroll_max_w)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(scroll_max_w);
        // Pinned CAD Sketcher active banner across all sub-views
        if app.sketcher.active {
            draw_sketcher_banner(ui, app, p, is_de, &mut changed);
            ui.add_space(6.0);
        }

        let cur_id = app.active_board_id.clone().unwrap_or(active_id.clone());

        match subpage {
            0 => draw_board_table_page(ui, app, p, is_de, &boards_snapshot, &cur_id, &mut changed),
            1 => draw_board_subplates_page(ui, app, p, is_de, &boards_snapshot, &cur_id, &mut changed),
            _ => {
                super::module_panel::draw_module_planning_section(ui, app, &cur_id, &mut changed);
            }
        }
    });

    if changed {
        board_tools::sync_primary_baseboard(&mut app.layout);
        app.mark_layout_dirty();
    }
}

fn draw_sketcher_banner(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
    changed: &mut bool,
) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(14, 116, 144, 55))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.4_f32, p.primary))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if is_de {
                    "CAD PLATTEN-SKIZZIERER AKTIV"
                } else {
                    "CAD BOARD SKETCHER ACTIVE"
                })
                .strong()
                .size(11.0)
                .color(p.primary),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (mode, lbl) in [
                    (SketchMode::Poly, "Poly"),
                    (SketchMode::Rect, "Rect"),
                    (SketchMode::Edit, "Edit"),
                ] {
                    if ui.selectable_label(app.sketcher.mode == mode, lbl).clicked() {
                        app.sketcher.set_mode(&app.layout, mode);
                    }
                }
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(if is_de { "Raster:" } else { "Grid:" }).size(10.5).color(p.text_sub));
                for (step, lbl) in [(10.0, "10"), (25.0, "25"), (50.0, "50"), (100.0, "100"), (0.0, "Off")] {
                    let active = (app.sketcher.snap_step_mm - step).abs() < 0.1;
                    if ui.selectable_label(active, lbl).clicked() {
                        app.sketcher.snap_step_mm = step;
                    }
                }
            });
            ui.checkbox(&mut app.sketcher.ortho_snap, "Ortho Snap");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if app.sketcher.mode == SketchMode::Poly
                    && app.sketcher.points.len() >= 3
                    && ui.button(if is_de { "Fertig" } else { "Finish" }).clicked()
                {
                    let pts = app.sketcher.points.clone();
                    app.push_undo();
                    if let Some(bid) = app.sketcher.commit_points(
                        &mut app.layout,
                        &mut app.next_piece_seq,
                        &pts,
                        false,
                        true,
                    ) {
                        app.active_board_id = Some(bid);
                    }
                    app.sketcher.stop();
                    *changed = true;
                }
                if app.sketcher.mode == SketchMode::Poly
                    && !app.sketcher.points.is_empty()
                    && ui.button(if is_de { "Punkt zurück" } else { "Undo Pt" }).clicked()
                {
                    app.sketcher.points.pop();
                }
                if ui.button(if is_de { "Abbrechen" } else { "Cancel" }).clicked() {
                    app.sketcher.stop();
                }
            });
        });
}

fn draw_board_table_page(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
    boards_snapshot: &[railbench_core::types::BaseboardConfig],
    cur_id: &str,
    changed: &mut bool,
) {
    // 1. Active Table Switcher Card
    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut all_enabled = boards_snapshot.iter().any(|b| b.enabled);
            if ui
                .checkbox(
                    &mut all_enabled,
                    if is_de { "Grundplatten aktiv" } else { "Baseboards enabled" },
                )
                .changed()
            {
                app.push_undo();
                if let Some(bs) = app.layout.baseboards.as_mut() {
                    for b in bs.iter_mut() {
                        b.enabled = all_enabled;
                    }
                }
                *changed = true;
            }
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ui
                    .small_button(if is_de { "+ Tisch" } else { "+ Table" })
                    .on_hover_text(if is_de { "Neuen Tisch hinzufügen" } else { "Add a new table" })
                    .clicked()
                {
                    app.push_undo();
                    let new_id = board_tools::add_baseboard(&mut app.layout, &mut app.next_piece_seq);
                    app.active_board_id = Some(new_id);
                    *changed = true;
                }
                if ui
                    .small_button(if is_de { "Dup." } else { "Dup" })
                    .on_hover_text(if is_de { "Tisch duplizieren" } else { "Duplicate table" })
                    .clicked()
                {
                    app.push_undo();
                    if let Some(new_id) =
                        board_tools::duplicate_baseboard(&mut app.layout, cur_id, &mut app.next_piece_seq)
                    {
                        app.active_board_id = Some(new_id);
                        *changed = true;
                    }
                }
                if boards_snapshot.len() > 1
                    && ui
                        .small_button(if is_de { "Entf." } else { "Del" })
                        .on_hover_text(if is_de { "Aktiven Tisch löschen" } else { "Delete active table" })
                        .clicked()
                {
                    app.push_undo();
                    if board_tools::remove_baseboard(&mut app.layout, cur_id) {
                        app.active_board_id = board_tools::ensure_baseboards(&mut app.layout)
                            .first()
                            .and_then(|b| b.id.clone());
                        *changed = true;
                    }
                }
            });

            if boards_snapshot.len() > 1 {
                ui.add_space(4.0);
                let active_label = boards_snapshot
                    .iter()
                    .find(|b| b.id.as_deref() == Some(cur_id))
                    .and_then(|b| b.name.as_deref())
                    .unwrap_or(if is_de { "Tisch" } else { "Table" });
                egui::ComboBox::from_id_salt("board_table_selector")
                    .width(ui.available_width())
                    .selected_text(active_label)
                    .show_ui(ui, |ui| {
                        for b in boards_snapshot {
                            let bid = b.id.as_deref().unwrap_or("board-1");
                            let lbl = format!(
                                "{} ({:.0}×{:.0})",
                                b.name.as_deref().unwrap_or(bid),
                                b.width,
                                b.depth
                            );
                            if ui.selectable_label(bid == cur_id, lbl).clicked() {
                                app.active_board_id = Some(bid.to_string());
                            }
                        }
                    });
            }

            if let Some(bs) = app.layout.baseboards.as_mut() {
                if let Some(board) = bs.iter_mut().find(|b| b.id.as_deref() == Some(cur_id)) {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Name:").size(11.0).color(p.text_sub));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            *changed |= ui
                                .checkbox(&mut board.enabled, if is_de { "Sichtb." } else { "Show" })
                                .on_hover_text(if is_de { "Platte sichtbar" } else { "Table visible" })
                                .changed();
                            let name_buf = board
                                .name
                                .get_or_insert_with(|| if is_de { "Tisch" } else { "Table" }.into());
                            let w = ui.available_width().max(60.0);
                            *changed |= ui
                                .add(egui::TextEdit::singleline(name_buf).desired_width(w))
                                .changed();
                        });
                    });
                }
            }
        });

    ui.add_space(7.0);

    // 2. Shape & Dimensions Card (visual 3x2 shape picker + compact W×D + unified CAD draw bar)
    let mut req_sketch: Option<SketchMode> = None;
    let mut req_fit_tracks = false;
    let mut req_snap_right = false;

    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if is_de { "FORM & MASSE" } else { "SHAPE & SIZE" })
                        .strong()
                        .size(10.5)
                        .color(p.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(if is_de { "An Gleise" } else { "Fit Tracks" })
                        .on_hover_text(if is_de {
                            "Plattengröße automatisch an alle Gleise anpassen"
                        } else {
                            "Automatically fit table size to all tracks"
                        })
                        .clicked()
                    {
                        req_fit_tracks = true;
                    }
                });
            });
            ui.add_space(5.0);

            if let Some(bs) = app.layout.baseboards.as_mut() {
                if let Some(board) = bs.iter_mut().find(|b| b.id.as_deref() == Some(cur_id)) {
                    // 3x2 Visual Shape Picker Grid
                    let cur_shape = board.shape.clone().unwrap_or_else(|| "rect".into());
                    let shapes: &[(&str, &str, &str)] = &[
                        ("rect", "Rechteck", "Rect"),
                        ("l-shape", "L-Form", "L-Shape"),
                        ("u-shape", "U-Form", "U-Shape"),
                        ("t-shape", "T-Form", "T-Shape"),
                        ("triangle", "Dreieck", "Triangle"),
                        ("custom", "Polygon", "Custom"),
                    ];
                    let gap = 5.0;
                    let cell_w = ((ui.available_width() - gap * 2.0) / 3.0).max(56.0);
                    let cell_h = 36.0;
                    for row in shapes.chunks(3) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &(val, de, en) in row {
                                let sel = cur_shape == val;
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(cell_w, cell_h), Sense::click());
                                let fill = if sel {
                                    Color32::from_rgba_unmultiplied(2, 132, 199, 36)
                                } else if resp.hovered() {
                                    p.bg_card_hover
                                } else {
                                    p.bg_sidebar
                                };
                                let st_col = if sel { p.primary } else { p.border_main };
                                ui.painter().rect(
                                    rect,
                                    CornerRadius::same(6),
                                    fill,
                                    Stroke::new(if sel { 1.4 } else { 1.0 }, st_col),
                                    StrokeKind::Inside,
                                );
                                let icon_r = Rect::from_min_size(
                                    Pos2::new(rect.min.x + 5.0, rect.center().y - 10.0),
                                    egui::vec2(20.0, 20.0),
                                );
                                draw_board_shape_icon(
                                    ui.painter(),
                                    icon_r,
                                    val,
                                    if sel { p.primary } else { p.text_sub },
                                );
                                ui.painter().text(
                                    Pos2::new(icon_r.max.x + 4.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    if is_de { de } else { en },
                                    egui::FontId::proportional(10.5),
                                    if sel { p.text_main } else { p.text_sub },
                                );
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    board.shape = Some(val.into());
                                    board_tools::apply_shape_defaults(board);
                                    *changed = true;
                                }
                            }
                        });
                        ui.add_space(4.0);
                    }

                    // Unified CAD Draw / Edit Row
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if is_de { "Zeichnen:" } else { "CAD Draw:" }).size(10.5).color(p.text_sub));
                        if ui.small_button("Poly").on_hover_text(if is_de { "Freies Polygon zeichnen" } else { "Draw custom polygon" }).clicked() {
                            req_sketch = Some(SketchMode::Poly);
                        }
                        if ui.small_button("Rect").on_hover_text(if is_de { "Rechteck aufziehen" } else { "Draw rectangle" }).clicked() {
                            req_sketch = Some(SketchMode::Rect);
                        }
                        if ui.small_button(if is_de { "Eckpunkte" } else { "Edit Pts" }).on_hover_text(if is_de { "Eckpunkte bearbeiten" } else { "Edit polygon vertices" }).clicked() {
                            req_sketch = Some(SketchMode::Edit);
                        }
                    });
                    ui.add_space(5.0);

                    // Compact side-by-side Width x Depth
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if is_de { "B:" } else { "W:" }).size(11.0).color(p.text_sub));
                        *changed |= ui
                            .add(egui::DragValue::new(&mut board.width).range(200.0..=15000.0).speed(20.0).suffix(" mm"))
                            .changed();
                        ui.label(RichText::new("×").color(p.text_muted));
                        ui.label(RichText::new(if is_de { "T:" } else { "D:" }).size(11.0).color(p.text_sub));
                        *changed |= ui
                            .add(egui::DragValue::new(&mut board.depth).range(200.0..=10000.0).speed(20.0).suffix(" mm"))
                            .changed();
                    });

                    // Shape-specific secondary dimensions
                    match board.shape.as_deref().unwrap_or("rect") {
                        "l-shape" => {
                            let ww = board.l_wing_width.get_or_insert(800.0);
                            let wd = board.l_wing_depth.get_or_insert(800.0);
                            ui.horizontal(|ui| {
                                ui.label(if is_de { "Flügel B:" } else { "Wing W:" });
                                *changed |= ui.add(egui::DragValue::new(ww).range(200.0..=10000.0).speed(10.0).suffix(" mm")).changed();
                                ui.label(if is_de { "T:" } else { "D:" });
                                *changed |= ui.add(egui::DragValue::new(wd).range(200.0..=10000.0).speed(10.0).suffix(" mm")).changed();
                            });
                            let side = board.l_side.get_or_insert_with(|| "left".into());
                            ui.horizontal(|ui| {
                                ui.label(if is_de { "Seite:" } else { "Side:" });
                                *changed |= ui.selectable_value(side, "left".into(), if is_de { "Links" } else { "Left" }).changed();
                                *changed |= ui.selectable_value(side, "right".into(), if is_de { "Rechts" } else { "Right" }).changed();
                            });
                        }
                        "u-shape" => {
                            let lw = board.u_left_wing_width.get_or_insert(700.0);
                            let rw = board.u_right_wing_width.get_or_insert(700.0);
                            ui.horizontal(|ui| {
                                ui.label(if is_de { "L:" } else { "Left:" });
                                *changed |= ui.add(egui::DragValue::new(lw).range(200.0..=8000.0).speed(10.0).suffix(" mm")).changed();
                                ui.label(if is_de { "R:" } else { "Right:" });
                                *changed |= ui.add(egui::DragValue::new(rw).range(200.0..=8000.0).speed(10.0).suffix(" mm")).changed();
                            });
                            let bd = board.u_back_depth.get_or_insert(600.0);
                            ui.horizontal(|ui| {
                                ui.label(if is_de { "Rücken T:" } else { "Back D:" });
                                *changed |= ui.add(egui::DragValue::new(bd).range(200.0..=8000.0).speed(10.0).suffix(" mm")).changed();
                            });
                        }
                        "t-shape" => {
                            let td = board.t_bar_depth.get_or_insert(600.0);
                            let sw = board.t_stem_width.get_or_insert(800.0);
                            ui.horizontal(|ui| {
                                ui.label(if is_de { "Kopf T:" } else { "Bar D:" });
                                *changed |= ui.add(egui::DragValue::new(td).range(200.0..=8000.0).speed(10.0).suffix(" mm")).changed();
                                ui.label(if is_de { "Steg B:" } else { "Stem W:" });
                                *changed |= ui.add(egui::DragValue::new(sw).range(200.0..=8000.0).speed(10.0).suffix(" mm")).changed();
                            });
                        }
                        "triangle" => {
                            let ttype = board.triangle_type.get_or_insert_with(|| "corner-tl".into());
                            egui::ComboBox::from_id_salt("board_tri_type")
                                .width(ui.available_width())
                                .selected_text(ttype.as_str())
                                .show_ui(ui, |ui| {
                                    for opt in [
                                        "corner-tl", "corner-tr", "corner-bl", "corner-br",
                                        "iso-top", "iso-bottom", "iso-left", "iso-right",
                                    ] {
                                        if ui.selectable_label(ttype.as_str() == opt, opt).clicked() {
                                            *ttype = opt.into();
                                            *changed = true;
                                        }
                                    }
                                });
                        }
                        "custom" => {
                            let pt_cnt = board.custom_polygon.as_ref().map(|v| v.len()).unwrap_or(0);
                            ui.label(
                                RichText::new(if is_de {
                                    format!("Polygon-Eckpunkte: {pt_cnt}")
                                } else {
                                    format!("Custom vertices: {pt_cnt}")
                                })
                                .size(10.5)
                                .color(p.text_muted),
                            );
                        }
                        _ => {}
                    }

                    ui.add_space(5.0);
                    ui.collapsing(
                        RichText::new(if is_de { "Schnell-Vorlagen" } else { "Quick Size Presets" })
                            .size(10.5)
                            .color(p.text_muted),
                        |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (lbl, shape, w, d) in [
                                    ("180×90", "rect", 1800.0, 900.0),
                                    ("200×100", "rect", 2000.0, 1000.0),
                                    ("240×120", "rect", 2400.0, 1200.0),
                                    ("300×150", "rect", 3000.0, 1500.0),
                                    ("L 260×180", "l-shape", 2600.0, 1800.0),
                                    ("U 320×200", "u-shape", 3200.0, 2000.0),
                                    ("T 280×180", "t-shape", 2800.0, 1800.0),
                                    ("Tri 180", "triangle", 1800.0, 1800.0),
                                ] {
                                    if ui.small_button(lbl).clicked() {
                                        board.shape = Some(shape.into());
                                        board.width = w;
                                        board.depth = d;
                                        board.enabled = true;
                                        board_tools::apply_shape_defaults(board);
                                        *changed = true;
                                    }
                                }
                            });
                        },
                    );
                }
            }
        });

    if let Some(mode) = req_sketch {
        app.is_3d_mode = false;
        app.terrain_brush.set_active(false, None, None);
        app.sketcher.start_table_sketch(&app.layout, mode, Some(cur_id.to_string()), false);
    }
    if req_fit_tracks {
        app.push_undo();
        let layout_copy = app.layout.clone();
        if let Some(bs) = app.layout.baseboards.as_mut() {
            if let Some(bb) = bs.iter_mut().find(|b| b.id.as_deref() == Some(cur_id)) {
                *changed |= board_tools::fit_board_to_tracks(&layout_copy, bb);
            }
        }
    }

    ui.add_space(7.0);

    // 3. Surface & Position Card
    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if is_de { "OBERFLÄCHE & POSITION" } else { "SURFACE & POSITION" })
                    .strong()
                    .size(10.5)
                    .color(p.text_muted),
            );
            ui.add_space(5.0);

            if let Some(bs) = app.layout.baseboards.as_mut() {
                if let Some(board) = bs.iter_mut().find(|b| b.id.as_deref() == Some(cur_id)) {
                    *changed |= draw_board_material_swatches(ui, p, &mut board.style, is_de);
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if is_de { "Ursprung:" } else { "Origin:" }).size(11.0).color(p.text_sub));
                        for (pm, de, en) in [
                            ("center", "Mitte", "Center"),
                            ("top-left", "Oben-L", "Top-Left"),
                            ("custom", "Frei", "Custom"),
                        ] {
                            if ui.selectable_label(board.position_mode == pm, if is_de { de } else { en }).clicked() {
                                board.position_mode = pm.into();
                                *changed = true;
                            }
                        }
                    });
                    if board.position_mode == "custom" {
                        ui.horizontal(|ui| {
                            let cx = board.custom_x.get_or_insert(0.0);
                            ui.label("X:");
                            *changed |= ui.add(egui::DragValue::new(cx).speed(10.0).suffix(" mm")).changed();
                            let cy = board.custom_y.get_or_insert(0.0);
                            ui.label("Y:");
                            *changed |= ui.add(egui::DragValue::new(cy).speed(10.0).suffix(" mm")).changed();
                        });
                    }
                    if boards_snapshot.len() > 1
                        && ui
                            .small_button(if is_de { "Rechts andocken" } else { "Snap Right" })
                            .clicked()
                    {
                        req_snap_right = true;
                    }

                    ui.add_space(4.0);
                    let rot = board.rotation.get_or_insert(0.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Rot:").size(11.0).color(p.text_sub));
                        *changed |= ui.add(egui::DragValue::new(rot).range(-180.0..=180.0).speed(1.0).suffix("°")).changed();
                        if ui.small_button("-45").clicked() { *rot = (*rot - 45.0).clamp(-180.0, 180.0); *changed = true; }
                        if ui.small_button("0").clicked() { *rot = 0.0; *changed = true; }
                        if ui.small_button("+45").clicked() { *rot = (*rot + 45.0).clamp(-180.0, 180.0); *changed = true; }
                    });

                    let cr = board.corner_radius.get_or_insert(12.0);
                    let show_dim = board.show_dimensions.get_or_insert(true);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if is_de { "Ecken:" } else { "Radius:" }).size(11.0).color(p.text_sub));
                        *changed |= ui.add(egui::DragValue::new(cr).range(0.0..=120.0).speed(1.0).suffix(" mm")).changed();
                        *changed |= ui.checkbox(show_dim, if is_de { "Maße" } else { "Dims" }).changed();
                    });
                }
            }
        });

    if req_snap_right {
        if let Some(other) = boards_snapshot.iter().find(|b| b.enabled && b.id.as_deref() != Some(cur_id)) {
            let ob = board_tools::get_baseboard_bounds(other);
            app.push_undo();
            if let Some(bs) = app.layout.baseboards.as_mut() {
                if let Some(bb) = bs.iter_mut().find(|b| b.id.as_deref() == Some(cur_id)) {
                    bb.position_mode = "custom".into();
                    bb.custom_x = Some((ob.x + ob.width).round());
                    bb.custom_y = Some(ob.y.round());
                    *changed = true;
                }
            }
        }
    }

    // 4. Background Image Card (cleanly placed at bottom of Table sub-view, no longer nested in Sub-Plates)
    let prev_bg = app.layout.background_image.clone();
    let bg_action = crate::canvas2d::bg_image::draw_background_image_panel(
        ui,
        is_de,
        &mut app.layout.background_image,
        boards_snapshot,
        &mut app.bg_image_runtime,
        &mut app.status_message,
    );
    match bg_action {
        crate::canvas2d::bg_image::BgImagePanelAction::ModifiedDiscrete => {
            let new_bg = app.layout.background_image.clone();
            app.layout.background_image = prev_bg;
            app.push_undo();
            app.layout.background_image = new_bg;
            app.mark_layout_dirty();
        }
        crate::canvas2d::bg_image::BgImagePanelAction::ModifiedContinuous => {
            app.mark_layout_dirty();
        }
        crate::canvas2d::bg_image::BgImagePanelAction::StartCalibration => {
            app.is_3d_mode = false;
        }
        crate::canvas2d::bg_image::BgImagePanelAction::None => {}
    }
}

fn draw_board_subplates_page(
    ui: &mut egui::Ui,
    app: &mut RailbenchApp,
    p: crate::theme::RailbenchPalette,
    is_de: bool,
    boards_snapshot: &[railbench_core::types::BaseboardConfig],
    cur_id: &str,
    changed: &mut bool,
) {
    Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.checkbox(
                &mut app.show_wood_plates,
                if is_de {
                    "Holzplatten anzeigen (2D/3D)"
                } else {
                    "Show Wood Plates (2D/3D)"
                },
            );
            if ui
                .checkbox(&mut app.show_plate_names, if is_de { "Plattennamen anzeigen" } else { "Show Plate Names" })
                .changed()
            {
                app.save_current_settings();
            }
            ui.add_space(4.0);

            let ref_board = boards_snapshot
                .iter()
                .find(|b| b.id.as_deref() == Some(cur_id))
                .or_else(|| boards_snapshot.first())
                .cloned();
            let mut plate_sketch_req: Option<(String, String, Option<String>, SketchMode, bool)> = None;
            // Plate clicked in this list -> highlighted in the 2D plan (like a selected track)
            let selected_plate = app.selected_plate.clone();
            let mut select_plate_req: Option<(String, String)> = None;

            if let Some(layers) = app.layout.layers.as_mut() {
                for layer in layers.iter_mut() {
                    let lid = layer.id.clone();
                    let h = layer.height_mm.unwrap_or(0.0);
                    egui::CollapsingHeader::new(
                        RichText::new(format!("{} ({h:.0} mm)", layer.name)).strong().size(11.5),
                    )
                    .id_salt(format!("subplate_layer_{lid}"))
                    .default_open(true)
                    .show(ui, |ui| {
                        let mode = layer.wood_plate_mode.get_or_insert_with(|| {
                            if h.abs() < 1e-6 { "table".into() } else { "none".into() }
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if is_de { "Modus:" } else { "Mode:" }).size(10.5).color(p.text_sub));
                            for (mv, de, en) in [
                                ("table", "Tisch", "Table"),
                                ("tight", "Trasse", "Trackbed"),
                                ("none", "Keine", "None"),
                            ] {
                                if ui.selectable_label(mode.as_str() == mv, if is_de { de } else { en }).clicked() {
                                    *mode = mv.into();
                                    *changed = true;
                                }
                            }
                        });

                        let thick = layer.wood_plate_thickness_mm.get_or_insert(12.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if is_de { "Stärke:" } else { "Thick:" }).size(10.5).color(p.text_sub));
                            *changed |= ui
                                .add(egui::DragValue::new(thick).range(3.0..=40.0).speed(0.5).suffix(" mm"))
                                .changed();
                        });

                        let lstyle = layer.wood_plate_style.get_or_insert_with(|| "plywood".into());
                        *changed |= draw_board_material_swatches(ui, p, lstyle, is_de);

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button(if is_de { "+ Platte" } else { "+ Plate" }).clicked() {
                                if let Some(ref tb) = ref_board {
                                    let cnt = layer.plates.as_ref().map(|v| v.len()).unwrap_or(0) + 1;
                                    let plate_name = if is_de {
                                        format!("Platte {cnt}")
                                    } else {
                                        format!("Plate {cnt}")
                                    };
                                    let np = board_tools::make_layer_plate(tb, layer, plate_name, &mut app.next_piece_seq);
                                    layer.plates.get_or_insert_with(Vec::new).push(np);
                                    board_tools::sync_wood_mode(layer);
                                    *changed = true;
                                }
                            }
                            if ui.small_button(if is_de { "Poly zeichnen" } else { "Sketch Poly" }).clicked() {
                                plate_sketch_req = Some((lid.clone(), cur_id.to_string(), None, SketchMode::Poly, true));
                            }
                            if ui.small_button(if is_de { "Rechteck" } else { "Rect Plate" }).clicked() {
                                plate_sketch_req = Some((lid.clone(), cur_id.to_string(), None, SketchMode::Rect, true));
                            }
                        });

                        let mut del_plate_idx: Option<usize> = None;
                        if let Some(plates) = layer.plates.as_mut() {
                            for (pi, plate) in plates.iter_mut().enumerate() {
                                let pid = plate.id.clone();
                                let is_sel = selected_plate
                                    .as_ref()
                                    .is_some_and(|(l, p)| *l == lid && *p == pid);
                                ui.add_space(2.0);
                                let block = Frame::new()
                                    .fill(if is_sel {
                                        egui::Color32::from_rgba_unmultiplied(56, 189, 248, 34)
                                    } else {
                                        egui::Color32::TRANSPARENT
                                    })
                                    .stroke(Stroke::new(
                                        if is_sel { 1.4_f32 } else { 1.0_f32 },
                                        if is_sel { egui::Color32::from_rgb(56, 189, 248) } else { p.border_main },
                                    ))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::same(5))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let pname = plate.name.get_or_insert_with(|| pid.clone());
                                        *changed |= ui.add(egui::TextEdit::singleline(pname).desired_width(105.0)).changed();
                                        if ui.small_button(if is_de { "Wie Tisch" } else { "Fit" }).clicked() {
                                            if let Some(ref tb) = ref_board {
                                                board_tools::copy_board_shape_to_plate(tb, plate);
                                                *changed = true;
                                            }
                                        }
                                        if ui.small_button(if is_de { "Bearb." } else { "Edit" }).clicked() {
                                            plate_sketch_req = Some((lid.clone(), cur_id.to_string(), Some(pid.clone()), SketchMode::Edit, false));
                                        }
                                        if ui.small_button(if is_de { "Entf." } else { "Del" }).clicked() {
                                            del_plate_idx = Some(pi);
                                        }
                                    });
                                    let pshape = plate.shape.get_or_insert_with(|| "rect".into()).clone();
                                    ui.horizontal(|ui| {
                                        ui.label(if is_de { "Form:" } else { "Shape:" });
                                        egui::ComboBox::from_id_salt(format!("plate_shape_{pid}"))
                                            .width(105.0)
                                            .selected_text(pshape.as_str())
                                            .show_ui(ui, |ui| {
                                                for s in ["rect", "l-shape", "u-shape", "t-shape", "triangle", "custom"] {
                                                    if ui.selectable_label(pshape.as_str() == s, s).clicked() {
                                                        plate.shape = Some(s.into());
                                                        board_tools::apply_plate_shape_defaults(plate);
                                                        *changed = true;
                                                    }
                                                }
                                            });
                                        if ui.small_button(if is_de { "Neu zeichnen" } else { "Redraw" }).clicked() {
                                            plate_sketch_req = Some((lid.clone(), cur_id.to_string(), Some(pid.clone()), SketchMode::Poly, false));
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label(if is_de { "B:" } else { "W:" });
                                        *changed |= ui.add(egui::DragValue::new(&mut plate.width).range(100.0..=15000.0).speed(10.0)).changed();
                                        ui.label(if is_de { "T:" } else { "D:" });
                                        *changed |= ui.add(egui::DragValue::new(&mut plate.depth).range(100.0..=10000.0).speed(10.0)).changed();
                                    });
                                    ui.horizontal(|ui| {
                                        let px = plate.x.get_or_insert(0.0);
                                        ui.label("X:");
                                        *changed |= ui.add(egui::DragValue::new(px).speed(10.0)).changed();
                                        let py = plate.y.get_or_insert(0.0);
                                        ui.label("Y:");
                                        *changed |= ui.add(egui::DragValue::new(py).speed(10.0)).changed();
                                        let pt = plate.thickness_mm.get_or_insert(12.0);
                                        ui.label(if is_de { "St:" } else { "T:" });
                                        *changed |= ui.add(egui::DragValue::new(pt).range(3.0..=40.0).speed(0.5)).changed();
                                    });
                                    })
                                    .response;
                                // Any click inside the block (also on its fields) marks the plate
                                if ui.rect_contains_pointer(block.rect) && ui.input(|i| i.pointer.primary_clicked()) {
                                    select_plate_req = Some((lid.clone(), pid.clone()));
                                }
                                if !is_sel && ui.rect_contains_pointer(block.rect) {
                                    ui.painter().rect_stroke(
                                        block.rect,
                                        CornerRadius::same(6),
                                        Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(56, 189, 248, 120)),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            }
                        }
                        if let Some(di) = del_plate_idx {
                            if let Some(plates) = layer.plates.as_mut() {
                                plates.remove(di);
                            }
                            board_tools::sync_wood_mode(layer);
                            *changed = true;
                        }
                    });
                }
            }

            if let Some(sel) = select_plate_req {
                app.selected_plate = Some(sel);
            }
            // Forget the highlight when the plate no longer exists (deleted / undo)
            if let Some((sl, sp)) = app.selected_plate.clone() {
                let exists = app
                    .layout
                    .layers
                    .as_ref()
                    .and_then(|ls| ls.iter().find(|l| l.id == sl))
                    .and_then(|l| l.plates.as_ref())
                    .is_some_and(|ps| ps.iter().any(|p| p.id == sp));
                if !exists {
                    app.selected_plate = None;
                }
            }

            if let Some((lid, bid, pid, mode, create_new)) = plate_sketch_req {
                if let Some(pid) = pid.clone() {
                    app.selected_plate = Some((lid.clone(), pid));
                }
                app.is_3d_mode = false;
                app.terrain_brush.set_active(false, None, None);
                app.sketcher.start_plate_sketch(&app.layout, mode, lid, bid, pid, create_new);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_tab_does_not_grow_left_sidebar_width_across_frames() {
        let mut app = crate::RailbenchApp::default();
        app.lang = crate::i18n::Lang::De;
        app.sidebar_tab = SidebarTab::Board;
        app.app_settings.left_sidebar_width = Some(280.0);
        let ctx = egui::Context::default();
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new(LEFT_SIDEBAR_MIN_W_KEY), 260.0_f32);
            d.insert_temp(egui::Id::new(SIDEBAR_TABS_IN_LEFT_PANEL_KEY), true);
        });
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        for _ in 0..6 {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            let _ = ctx.run(raw, |c| draw_left_sidebar(c, &mut app));
        }
        let actual_w = ctx
            .data(|d| d.get_temp::<f32>(egui::Id::new(LEFT_SIDEBAR_ACTUAL_W_KEY)))
            .expect("sidebar actual width recorded");
        assert!(
            actual_w <= 284.0,
            "Platte tab unexpectedly expanded left sidebar from 280.0 to {actual_w}"
        );
    }
}
