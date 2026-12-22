mod tabs_advanced;
mod tabs_basics;
mod widgets;

use super::*;
use crate::theme::RailbenchPalette;
use egui::text::LayoutJob;

#[derive(Clone, Copy)]
struct HelpCard {
    title: &'static str,
    body: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GuideImage {
    Layout,
    Toolbar,
    Selection,
    ContextMenu,
    HeightRamp,
    BrandEmblem,
}

impl GuideImage {
    #[cfg(test)]
    const ALL: [Self; 6] = [
        Self::Layout,
        Self::Toolbar,
        Self::Selection,
        Self::ContextMenu,
        Self::HeightRamp,
        Self::BrandEmblem,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Layout => "help_guide_layout",
            Self::Toolbar => "help_guide_toolbar",
            Self::Selection => "help_guide_selection",
            Self::ContextMenu => "help_guide_context_menu",
            Self::HeightRamp => "help_guide_height_ramp",
            Self::BrandEmblem => "help_brand_emblem",
        }
    }

    fn png_bytes(self) -> &'static [u8] {
        match self {
            Self::Layout => include_bytes!("../../../assets/help/guide-layout.png"),
            Self::Toolbar => include_bytes!("../../../assets/help/guide-toolbar.png"),
            Self::Selection => include_bytes!("../../../assets/help/guide-selection.png"),
            Self::ContextMenu => include_bytes!("../../../assets/help/guide-context-menu.png"),
            Self::HeightRamp => include_bytes!("../../../assets/help/height-ramp-panel.png"),
            Self::BrandEmblem => include_bytes!("../../../assets/help/brand-emblem.png"),
        }
    }

    fn max_display_width(self) -> f32 {
        match self {
            Self::Layout | Self::Toolbar => f32::INFINITY,
            Self::Selection => 620.0,
            Self::ContextMenu => 290.0,
            Self::HeightRamp => 340.0,
            Self::BrandEmblem => 128.0,
        }
    }
}

const HELP_TAB_LABELS_DE: [&str; 12] = [
    "Erste Schritte",
    "Bildanleitung",
    "Ebenen & Hoehen",
    "Ebenen-Druck",
    "Spannungs-Simulation",
    "Tisch & Platte",
    "3D-Ansicht",
    "Multi-User & Server",
    "Tastaturkuerzel",
    "Gleiskatalog (JSON)",
    "Über Railbench & Gleise",
    "Lizenz (GNU GPLv3)",
];

const HELP_TAB_LABELS_EN: [&str; 12] = [
    "Getting Started",
    "Visual Guide",
    "Layers & Heights",
    "Layer Printing",
    "Voltage Simulation",
    "Table & Baseboard",
    "3D View",
    "Multi-User & Server",
    "Keyboard Shortcuts",
    "Track Catalog (JSON)",
    "About & Systems",
    "License (GNU GPLv3)",
];

const GNU_GPL_V3_LICENSE: &str = include_str!("../../../../../LICENSE");

const EXAMPLE_H0_CATALOG_JSON: &str = r#"{
  "id": "custom-h0-example",
  "name": "Muster-Gleiskatalog H0 (Beispiel)",
  "manufacturer": "Railbench",
  "system": "H0-Universal",
  "scale": "H0",
  "gauge": 16.5,
  "hasRoadbed": true,
  "conductors": 2,
  "description": "Vollstaendiger Beispiel-Gleiskatalog fuer Spur H0 (16,5 mm) mit allen 17 unterstuetzten Gleistypen.",
  "entries": [
    { "id": "EX-101", "name": "Gerades Gleis 188,3 mm", "nameEn": "Straight Track 188.3 mm", "kind": "straight", "category": "Geraden", "length": 188.3, "gauge": 16.5 },
    { "id": "EX-201", "name": "Gebogenes Gleis R1 / 30°", "nameEn": "Curved Track R1 / 30 deg", "kind": "curve", "category": "Boegen", "radius": 360, "angle": 30, "gauge": 16.5 },
    { "id": "EX-301", "name": "Weiche links 24,3°", "nameEn": "Turnout Left 24.3 deg", "kind": "turnout-left", "category": "Weichen", "length": 188.3, "branchRadius": 437.5, "branchAngle": 24.3, "gauge": 16.5 },
    { "id": "EX-302", "name": "Weiche rechts 24,3°", "nameEn": "Turnout Right 24.3 deg", "kind": "turnout-right", "category": "Weichen", "length": 188.3, "branchRadius": 437.5, "branchAngle": 24.3, "gauge": 16.5 },
    { "id": "EX-311", "name": "Bogenweiche links R1/R2", "nameEn": "Curved Turnout Left R1/R2", "kind": "curved-turnout-left", "category": "Weichen", "radius": 360, "angle": 30, "branchRadius": 437.5, "branchAngle": 30, "gauge": 16.5 },
    { "id": "EX-312", "name": "Bogenweiche rechts R1/R2", "nameEn": "Curved Turnout Right R1/R2", "kind": "curved-turnout-right", "category": "Weichen", "radius": 360, "angle": 30, "branchRadius": 437.5, "branchAngle": 30, "gauge": 16.5 },
    { "id": "EX-321", "name": "Dreiwegweiche 24,3°", "nameEn": "Three-Way Turnout 24.3 deg", "kind": "three-way", "category": "Weichen", "length": 188.3, "branchRadius": 437.5, "branchAngle": 24.3, "gauge": 16.5 },
    { "id": "EX-331", "name": "Doppelkreuzungsweiche (DKW) 12,1°", "nameEn": "Double Slip Switch 12.1 deg", "kind": "double-slip", "category": "Weichen", "length": 188.3, "branchRadius": 1114.6, "branchAngle": 12.1, "angle": 12.1, "gauge": 16.5 },
    { "id": "EX-401", "name": "Kreuzung 24,3°", "nameEn": "Crossing 24.3 deg", "kind": "crossing", "category": "Kreuzungen", "length": 188.3, "angle": 24.3, "gauge": 16.5 },
    { "id": "EX-501", "name": "Elektrisches Entkupplungsgleis 94,2 mm", "nameEn": "Electric Uncoupler Track 94.2 mm", "kind": "uncoupler", "category": "Zubehoer", "length": 94.2, "gauge": 16.5 },
    { "id": "EX-502", "name": "Prellbockgleis 77,5 mm", "nameEn": "Buffer Stop Track 77.5 mm", "kind": "buffer-stop", "category": "Zubehoer", "length": 77.5, "gauge": 16.5, "localConnectors": [{ "x": 0, "y": 0, "angle": 180 }] },
    { "id": "EX-503", "name": "Stromeinspeisegleis 188,3 mm", "nameEn": "Power Feeder Track 188.3 mm", "kind": "feeder", "category": "Zubehoer", "length": 188.3, "gauge": 16.5 },
    { "id": "EX-504", "name": "Isolier- / Trenngleis 188,3 mm", "nameEn": "Isolating Track 188.3 mm", "kind": "isolating", "category": "Zubehoer", "length": 188.3, "gauge": 16.5 },
    { "id": "EX-601", "name": "Flexgleis 900 mm", "nameEn": "Flex Track 900 mm", "kind": "flex", "category": "Geraden", "length": 900, "gauge": 16.5 },
    { "id": "EX-701", "name": "Drehscheibe 23 m (378 mm)", "nameEn": "Turntable 23 m (378 mm)", "kind": "turntable", "category": "Zubehoer", "length": 378, "radius": 189, "gauge": 16.5 },
    { "id": "EX-702", "name": "Schiebebuehne 360 mm", "nameEn": "Transfer Table 360 mm", "kind": "transfer-table", "category": "Zubehoer", "length": 360, "width": 420, "gauge": 16.5 },
    { "id": "EX-801", "name": "Boeschungsendstueck 16,5 mm", "nameEn": "Roadbed End Piece 16.5 mm", "kind": "accessory", "category": "Zubehoer", "length": 16.5, "gauge": 16.5, "localConnectors": [{ "x": 0, "y": 0, "angle": 180 }] }
  ]
}"#;

use widgets::*;

pub(super) fn draw_help_dialog(ctx: &egui::Context, app: &mut RailbenchApp) {
    let is_de = app.lang == Lang::De;
    let p = palette(app.dark_mode);
    let surface = surface_color(app.dark_mode);
    let mut open = app.show_help_dialog;
    let mut open_keymap = false;
    let screen_rect = ctx.screen_rect();

    // Dark translucent overlay matching #help-modal (.rb-modal-overlay)
    egui::Area::new(egui::Id::new("railbench_help_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let (bg_rect, bg_resp) = ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
            ui.painter().rect_filled(
                bg_rect,
                0.0,
                Color32::from_rgba_unmultiplied(15, 23, 42, if app.dark_mode { 175 } else { 150 }),
            );
            if bg_resp.clicked() {
                open = false;
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        open = false;
    }

    let modal_w = 900.0_f32.min((screen_rect.width() * 0.96).max(460.0));
    let modal_h = 640.0_f32.min((screen_rect.height() * 0.90).max(380.0));
    let modal_frame = Frame::new()
        .fill(p.bg_card)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(0))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .shadow(egui::Shadow {
            offset: [0, 14],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(if app.dark_mode { 165 } else { 85 }),
        });

    let header_h = 46.0_f32;
    let footer_h = 48.0_f32;
    let body_h = (modal_h - header_h - footer_h).max(220.0);

    let win_resp = egui::Window::new("Railbench Help")
        .id(egui::Id::new("railbench_help_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([modal_w, modal_h])
        .frame(modal_frame)
        .show(ctx, |ui| {
            ui.set_width(modal_w);
            ui.set_height(modal_h);
            ui.spacing_mut().item_spacing.y = 0.0;

            // --- Modal Header (.rb-modal-header) ---
            let modal_title = if is_de {
                "Railbench - Benutzerhandbuch & Funktionsuebersicht"
            } else {
                "Railbench - User & Feature Guide"
            };
            let hdr_inner_w = (modal_w - 36.0).max(200.0);
            let close_w = 26.0_f32;
            let title_w = (hdr_inner_w - close_w - 8.0).max(120.0);
            let hdr_resp = Frame::new()
                .fill(p.bg_toolbar)
                .corner_radius(CornerRadius {
                    nw: 10,
                    ne: 10,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(18, 10))
                .show(ui, |ui| {
                    crate::theme::style_toolbar_ui(ui, p);
                    ui.set_width(hdr_inner_w);
                    ui.allocate_ui_with_layout(
                        egui::vec2(hdr_inner_w, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(hdr_inner_w);
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.allocate_ui_with_layout(
                                egui::vec2(title_w, 26.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    if let Some(tex) = get_or_load_guide_texture(ctx, GuideImage::BrandEmblem) {
                                        ui.image((tex.id(), egui::vec2(24.0, 24.0)));
                                        ui.add_space(4.0);
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(modal_title)
                                                .strong()
                                                .size(15.0)
                                                .color(Color32::WHITE),
                                        )
                                        .truncate(),
                                    );
                                    ui.add_space(4.0);
                                    Frame::new()
                                        .fill(p.primary_hover)
                                        .corner_radius(CornerRadius::same(5))
                                        .inner_margin(Margin::symmetric(7, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(crate::version::APP_VERSION_TAG)
                                                    .strong()
                                                    .size(11.0)
                                                    .color(Color32::WHITE),
                                            );
                                        });
                                },
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (close_r, close_resp) =
                                    ui.allocate_exact_size(egui::vec2(close_w, 24.0), egui::Sense::click());
                                if close_resp.hovered() {
                                    ui.painter().rect_filled(
                                        close_r,
                                        CornerRadius::same(6),
                                        Color32::from_rgb(220, 38, 38),
                                    );
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                crate::icons::paint_icon(
                                    ui.painter(),
                                    close_r.shrink2(egui::vec2(6.0, 5.0)),
                                    Icon::WinClose,
                                    if close_resp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(226, 232, 240)
                                    },
                                );
                                if close_resp
                                    .on_hover_text(if is_de { "Hilfe schliessen (Esc)" } else { "Close Help (Esc)" })
                                    .clicked()
                                {
                                    open = false;
                                }
                            });
                        },
                    );
                });
            let hr = hdr_resp.response.rect;
            ui.painter().hline(
                hr.x_range(),
                hr.bottom(),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 38)),
            );

            // --- Split Layout (.help-modal-layout): Left Nav Sidebar + Right Content Area ---
            let nav_w = 220.0_f32.min((modal_w * 0.30).max(150.0));
            let content_w = (modal_w - nav_w).max(260.0);
            let nav_inner_w = (nav_w - 16.0).max(120.0);
            let nav_scroll_h = (body_h - 24.0).max(120.0);
            let content_inner_w = (content_w - 48.0).max(180.0);
            let content_scroll_h = (body_h - 40.0).max(120.0);
            ui.allocate_ui_with_layout(
                egui::vec2(modal_w, body_h),
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                    // Left Nav Sidebar (.help-nav-sidebar)
                    let nav_resp = ui.allocate_ui_with_layout(
                        egui::vec2(nav_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            Frame::new()
                                .fill(surface)
                                .inner_margin(Margin::symmetric(8, 12))
                                .show(ui, |ui| {
                                    ui.set_width(nav_inner_w);
                                    ui.set_height(nav_scroll_h);
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    let labels = if is_de { &HELP_TAB_LABELS_DE } else { &HELP_TAB_LABELS_EN };
                                    egui::ScrollArea::vertical()
                                        .id_salt("help_nav_sidebar_scroll")
                                        .max_width(nav_inner_w)
                                        .max_height(nav_scroll_h)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.with_layout(
                                                egui::Layout::top_down_justified(egui::Align::LEFT),
                                                |ui| {
                                                    ui.visuals_mut().widgets.hovered.weak_bg_fill = p.bg_card;
                                                    ui.visuals_mut().widgets.hovered.bg_fill = p.bg_card;
                                                    for (idx, lbl) in labels.iter().enumerate() {
                                                        let active = app.help_tab as usize == idx;
                                                        let btn = egui::Button::new(
                                                            RichText::new(*lbl)
                                                                .strong()
                                                                .size(12.5)
                                                                .color(if active { Color32::WHITE } else { p.text_sub }),
                                                        )
                                                        .fill(if active { p.primary_hover } else { Color32::TRANSPARENT })
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(CornerRadius::same(6))
                                                        .min_size(egui::vec2((nav_w - 22.0).max(100.0), 32.0));
                                                        let resp = ui.add(btn);
                                                        if resp.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        if resp.clicked() {
                                                            app.help_tab = idx as u8;
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                });
                        },
                    );
                    let nr = nav_resp.response.rect;
                    ui.painter()
                        .vline(nr.right(), nr.y_range(), Stroke::new(1.0_f32, p.border_main));

                    // Right Content Area (.help-content-area)
                    ui.allocate_ui_with_layout(
                        egui::vec2(content_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            Frame::new()
                                .fill(p.bg_card)
                                .inner_margin(Margin::symmetric(24, 20))
                                .show(ui, |ui| {
                                    ui.set_width(content_inner_w);
                                    ui.set_height(content_scroll_h);
                                    ui.spacing_mut().item_spacing.y = 6.0;
                                    egui::ScrollArea::vertical()
                                        .id_salt(("help_content_scroll", app.help_tab))
                                        .max_width(content_inner_w)
                                        .max_height(content_scroll_h)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                                ui.set_width((content_inner_w - 14.0).max(160.0));
                                                render_help_tab_content(
                                                    ui,
                                                    ctx,
                                                    app,
                                                    p,
                                                    is_de,
                                                    &mut open_keymap,
                                                );
                                            });
                                        });
                                });
                        },
                    );
                },
            );

            // --- Modal Footer (.rb-modal-footer) ---
            let ftr_inner_w = (modal_w - 36.0).max(200.0);
            let close_btn_w = 138.0_f32;
            let tip_w = (ftr_inner_w - close_btn_w - 12.0).max(100.0);
            let ftr_resp = Frame::new()
                .fill(surface)
                .corner_radius(CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 10,
                    se: 10,
                })
                .inner_margin(Margin::symmetric(18, 10))
                .show(ui, |ui| {
                    ui.set_width(ftr_inner_w);
                    let tip = if is_de {
                        "Tipp: Druecken Sie jederzeit **F1** fuer diese Hilfe oder **M** bei gewaehlten Gleisen fuer Hoehen & Rampen."
                    } else {
                        "Tip: Press **F1** anywhere to open this guide, or **M** when tracks are selected for elevation & ramps."
                    };
                    ui.allocate_ui_with_layout(
                        egui::vec2(ftr_inner_w, 28.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(ftr_inner_w);
                            ui.spacing_mut().item_spacing.x = 12.0;
                            ui.allocate_ui_with_layout(
                                egui::vec2(tip_w, 28.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(tip_w);
                                    rich_label(ui, p, tip, 11.5);
                                },
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let close_lbl = if is_de { "Handbuch schliessen" } else { "Close Guide" };
                                let btn = egui::Button::new(RichText::new(close_lbl).strong().size(12.5).color(Color32::WHITE))
                                    .fill(p.primary_hover)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(egui::vec2(close_btn_w, 28.0));
                                if ui.add(btn).clicked() {
                                    open = false;
                                }
                            });
                        },
                    );
                });
            let fr = ftr_resp.response.rect;
            ui.painter()
                .hline(fr.x_range(), fr.top(), Stroke::new(1.0_f32, p.border_main));
        });
    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    app.show_help_dialog = open;
    if open_keymap {
        app.show_help_dialog = false;
        app.settings_tab = 1;
        app.show_settings_dialog = true;
    }
}

fn render_help_tab_content(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    app: &mut RailbenchApp,
    p: RailbenchPalette,
    is_de: bool,
    open_keymap: &mut bool,
) {
    let dark = app.dark_mode;
    match app.help_tab {
        // 0: Overview / Getting Started
        0..=6 => tabs_basics::render_tab_basics(ui, ctx, app, p, is_de, dark, open_keymap),
        _ => tabs_advanced::render_tab_advanced(ui, ctx, app, p, is_de, dark, open_keymap),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twelve_help_tabs_have_localized_labels_and_embedded_gpl_license() {
        assert_eq!(HELP_TAB_LABELS_DE.len(), 12);
        assert_eq!(HELP_TAB_LABELS_EN.len(), 12);
        assert!(HELP_TAB_LABELS_DE.iter().all(|s| !s.trim().is_empty()));
        assert!(HELP_TAB_LABELS_EN.iter().all(|s| !s.trim().is_empty()));
        assert!(GNU_GPL_V3_LICENSE.contains("GNU GENERAL PUBLIC LICENSE"));
        assert!(GNU_GPL_V3_LICENSE.contains("Version 3, 29 June 2007"));
    }

    #[test]
    fn all_embedded_guide_screenshots_decode_as_valid_images() {
        for kind in GuideImage::ALL {
            let decoded = decode_guide_color_image(kind).expect("guide png decodes");
            assert!(
                decoded.size[0] >= 100 && decoded.size[1] >= 24,
                "unexpected guide dimensions: {:?}",
                decoded.size
            );
        }
    }

    #[test]
    fn example_h0_catalog_json_parses_with_all_17_track_kinds() {
        let v: serde_json::Value = serde_json::from_str(EXAMPLE_H0_CATALOG_JSON).expect("valid catalog json");
        assert_eq!(v["scale"].as_str(), Some("H0"));
        assert_eq!(v["gauge"].as_f64(), Some(16.5));
        let entries = v["entries"].as_array().expect("entries array");
        assert_eq!(entries.len(), 17);
        let kinds: std::collections::HashSet<&str> = entries
            .iter()
            .filter_map(|e| e["kind"].as_str())
            .collect();
        for expected in [
            "straight",
            "curve",
            "turnout-left",
            "turnout-right",
            "curved-turnout-left",
            "curved-turnout-right",
            "three-way",
            "double-slip",
            "crossing",
            "uncoupler",
            "buffer-stop",
            "feeder",
            "isolating",
            "flex",
            "turntable",
            "transfer-table",
            "accessory",
        ] {
            assert!(kinds.contains(expected), "missing catalog example kind: {expected}");
        }
    }

    #[test]
    fn rich_job_formats_inline_code_and_bold_without_raw_markers() {
        let job = build_rich_job(
            "Legt **TCP-Port** fest (z. B. `--port 8080`).",
            12.0,
            Color32::GRAY,
            Color32::WHITE,
            Color32::BLACK,
        );
        assert!(!job.text.contains("**"));
        assert!(!job.text.contains('`'));
        assert!(job.text.contains("TCP-Port"));
        assert!(job.text.contains("--port 8080"));
    }

    #[test]
    fn help_dialog_renders_all_tabs_within_bounds_and_keeps_footer_visible() {
        let mut app = crate::RailbenchApp::default();
        app.show_help_dialog = true;
        let ctx = egui::Context::default();

        for (lang, dark_mode, (vw, vh)) in [
            (crate::i18n::Lang::En, false, (1280.0_f32, 800.0_f32)),
            (crate::i18n::Lang::De, true, (800.0_f32, 600.0_f32)),
        ] {
            app.lang = lang;
            app.dark_mode = dark_mode;
            let expected_modal_w = 900.0_f32.min((vw * 0.96).max(460.0));
            let expected_modal_h = 640.0_f32.min((vh * 0.90).max(380.0));
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(vw, vh));
            for tab in 0u8..=11 {
                app.help_tab = tab;
                app.show_help_dialog = true;
                for _ in 0..2 {
                    let mut raw = egui::RawInput::default();
                    raw.screen_rect = Some(screen);
                    let _ = ctx.run(raw, |c| draw_help_dialog(c, &mut app));
                }
                assert!(app.show_help_dialog, "dialog stayed open for tab {tab}");
                ctx.memory(|m| {
                    let dlg_rect = m
                        .area_rect(egui::Id::new("railbench_help_dialog"))
                        .expect("help dialog area rect");
                    assert!(
                        dlg_rect.width() <= expected_modal_w + 4.0
                            && dlg_rect.height() <= expected_modal_h + 4.0,
                        "tab {tab} ({vw}x{vh}) exceeded modal bounds ({expected_modal_w}x{expected_modal_h}): {dlg_rect:?}"
                    );
                    assert!(
                        screen.contains_rect(dlg_rect.shrink(1.0)),
                        "tab {tab} escaped viewport {screen:?}: {dlg_rect:?}"
                    );
                    assert_eq!(
                        m.layer_id_at(dlg_rect.center()),
                        Some(egui::LayerId::new(
                            egui::Order::Foreground,
                            egui::Id::new("railbench_help_dialog")
                        )),
                        "dialog must sit above backdrop on tab {tab}"
                    );
                });
            }
        }

        // Escape key closes help dialog
        let mut esc_raw = egui::RawInput::default();
        esc_raw.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        ));
        esc_raw.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let _ = ctx.run(esc_raw, |c| draw_help_dialog(c, &mut app));
        assert!(!app.show_help_dialog);
    }
}
