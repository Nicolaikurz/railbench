use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use crate::icons::{icon_button_sized, paint_chevron, paint_icon, ChevronDir, Icon};

#[derive(Debug, Clone, Copy)]
pub struct RailbenchPalette {
    pub bg_toolbar: Color32,
    pub toolbar_text: Color32,
    pub toolbar_accent: Color32,
    pub toolbar_btn: Color32,
    pub toolbar_btn_hover: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub bg_input: Color32,
    pub text_main: Color32,
    pub text_sub: Color32,
    pub text_muted: Color32,
    pub text_success: Color32,
    pub text_warning: Color32,
    pub text_danger: Color32,
    pub text_indigo: Color32,
    pub border_main: Color32,
    pub primary: Color32,
    pub primary_hover: Color32,
    pub canvas_bg: Color32,
}

pub fn palette(dark: bool) -> RailbenchPalette {
    if dark {
        RailbenchPalette {
            bg_toolbar: Color32::from_rgb(11, 17, 32),       // #0b1120 (deep slate header)
            toolbar_text: Color32::from_rgb(248, 250, 252),  // #f8fafc
            toolbar_accent: Color32::from_rgb(56, 189, 248), // #38bdf8
            toolbar_btn: Color32::from_rgb(23, 34, 54),      // #172236
            toolbar_btn_hover: Color32::from_rgb(38, 53, 74), // #26354a
            bg_sidebar: Color32::from_rgb(25, 32, 46),       // #19202e (elevated charcoal slate)
            bg_card: Color32::from_rgb(36, 46, 64),          // #242e40 (lifted surface card)
            bg_card_hover: Color32::from_rgb(46, 59, 82),    // #2e3b52
            bg_input: Color32::from_rgb(19, 25, 38),         // #131926 (recessed input well)
            text_main: Color32::from_rgb(248, 250, 252),     // #f8fafc
            text_sub: Color32::from_rgb(203, 213, 225),      // #cbd5e1
            text_muted: Color32::from_rgb(156, 171, 192),    // #9cabc0 (>= 5.4:1 on #242e40)
            text_success: Color32::from_rgb(52, 211, 153),   // #34d399
            text_warning: Color32::from_rgb(251, 191, 36),   // #fbbf24
            text_danger: Color32::from_rgb(248, 113, 113),   // #f87171
            text_indigo: Color32::from_rgb(165, 180, 252),   // #a5b4fc (>= 6.8:1 on #242e40)
            border_main: Color32::from_rgb(53, 67, 92),      // #35435c
            primary: Color32::from_rgb(56, 189, 248),        // #38bdf8
            primary_hover: Color32::from_rgb(3, 105, 161),   // #0369a1 (>= 5.93:1 w/ white)
            canvas_bg: Color32::from_rgb(11, 15, 23),        // #0b0f17 (deep recessed obsidian workspace)
        }
    } else {
        RailbenchPalette {
            bg_toolbar: Color32::from_rgb(30, 41, 59),       // #1e293b (dark header anchor)
            toolbar_text: Color32::from_rgb(248, 250, 252),  // #f8fafc
            toolbar_accent: Color32::from_rgb(56, 189, 248), // #38bdf8
            toolbar_btn: Color32::from_rgb(51, 65, 85),      // #334155
            toolbar_btn_hover: Color32::from_rgb(71, 85, 105), // #475569
            bg_sidebar: Color32::from_rgb(248, 250, 252),    // #f8fafc (clean studio white sidebar)
            bg_card: Color32::from_rgb(255, 255, 255),       // #ffffff (crisp pure-white cards)
            bg_card_hover: Color32::from_rgb(241, 245, 249), // #f1f5f9
            bg_input: Color32::from_rgb(241, 245, 249),      // #f1f5f9
            text_main: Color32::from_rgb(15, 23, 42),        // #0f172a
            text_sub: Color32::from_rgb(71, 85, 105),        // #475569
            text_muted: Color32::from_rgb(82, 96, 113),      // #526071 (>= 5.7:1 on #f1f5f9, #f8fafc, #fff)
            text_success: Color32::from_rgb(4, 120, 87),     // #047857
            text_warning: Color32::from_rgb(161, 72, 6),     // #a14806
            text_danger: Color32::from_rgb(185, 28, 28),     // #b91c1c
            text_indigo: Color32::from_rgb(67, 56, 202),     // #4338ca
            border_main: Color32::from_rgb(226, 232, 240),   // #e2e8f0 (crisp studio slate border)
            primary: Color32::from_rgb(3, 105, 161),         // #0369a1
            primary_hover: Color32::from_rgb(7, 89, 133),    // #075985
            canvas_bg: Color32::from_rgb(246, 242, 234),     // #f6f2ea (subtle warm crema drafting table)
        }
    }
}

pub fn apply_railbench_theme(ctx: &egui::Context, dark: bool) {
    let p = palette(dark);
    let mut style = (*ctx.style()).clone();

    style.spacing.item_spacing = Vec2::new(7.0, 6.0);
    style.spacing.button_padding = Vec2::new(9.0, 5.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.scroll = egui::style::ScrollStyle::floating();

    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    v.panel_fill = p.bg_sidebar;
    v.window_fill = p.bg_card;
    v.faint_bg_color = p.bg_input;
    v.extreme_bg_color = p.bg_input;
    v.override_text_color = Some(p.text_main);
    v.window_corner_radius = CornerRadius::same(10);
    v.window_stroke = Stroke::new(1.0_f32, p.border_main);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 22,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 125 } else { 52 }),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 5],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 110 } else { 44 }),
    };
    v.menu_corner_radius = CornerRadius::same(8);

    v.selection.bg_fill = Color32::from_rgba_unmultiplied(p.primary.r(), p.primary.g(), p.primary.b(), 55);
    v.selection.stroke = Stroke::new(1.2_f32, if dark { p.primary } else { p.text_main });
    v.slider_trailing_fill = true;

    v.widgets.noninteractive.bg_fill = p.bg_sidebar;
    v.widgets.noninteractive.weak_bg_fill = p.bg_input;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_main);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_sub);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    v.widgets.inactive.bg_fill = p.bg_card;
    v.widgets.inactive.weak_bg_fill = p.bg_card;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_main);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_main);
    v.widgets.inactive.corner_radius = CornerRadius::same(7);

    v.widgets.hovered.bg_fill = p.bg_card_hover;
    v.widgets.hovered.weak_bg_fill = p.bg_card_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.primary);
    v.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, p.text_main);
    v.widgets.hovered.corner_radius = CornerRadius::same(7);

    if dark {
        v.widgets.active.bg_fill = p.primary_hover;
        v.widgets.active.weak_bg_fill = p.primary_hover;
        v.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.primary);
        v.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    } else {
        // egui's `Visuals::strong_text_color()` reads `widgets.active.fg_stroke.color`,
        // so light mode must keep a dark active foreground to prevent white-on-white `RichText::strong()`.
        let active_bg = Color32::from_rgb(219, 234, 254); // #dbeafe (soft studio blue press tint)
        v.widgets.active.bg_fill = active_bg;
        v.widgets.active.weak_bg_fill = active_bg;
        v.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.primary);
        v.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.text_main);
    }
    v.widgets.active.corner_radius = CornerRadius::same(7);

    v.widgets.open.bg_fill = p.bg_card_hover;
    v.widgets.open.weak_bg_fill = p.bg_card_hover;
    v.widgets.open.bg_stroke = Stroke::new(1.2_f32, p.primary);
    v.widgets.open.fg_stroke = Stroke::new(1.2_f32, p.text_main);
    v.widgets.open.corner_radius = CornerRadius::same(7);

    style.visuals = v;
    ctx.set_style(style);
}

/// Applies the dark RAILbench toolbar visuals inside a `TopBottomPanel` (even in light mode!).
pub fn style_toolbar_ui(ui: &mut egui::Ui, p: RailbenchPalette) {
    let v = ui.visuals_mut();
    let bar_sep = Color32::from_rgba_unmultiplied(148, 163, 184, 42);
    let popup_border = Color32::from_rgba_unmultiplied(148, 163, 184, 56);
    v.panel_fill = p.bg_toolbar;
    v.window_fill = p.bg_toolbar;
    v.window_stroke = Stroke::new(1.0_f32, popup_border);
    v.faint_bg_color = p.toolbar_btn;
    v.extreme_bg_color = p.bg_toolbar;
    v.override_text_color = Some(p.toolbar_text);

    v.widgets.noninteractive.bg_fill = p.bg_toolbar;
    v.widgets.noninteractive.weak_bg_fill = p.bg_toolbar;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, bar_sep);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.toolbar_text);

    v.widgets.inactive.bg_fill = p.toolbar_btn;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 35));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.toolbar_text);

    v.widgets.hovered.bg_fill = p.toolbar_btn_hover;
    v.widgets.hovered.weak_bg_fill = p.toolbar_btn_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.primary);
    v.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);

    v.widgets.active.bg_fill = p.primary_hover;
    v.widgets.active.weak_bg_fill = p.primary_hover;
    v.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.primary);
    v.widgets.active.fg_stroke = Stroke::new(1.4_f32, Color32::WHITE);

    v.widgets.open.bg_fill = p.toolbar_btn_hover;
    v.widgets.open.weak_bg_fill = p.toolbar_btn_hover;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.primary);
    v.widgets.open.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
}

pub fn railbench_window_frame(dark: bool) -> Frame {
    let p = palette(dark);
    let fill = if dark { p.bg_sidebar } else { Color32::WHITE };
    let border = if dark {
        p.border_main
    } else {
        Color32::from_rgb(203, 213, 225)
    };
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(0))
        .stroke(Stroke::new(1.0_f32, border))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 135 } else { 52 }),
        })
}

/// Renders the frameless OS window controls (Close, Maximize/Restore, Minimize) right-to-left.
/// Returns `true` if the Close button was clicked.
pub fn draw_os_window_controls(ui: &mut egui::Ui, ctx: &egui::Context, p: RailbenchPalette) -> bool {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let win_sz = Vec2::new(28.0, 22.0);
    let mut closed = false;

    let close_resp = icon_button_sized(
        ui,
        Icon::WinClose,
        win_sz,
        false,
        Color32::TRANSPARENT,
        Color32::from_rgb(220, 38, 38),
        Color32::from_rgb(239, 68, 68),
        Color32::from_rgb(226, 232, 240),
        "Close",
    );
    if close_resp.hovered() {
        ui.painter()
            .rect_filled(close_resp.rect, CornerRadius::same(6), Color32::from_rgb(220, 38, 38));
        paint_icon(
            ui.painter(),
            close_resp.rect.shrink2(Vec2::new(7.0, 4.0)),
            Icon::WinClose,
            Color32::WHITE,
        );
    }
    if close_resp.clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        closed = true;
    }

    let max_icon = if is_maximized {
        Icon::WinRestore
    } else {
        Icon::WinMaximize
    };
    let max_tip = if is_maximized { "Restore" } else { "Maximize" };
    if icon_button_sized(
        ui,
        max_icon,
        win_sz,
        false,
        Color32::TRANSPARENT,
        p.toolbar_btn_hover,
        p.primary,
        Color32::from_rgb(226, 232, 240),
        max_tip,
    )
    .clicked()
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
    }

    if icon_button_sized(
        ui,
        Icon::WinMinimize,
        win_sz,
        false,
        Color32::TRANSPARENT,
        p.toolbar_btn_hover,
        p.primary,
        Color32::from_rgb(226, 232, 240),
        "Minimize",
    )
    .clicked()
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    closed
}

pub fn draw_window_header_bar(
    ui: &mut egui::Ui,
    p: RailbenchPalette,
    title: &str,
    open: Option<&mut bool>,
    collapsed: Option<&mut bool>,
) {
    let header_resp = Frame::new()
        .fill(p.bg_toolbar)
        .corner_radius(CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        })
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            style_toolbar_ui(ui, p);
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(3.0, 14.0), egui::Sense::hover());
                ui.painter().rect_filled(bar_rect, 1.5, p.toolbar_accent);
                ui.label(RichText::new(title).strong().size(12.5).color(Color32::WHITE));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(open_flag) = open {
                        let close_sz = Vec2::new(26.0, 22.0);
                        let close_resp = icon_button_sized(
                            ui,
                            Icon::WinClose,
                            close_sz,
                            false,
                            Color32::TRANSPARENT,
                            Color32::from_rgb(220, 38, 38),
                            Color32::from_rgb(239, 68, 68),
                            Color32::from_rgb(226, 232, 240),
                            "Close",
                        );
                        if close_resp.hovered() {
                            ui.painter().rect_filled(
                                close_resp.rect,
                                CornerRadius::same(6),
                                Color32::from_rgb(220, 38, 38),
                            );
                            paint_icon(
                                ui.painter(),
                                close_resp.rect.shrink2(Vec2::new(6.0, 4.0)),
                                Icon::WinClose,
                                Color32::WHITE,
                            );
                        }
                        if close_resp.clicked() {
                            *open_flag = false;
                        }
                    }
                    if let Some(is_col) = collapsed {
                        let (btn_rect, btn_resp) =
                            ui.allocate_exact_size(Vec2::new(24.0, 22.0), egui::Sense::click());
                        if btn_resp.hovered() {
                            ui.painter().rect_filled(
                                btn_rect,
                                CornerRadius::same(6),
                                p.toolbar_btn_hover,
                            );
                        }
                        paint_chevron(
                            ui.painter(),
                            btn_rect.center(),
                            if *is_col {
                                ChevronDir::Right
                            } else {
                                ChevronDir::Down
                            },
                            3.5,
                            Color32::from_rgb(226, 232, 240),
                        );
                        if btn_resp.clicked() {
                            *is_col = !*is_col;
                        }
                    }
                });
            });
        });
    let rect = header_resp.response.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.max.y,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 38)),
    );
}

pub fn show_railbench_dialog_body<R>(
    ui: &mut egui::Ui,
    dark: bool,
    title: &str,
    open: Option<&mut bool>,
    body_margin: i8,
    add_body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let p = palette(dark);
    let prev_y = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    draw_window_header_bar(ui, p, title, open, None);
    let inner = Frame::new()
        .inner_margin(Margin::same(body_margin))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = prev_y;
            add_body(ui)
        });
    ui.spacing_mut().item_spacing.y = prev_y;
    inner.inner
}

/// Modern full-width horizontal slider with a high-contrast recessed track rail,
/// bright accent progress fill, smooth hover halo, and crisp circular thumb.
/// Spans 100% of `ui.available_width()` (or `fixed_width` when provided).
pub fn railbench_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    accent: Option<Color32>,
    fixed_width: Option<f32>,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let p = palette(dark);
    let accent_col = accent.unwrap_or(p.primary);

    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-6);

    let desired_w = fixed_width.unwrap_or_else(|| ui.available_width()).max(48.0);
    let desired_h = 20.0_f32;
    let (rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(desired_w, desired_h), egui::Sense::click_and_drag());

    let thumb_r = if resp.dragged() || resp.hovered() { 7.0_f32 } else { 6.0_f32 };
    let track_h = 6.0_f32;
    let pad_x = 7.5_f32;
    let track_min_x = rect.min.x + pad_x;
    let track_max_x = (rect.max.x - pad_x).max(track_min_x + 4.0);
    let track_w = track_max_x - track_min_x;

    // Click or drag sets value directly across the full track width
    if (resp.clicked() || resp.dragged()) && ui.is_enabled() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track_min_x) / track_w).clamp(0.0, 1.0);
            let next = min + t * span;
            if (next - *value).abs() > 1e-6 {
                *value = next;
                resp.mark_changed();
            }
        }
    }

    // Hover scroll-wheel adjustment (Shift = fine step)
    if resp.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        let (scroll_y, shift) = ui.ctx().input(|i| (i.smooth_scroll_delta.y, i.modifiers.shift));
        if scroll_y.abs() > 0.5 {
            let step = span * if shift { 0.01 } else { 0.04 };
            let next = (*value + scroll_y.signum() * step).clamp(min, max);
            if (next - *value).abs() > 1e-6 {
                *value = next;
                resp.mark_changed();
            }
        }
    }

    if ui.is_rect_visible(rect) {
        let t = ((*value - min) / span).clamp(0.0, 1.0);
        let cy = rect.center().y;
        let thumb_x = track_min_x + t * track_w;

        let track_rect = egui::Rect::from_min_max(
            egui::pos2(track_min_x, cy - track_h * 0.5),
            egui::pos2(track_max_x, cy + track_h * 0.5),
        );
        let track_bg = if dark {
            Color32::from_rgb(10, 16, 28)
        } else {
            Color32::from_rgb(226, 232, 240)
        };
        let track_border = if dark {
            Color32::from_rgb(56, 72, 98)
        } else {
            Color32::from_rgb(186, 197, 210)
        };
        let painter = ui.painter();
        painter.rect(
            track_rect,
            CornerRadius::same(3),
            track_bg,
            Stroke::new(1.0_f32, track_border),
            egui::StrokeKind::Inside,
        );

        // Filled progress segment from left edge to thumb center
        if thumb_x > track_min_x + 0.5 {
            let fill_rect = egui::Rect::from_min_max(
                egui::pos2(track_min_x, cy - track_h * 0.5),
                egui::pos2(thumb_x, cy + track_h * 0.5),
            );
            painter.rect_filled(fill_rect, CornerRadius::same(3), accent_col);
        }

        // Subtle focus/hover halo around thumb
        if resp.hovered() || resp.dragged() {
            painter.circle_filled(
                egui::pos2(thumb_x, cy),
                thumb_r + 3.5,
                Color32::from_rgba_unmultiplied(accent_col.r(), accent_col.g(), accent_col.b(), 52),
            );
        }

        // Crisp thumb handle
        let thumb_fill = if resp.dragged() {
            accent_col
        } else {
            Color32::WHITE
        };
        let thumb_stroke = if resp.dragged() {
            Color32::WHITE
        } else {
            accent_col
        };
        painter.circle(
            egui::pos2(thumb_x, cy),
            thumb_r,
            thumb_fill,
            Stroke::new(2.0_f32, thumb_stroke),
        );
    }

    resp
}

/// Convenience wrapper of [`railbench_slider`] for `f64` values.
pub fn railbench_slider_f64(
    ui: &mut egui::Ui,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    accent: Option<Color32>,
    fixed_width: Option<f32>,
) -> egui::Response {
    let mut v32 = *value as f32;
    let resp = railbench_slider(
        ui,
        &mut v32,
        (*range.start() as f32)..=(*range.end() as f32),
        accent,
        fixed_width,
    );
    if resp.changed() {
        *value = (v32 as f64).clamp(*range.start(), *range.end());
    }
    resp
}

/// Samples a closed G2-continuous superellipse (squircle) perimeter around `rect`.
/// Uses exponent `p = 4.6` so curvature smoothly transitions to zero at the straight edges.
#[cfg(test)]
pub(crate) fn build_g2_squircle_points(rect: egui::Rect, radius: f32, steps_per_corner: usize) -> Vec<egui::Pos2> {
    let r = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    if r <= 0.25 || steps_per_corner == 0 {
        return vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    }
    let exp = 2.0_f32 / 4.6_f32;
    let mut pts = Vec::with_capacity((steps_per_corner + 1) * 4);

    // 4 corners in clockwise order: Top-Right, Bottom-Right, Bottom-Left, Top-Left
    let corners = [
        (egui::pos2(rect.max.x - r, rect.min.y + r), 1.0_f32, -1.0_f32, true),
        (egui::pos2(rect.max.x - r, rect.max.y - r), 1.0_f32, 1.0_f32, false),
        (egui::pos2(rect.min.x + r, rect.max.y - r), -1.0_f32, 1.0_f32, true),
        (egui::pos2(rect.min.x + r, rect.min.y + r), -1.0_f32, -1.0_f32, false),
    ];

    for &(center, sx, sy, reverse_t) in &corners {
        for i in 0..=steps_per_corner {
            let frac = i as f32 / steps_per_corner as f32;
            let theta = if reverse_t {
                (1.0 - frac) * std::f32::consts::FRAC_PI_2
            } else {
                frac * std::f32::consts::FRAC_PI_2
            };
            let dx = r * theta.cos().max(0.0).powf(exp);
            let dy = r * theta.sin().max(0.0).powf(exp);
            pts.push(egui::pos2(center.x + sx * dx, center.y + sy * dy));
        }
    }
    pts
}

/// Applies true transparent G2-continuous rounded corners around frameless windows
/// when not maximized or fullscreen.
pub fn draw_window_g2_chrome(ctx: &egui::Context) {
    crate::window_mask::paint_window_g2_mask(ctx, 24.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srgb_to_linear(channel: u8) -> f64 {
        let c = channel as f64 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn relative_luminance(col: Color32) -> f64 {
        0.2126 * srgb_to_linear(col.r())
            + 0.7152 * srgb_to_linear(col.g())
            + 0.0722 * srgb_to_linear(col.b())
    }

    fn wcag_contrast(fg: Color32, bg: Color32) -> f64 {
        let l1 = relative_luminance(fg);
        let l2 = relative_luminance(bg);
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn palette_meets_wcag_aa_contrast_in_light_and_dark_modes() {
        for dark in [false, true] {
            let p = palette(dark);
            let mode = if dark { "dark" } else { "light" };
            let surfaces = [
                ("bg_card", p.bg_card),
                ("bg_sidebar", p.bg_sidebar),
                ("bg_input", p.bg_input),
            ];
            let text_colors = [
                ("text_main", p.text_main),
                ("text_sub", p.text_sub),
                ("text_muted", p.text_muted),
                ("primary", p.primary),
                ("text_success", p.text_success),
                ("text_warning", p.text_warning),
                ("text_danger", p.text_danger),
                ("text_indigo", p.text_indigo),
            ];

            for (fg_name, fg) in text_colors {
                for (bg_name, bg) in surfaces {
                    let ratio = wcag_contrast(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "[{mode}] {fg_name} on {bg_name} has contrast {ratio:.2}:1 (< 4.5:1)"
                    );
                }
            }

            for (fg_name, fg) in [
                ("toolbar_text", p.toolbar_text),
                ("toolbar_accent", p.toolbar_accent),
            ] {
                let ratio = wcag_contrast(fg, p.bg_toolbar);
                assert!(
                    ratio >= 4.5,
                    "[{mode}] {fg_name} on bg_toolbar has contrast {ratio:.2}:1 (< 4.5:1)"
                );
            }

            let btn_ratio = wcag_contrast(Color32::WHITE, p.primary_hover);
            assert!(
                btn_ratio >= 4.5,
                "[{mode}] WHITE on primary_hover has contrast {btn_ratio:.2}:1 (< 4.5:1)"
            );

            // Verify applied egui visuals keep strong/active/open text readable (including ComboBox)
            let ctx = egui::Context::default();
            apply_railbench_theme(&ctx, dark);
            let v = ctx.style().visuals.clone();
            let strong_fg = v.strong_text_color();
            for (bg_name, bg) in [
                ("bg_card", p.bg_card),
                ("bg_sidebar", p.bg_sidebar),
                ("active.bg_fill", v.widgets.active.bg_fill),
            ] {
                let ratio = wcag_contrast(strong_fg, bg);
                assert!(
                    ratio >= 4.5,
                    "[{mode}] strong_text_color on {bg_name} has contrast {ratio:.2}:1 (< 4.5:1)"
                );
            }
            let open_ratio = wcag_contrast(v.widgets.open.fg_stroke.color, v.widgets.open.bg_fill);
            assert!(
                open_ratio >= 4.5,
                "[{mode}] open widget text on open bg_fill has contrast {open_ratio:.2}:1 (< 4.5:1)"
            );
        }
    }

    #[test]
    fn g2_squircle_points_stay_within_rect_and_round_corners() {
        let rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 600.0));
        let pts = build_g2_squircle_points(rect, 12.0, 12);
        assert_eq!(pts.len(), 52);
        for pt in &pts {
            assert!(
                pt.x >= -0.01 && pt.x <= 800.01 && pt.y >= -0.01 && pt.y <= 600.01,
                "G2 squircle point {pt:?} outside rect"
            );
        }
        // Verify corners are genuinely rounded inward (none touch exact (0,0) or (800,0))
        assert!(pts.iter().all(|pt| pt.distance(egui::pos2(0.0, 0.0)) > 1.0));
        assert!(pts.iter().all(|pt| pt.distance(egui::pos2(800.0, 0.0)) > 1.0));
    }
}
