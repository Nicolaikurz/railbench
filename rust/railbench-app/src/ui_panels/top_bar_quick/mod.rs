use super::*;

mod center_controls;
mod right_controls;

fn tb_icon(
    ui: &mut egui::Ui,
    p: &crate::theme::RailbenchPalette,
    icon: Icon,
    active: bool,
    tip: &str,
) -> bool {
    icon_button_sized(
        ui,
        icon,
        egui::vec2(30.0, TB_H),
        active,
        p.toolbar_btn,
        p.primary_hover,
        p.primary,
        Color32::WHITE,
        tip,
    )
    .clicked()
}

fn seg_bg(
    p: &crate::theme::RailbenchPalette,
    hovered: bool,
    active: bool,
) -> Color32 {
    if active {
        if hovered {
            Color32::from_rgb(3, 120, 182)
        } else {
            p.primary_hover
        }
    } else if hovered {
        p.toolbar_btn_hover
    } else {
        p.toolbar_btn
    }
}

pub(super) fn draw_quick_toolbar(ctx: &egui::Context, app: &mut RailbenchApp) {
    let t = tr(app.lang);
    let p = palette(app.dark_mode);
    // =========================================================================
    //  LINE 2: Actions Row (Sidebar Register Tabs left | Tools center | DE/Collab/Theme/Layers right)
    //  Matches src/ui/toolbar.ts toolbar-actions-row
    // =========================================================================
    let qt_resp = egui::TopBottomPanel::top("quick_toolbar")
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(p.bg_toolbar)
                .inner_margin(Margin::symmetric(10, 5))
                .stroke(Stroke::NONE),
        )
        .show(ctx, |ui| {
            style_toolbar_ui(ui, p);
            // Every button, menu button, combo box and toggle in this row gets the same height.
            ui.spacing_mut().interact_size.y = TB_H;
            ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
            ui.horizontal(|ui| {
                // Determine whether the 6 sidebar tabs fit in Row 2 without colliding with the
                // right-aligned utility buttons. When too narrow, move them into the left sidebar header.
                let sidebar_tab_specs = [
                    (SidebarTab::Tracks, t.tab_tracks, DE.tab_tracks, EN.tab_tracks),
                    (SidebarTab::Roads, t.tab_roads, DE.tab_roads, EN.tab_roads),
                    (SidebarTab::Models, t.tab_models, DE.tab_models, EN.tab_models),
                    (SidebarTab::Terrain, t.tab_terrain, DE.tab_terrain, EN.tab_terrain),
                    (SidebarTab::Board, t.tab_board, DE.tab_board, EN.tab_board),
                    (SidebarTab::Bom, t.tab_bom, DE.tab_bom, EN.tab_bom),
                ];
                let tab_pad_x = 6.0_f32;
                let tabs_exact_w: f32 = sidebar_tab_specs
                    .iter()
                    .map(|&(_, _, de_lbl, en_lbl)| {
                        stable_text_width(ui, de_lbl, en_lbl, Some(11.5), true) + tab_pad_x * 2.0
                    })
                    .sum::<f32>()
                    + (sidebar_tab_specs.len().saturating_sub(1) as f32) * 2.0
                    + 20.0;
                let tabs_min_w = tabs_exact_w.ceil().clamp(260.0, 520.0);

                let avail_w = ui.available_width();
                let prev_in_sidebar = ctx
                    .data(|d| d.get_temp::<bool>(egui::Id::new(SIDEBAR_TABS_IN_LEFT_PANEL_KEY)))
                    .unwrap_or(false);
                let prev_tools_and_right_w = ctx
                    .data(|d| d.get_temp::<f32>(egui::Id::new(TOOLBAR_TOOLS_AND_RIGHT_W_KEY)))
                    .unwrap_or(1050.0);
                let est_sidebar_w = ctx
                    .data(|d| d.get_temp::<f32>(egui::Id::new(LEFT_SIDEBAR_ACTUAL_W_KEY)))
                    .or(app.app_settings.left_sidebar_width)
                    .unwrap_or(tabs_min_w)
                    .clamp(tabs_min_w, 520.0);
                let needed_with_tabs = est_sidebar_w + prev_tools_and_right_w + 14.0;
                let tabs_in_sidebar = if prev_in_sidebar {
                    avail_w < needed_with_tabs + 14.0
                } else {
                    avail_w < needed_with_tabs
                };
                ctx.data_mut(|d| {
                    d.insert_temp(egui::Id::new(SIDEBAR_TABS_IN_LEFT_PANEL_KEY), tabs_in_sidebar);
                });

                if !tabs_in_sidebar {
                    // Sidebar Register Tabs (aligned above left sidebar, matching #toolbar-sidebar-tabs)
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.spacing_mut().button_padding = egui::vec2(tab_pad_x, 3.0);
                    let mut tabs_right_x = ui.cursor().left();
                    for (tab, lbl, de_lbl, en_lbl) in sidebar_tab_specs {
                        let active = app.sidebar_tab == tab;
                        let fill = if active { p.primary_hover } else { Color32::TRANSPARENT };
                        let txt_col = if active { Color32::WHITE } else { Color32::from_rgb(148, 163, 184) };
                        let tab_w = stable_text_width(ui, de_lbl, en_lbl, Some(11.5), true)
                            + ui.spacing().button_padding.x * 2.0;
                        let mut resp = ui.add(
                            egui::Button::new(RichText::new(lbl).strong().size(11.5).color(txt_col))
                                .fill(fill)
                                .stroke(if active {
                                    Stroke::new(1.0_f32, p.primary)
                                } else {
                                    Stroke::NONE
                                })
                                .min_size(egui::vec2(tab_w, TB_H))
                                .corner_radius(CornerRadius::same(5)),
                        );
                        let tab_key = match tab {
                            SidebarTab::Tracks => Some(app.app_settings.effective_key(crate::KeyAction::TabTracks)),
                            SidebarTab::Roads => Some(app.app_settings.effective_key(crate::KeyAction::TabRoads)),
                            SidebarTab::Models => Some(app.app_settings.effective_key(crate::KeyAction::TabModels)),
                            _ => None,
                        };
                        if let Some(k) = tab_key {
                            resp = resp.on_hover_text(format!("{lbl} ({k})"));
                        }
                        tabs_right_x = resp.rect.right();
                        if resp.clicked() {
                            app.sidebar_tab = tab;
                        }
                    }
                    ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let required_sidebar_w = (tabs_right_x + 10.0).ceil().clamp(260.0, 520.0);
                    ctx.data_mut(|d| {
                        d.insert_temp(egui::Id::new(LEFT_SIDEBAR_MIN_W_KEY), required_sidebar_w);
                    });
                    let cur_sidebar_w = ctx
                        .data(|d| d.get_temp::<f32>(egui::Id::new(LEFT_SIDEBAR_ACTUAL_W_KEY)))
                        .or(app.app_settings.left_sidebar_width)
                        .unwrap_or(required_sidebar_w)
                        .clamp(required_sidebar_w, 520.0);
                    // egui::Ui::separator() allocates 6px wide and paints its vertical line at start_x + 3.0.
                    let align_gap = (cur_sidebar_w - 3.0 - ui.cursor().left()).max(0.0);
                    if align_gap > 0.0 {
                        ui.add_space(align_gap);
                    }
                    ui.separator();
                } else {
                    ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ctx.data_mut(|d| {
                        d.insert_temp(egui::Id::new(LEFT_SIDEBAR_MIN_W_KEY), 260.0_f32);
                    });
                }

                let tools_start_x = ui.cursor().left();
                center_controls::draw_quick_file_and_undo(ui, app, &p, t);
                center_controls::draw_snap_measure_and_cad(ui, app, &p, t);
                center_controls::draw_rotation_controls(ui, app, &p, t);
                center_controls::draw_view_and_power_controls(ui, app, &p, t);
                right_controls::draw_cab_and_3d_toggles(ui, app, &p);
                let tools_w = (ui.cursor().left() - tools_start_x).max(0.0);
                let right_w = right_controls::draw_right_utility_buttons(ui, app, &p, t);
                ctx.data_mut(|d| {
                    d.insert_temp(
                        egui::Id::new(TOOLBAR_TOOLS_AND_RIGHT_W_KEY),
                        tools_w + right_w,
                    );
                });
            });
        });
    let bottom_line_col = if app.dark_mode {
        p.border_main
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 95)
    };
    let r = qt_resp.response.rect;
    ctx.layer_painter(qt_resp.response.layer_id).hline(
        r.x_range(),
        r.bottom(),
        Stroke::new(1.0_f32, bottom_line_col),
    );
}
