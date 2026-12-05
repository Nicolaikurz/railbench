use super::*;

pub(super) fn surface_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(21, 31, 50) // #151f32
    } else {
        Color32::from_rgb(241, 245, 249) // #f1f5f9
    }
}

/// Renders inline **bold** and `code` spans cleanly without HTML noise.
pub(super) fn build_rich_job(
    text: &str,
    font_size: f32,
    base_color: Color32,
    strong_color: Color32,
    code_bg: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let prop_font = egui::FontId::proportional(font_size);
    let mono_font = egui::FontId::monospace((font_size - 0.5).max(10.0));
    let mut rest = text;

    while !rest.is_empty() {
        let next_bold = rest.find("**");
        let next_code = rest.find('`');
        let (kind, idx) = match (next_bold, next_code) {
            (Some(b), Some(c)) => {
                if b <= c {
                    (0u8, b)
                } else {
                    (1u8, c)
                }
            }
            (Some(b), None) => (0u8, b),
            (None, Some(c)) => (1u8, c),
            (None, None) => {
                job.append(
                    rest,
                    0.0,
                    egui::TextFormat {
                        font_id: prop_font.clone(),
                        color: base_color,
                        ..Default::default()
                    },
                );
                break;
            }
        };

        if idx > 0 {
            job.append(
                &rest[..idx],
                0.0,
                egui::TextFormat {
                    font_id: prop_font.clone(),
                    color: base_color,
                    ..Default::default()
                },
            );
        }

        if kind == 0 {
            let after = &rest[idx + 2..];
            if let Some(end) = after.find("**") {
                job.append(
                    &after[..end],
                    0.0,
                    egui::TextFormat {
                        font_id: prop_font.clone(),
                        color: strong_color,
                        ..Default::default()
                    },
                );
                rest = &after[end + 2..];
            } else {
                job.append(
                    &rest[idx..idx + 2],
                    0.0,
                    egui::TextFormat {
                        font_id: prop_font.clone(),
                        color: base_color,
                        ..Default::default()
                    },
                );
                rest = after;
            }
        } else {
            let after = &rest[idx + 1..];
            if let Some(end) = after.find('`') {
                job.append(
                    &format!(" {} ", &after[..end]),
                    0.0,
                    egui::TextFormat {
                        font_id: mono_font.clone(),
                        color: strong_color,
                        background: code_bg,
                        ..Default::default()
                    },
                );
                rest = &after[end + 1..];
            } else {
                job.append(
                    &rest[idx..idx + 1],
                    0.0,
                    egui::TextFormat {
                        font_id: prop_font.clone(),
                        color: base_color,
                        ..Default::default()
                    },
                );
                rest = after;
            }
        }
    }

    job
}

pub(super) fn rich_label_colored(
    ui: &mut egui::Ui,
    base_color: Color32,
    strong_color: Color32,
    code_bg: Color32,
    text: &str,
    font_size: f32,
) {
    let job = build_rich_job(text, font_size, base_color, strong_color, code_bg);
    ui.add(egui::Label::new(job).wrap());
}

pub(super) fn rich_label(ui: &mut egui::Ui, p: RailbenchPalette, text: &str, font_size: f32) {
    rich_label_colored(ui, p.text_sub, p.text_main, p.bg_card_hover, text, font_size);
}

pub(super) fn render_section_header(ui: &mut egui::Ui, p: RailbenchPalette, title: &str, intro: &str) {
    ui.label(RichText::new(title).strong().size(18.0).color(p.text_main));
    ui.add_space(4.0);
    let (line_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
    ui.painter().rect_filled(line_r, 0.0, p.border_main);
    ui.add_space(8.0);
    rich_label(ui, p, intro, 13.0);
    ui.add_space(12.0);
}

pub(super) fn render_single_card(ui: &mut egui::Ui, p: RailbenchPalette, surface: Color32, card: HelpCard, width: f32) {
    Frame::new()
        .fill(surface)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(13))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width((width - 26.0).max(120.0));
            ui.label(RichText::new(card.title).strong().size(13.5).color(p.text_main));
            ui.add_space(5.0);
            rich_label(ui, p, card.body, 12.0);
        });
}

pub(super) fn render_card_grid(ui: &mut egui::Ui, p: RailbenchPalette, dark: bool, cards: &[HelpCard]) {
    let surface = surface_color(dark);
    let gap = 12.0_f32;
    let avail = ui.available_width();
    let col_w = ((avail - gap) * 0.5).max(200.0);

    for pair in cards.chunks(2) {
        if pair.len() == 2 && avail >= 420.0 {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(
                    egui::vec2(col_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| render_single_card(ui, p, surface, pair[0], col_w),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(col_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| render_single_card(ui, p, surface, pair[1], col_w),
                );
            });
        } else {
            for card in pair {
                render_single_card(ui, p, surface, *card, avail);
                ui.add_space(10.0);
            }
        }
        ui.add_space(10.0);
    }
}

pub(super) fn render_callout(ui: &mut egui::Ui, p: RailbenchPalette, dark: bool, text: &str) {
    let surface = surface_color(dark);
    let outer = Frame::new()
        .fill(surface)
        .corner_radius(CornerRadius {
            nw: 0,
            ne: 6,
            sw: 0,
            se: 6,
        })
        .inner_margin(Margin {
            left: 16,
            right: 14,
            top: 11,
            bottom: 11,
        })
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            rich_label(ui, p, text, 12.5);
        });
    let r = outer.response.rect;
    let bar = egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + 4.0, r.max.y));
    ui.painter().rect_filled(bar, 0.0, p.primary);
    ui.add_space(8.0);
}

pub(super) fn render_kbd_line(ui: &mut egui::Ui, p: RailbenchPalette, shortcut: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
        for (i, group) in shortcut.split(" / ").enumerate() {
            if i > 0 {
                ui.label(RichText::new("/").size(11.0).color(p.text_muted));
            }
            let parts: Vec<&str> = if group.trim() == "+" {
                vec!["+"]
            } else {
                group.split('+').map(|s| s.trim()).collect()
            };
            for (pi, part) in parts.iter().enumerate() {
                if pi > 0 {
                    ui.label(RichText::new("+").size(11.0).color(p.text_muted));
                }
                Frame::new()
                    .fill(p.bg_card)
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(6, 2))
                    .stroke(Stroke::new(1.0_f32, p.border_main))
                    .show(ui, |ui| {
                        ui.label(RichText::new(*part).strong().size(11.0).color(p.text_main));
                    });
            }
        }
    });
}

pub(super) fn render_three_col_table(
    ui: &mut egui::Ui,
    p: RailbenchPalette,
    dark: bool,
    headers: [&str; 3],
    rows: &[(String, String, String)],
    col_ratios: [f32; 3],
    first_col_kbd: bool,
) {
    let surface = surface_color(dark);
    let total_w = ui.available_width().max(320.0);
    let inner_w = (total_w - 16.0).max(240.0);
    let col_gap = 8.0_f32;
    let usable = (inner_w - col_gap * 2.0).max(200.0);
    let w0 = (usable * col_ratios[0]).floor();
    let w1 = (usable * col_ratios[1]).floor();
    let w2 = (usable - w0 - w1).max(60.0);

    Frame::new()
        .fill(surface)
        .inner_margin(Margin::symmetric(8, 7))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;
                ui.allocate_ui_with_layout(egui::vec2(w0, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(headers[0].to_uppercase()).strong().size(11.0).color(p.text_muted));
                });
                ui.allocate_ui_with_layout(egui::vec2(w1, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(headers[1].to_uppercase()).strong().size(11.0).color(p.text_muted));
                });
                ui.allocate_ui_with_layout(egui::vec2(w2, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(headers[2].to_uppercase()).strong().size(11.0).color(p.text_muted));
                });
            });
        });

    for (c0, c1, c2) in rows {
        let row_resp = Frame::new()
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = col_gap;
                    ui.vertical(|ui| {
                        ui.set_width(w0);
                        if first_col_kbd {
                            render_kbd_line(ui, p, c0);
                        } else {
                            rich_label(ui, p, c0, 12.0);
                        }
                    });
                    ui.vertical(|ui| {
                        ui.set_width(w1);
                        rich_label(ui, p, c1, 12.0);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(w2);
                        rich_label_colored(ui, p.text_muted, p.text_main, p.bg_card_hover, c2, 11.5);
                    });
                });
            });
        let rr = row_resp.response.rect;
        ui.painter().hline(rr.x_range(), rr.bottom(), Stroke::new(1.0_f32, p.border_main));
    }
}

pub(super) fn decode_guide_color_image(img_kind: GuideImage) -> Option<egui::ColorImage> {
    let decoded = image::load_from_memory(img_kind.png_bytes()).ok()?.to_rgba8();
    let (w, h) = (decoded.width() as usize, decoded.height() as usize);
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], decoded.as_raw()))
}

pub(super) fn get_or_load_guide_texture(ctx: &egui::Context, img_kind: GuideImage) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(img_kind.key());
    if let Some(existing) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(existing);
    }
    let color_img = decode_guide_color_image(img_kind)?;
    let tex = ctx.load_texture(img_kind.key(), color_img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

pub(super) fn render_guide_step_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: RailbenchPalette,
    dark: bool,
    title: &str,
    img_kind: GuideImage,
    caption: &str,
    body: &str,
) {
    let surface = surface_color(dark);
    Frame::new()
        .fill(surface)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0_f32, p.border_main))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(14.0).color(p.text_main));
            ui.add_space(8.0);
            if let Some(tex) = get_or_load_guide_texture(ctx, img_kind) {
                let ts = tex.size_vec2();
                let max_w = (ui.available_width() - 2.0).min(img_kind.max_display_width()).max(120.0);
                let scale = (max_w / ts.x.max(1.0)).min(1.0);
                let disp = ts * scale;
                ui.vertical_centered(|ui| {
                    Frame::new()
                        .corner_radius(CornerRadius::same(8))
                        .stroke(Stroke::new(1.0_f32, p.border_main))
                        .inner_margin(Margin::same(0))
                        .show(ui, |ui| {
                            ui.image((tex.id(), disp));
                        });
                    ui.add_space(4.0);
                    ui.label(RichText::new(caption).italics().size(11.0).color(p.text_muted));
                });
                ui.add_space(8.0);
            }
            rich_label(ui, p, body, 12.2);
        });
    ui.add_space(12.0);
}

