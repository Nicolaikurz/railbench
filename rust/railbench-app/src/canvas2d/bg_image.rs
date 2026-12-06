use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, Vec2 as EguiVec2};
use railbench_core::types::{BackgroundImageConfig, BaseboardConfig, Vec2};

use super::Camera2D;

/// Runtime state and cached GPU texture for the 2D floor-plan / track-plan underlay.
#[derive(Clone)]
pub struct BackgroundImageRuntime {
    texture: Option<egui::TextureHandle>,
    cached_key: Option<(Option<String>, usize, u64)>,
    pub pixel_size: Option<[usize; 2]>,
    pub decode_error: Option<String>,
    pub calibrating: bool,
    pub cal_point_a: Option<Vec2>,
    pub cal_point_b: Option<Vec2>,
    pub cal_real_mm: f64,
}

impl Default for BackgroundImageRuntime {
    fn default() -> Self {
        Self {
            texture: None,
            cached_key: None,
            pixel_size: None,
            decode_error: None,
            calibrating: false,
            cal_point_a: None,
            cal_point_b: None,
            cal_real_mm: 1000.0,
        }
    }
}

impl BackgroundImageRuntime {
    pub fn cancel_calibration(&mut self) {
        self.calibrating = false;
        self.cal_point_a = None;
        self.cal_point_b = None;
    }

    pub fn start_calibration(&mut self) {
        self.calibrating = true;
        self.cal_point_a = None;
        self.cal_point_b = None;
    }

    pub fn invalidate(&mut self) {
        self.texture = None;
        self.cached_key = None;
        self.pixel_size = None;
        self.decode_error = None;
    }

    fn ensure_texture(
        &mut self,
        ctx: &egui::Context,
        cfg: &BackgroundImageConfig,
    ) -> Option<&egui::TextureHandle> {
        let b64 = cfg.image_data_base64.as_deref()?;
        if b64.is_empty() {
            return None;
        }
        let key = (cfg.file_name.clone(), b64.len(), hash_b64_sample(b64.as_bytes()));
        if self.cached_key.as_ref() != Some(&key) {
            self.cached_key = Some(key);
            self.texture = None;
            self.pixel_size = None;
            self.decode_error = None;
            match decode_color_image_from_base64(b64) {
                Ok((img, px)) => {
                    self.pixel_size = Some(px);
                    self.texture = Some(ctx.load_texture(
                        "railbench_bg_underlay",
                        img,
                        egui::TextureOptions::LINEAR,
                    ));
                }
                Err(e) => {
                    self.decode_error = Some(e);
                }
            }
        }
        self.texture.as_ref()
    }
}

fn hash_b64_sample(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.len().hash(&mut h);
    let head = bytes.len().min(512);
    bytes[..head].hash(&mut h);
    if bytes.len() > 1024 {
        let mid = bytes.len() / 2;
        bytes[mid.saturating_sub(256)..(mid + 256).min(bytes.len())].hash(&mut h);
        bytes[bytes.len() - 512..].hash(&mut h);
    } else if bytes.len() > head {
        bytes[head..].hash(&mut h);
    }
    h.finish()
}

const MAX_BG_IMAGE_BYTES: usize = 32 * 1024 * 1024;
const MAX_BG_IMAGE_DIM: u32 = 8192;
const MAX_BG_IMAGE_ALLOC: u64 = 128 * 1024 * 1024;

fn decode_bg_image_bounded(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    if bytes.len() > MAX_BG_IMAGE_BYTES {
        return Err(format!(
            "Background image exceeds {} MB limit",
            MAX_BG_IMAGE_BYTES / (1024 * 1024)
        ));
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_BG_IMAGE_DIM);
    limits.max_image_height = Some(MAX_BG_IMAGE_DIM);
    limits.max_alloc = Some(MAX_BG_IMAGE_ALLOC);
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("Decode failed: {e}"))?;
    reader.limits(limits);
    reader
        .decode()
        .map_err(|e| format!("Unsupported or corrupt image: {e}"))
}

fn decode_color_image_from_base64(b64: &str) -> Result<(egui::ColorImage, [usize; 2]), String> {
    let max_b64_len = (MAX_BG_IMAGE_BYTES * 4) / 3 + 1024;
    if b64.len() > max_b64_len {
        return Err(format!(
            "Background image exceeds {} MB limit",
            MAX_BG_IMAGE_BYTES / (1024 * 1024)
        ));
    }
    let raw = crate::model_tools::base64_decode(b64)?;
    let dyn_img = decode_bg_image_bounded(&raw)?;
    let rgba = dyn_img.to_rgba8();
    let w = rgba.width() as usize;
    let h = rgba.height() as usize;
    if w == 0 || h == 0 {
        return Err("Background image has zero dimensions".to_string());
    }
    let img = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
    Ok((img, [w, h]))
}

/// Decodes raw PNG/JPG/WebP bytes and builds an initial [`BackgroundImageConfig`]
/// fitted cleanly onto existing baseboards (or 2000 mm wide centered at origin).
pub fn load_background_image_from_bytes(
    bytes: &[u8],
    file_name: Option<String>,
    baseboards: &[BaseboardConfig],
) -> Result<(BackgroundImageConfig, [usize; 2]), String> {
    let dyn_img = decode_bg_image_bounded(bytes)?;
    let w = dyn_img.width() as usize;
    let h = dyn_img.height() as usize;
    if w == 0 || h == 0 {
        return Err("Image has zero width or height".to_string());
    }
    let aspect = h as f64 / w as f64;
    let (center_x, center_y, width_mm) = boards_center_and_width(baseboards);
    let height_mm = (width_mm * aspect).max(10.0);
    let b64 = crate::model_tools::base64_encode(bytes);
    let cfg = BackgroundImageConfig {
        visible: true,
        locked: false,
        opacity: 0.55,
        x_mm: center_x,
        y_mm: center_y,
        width_mm,
        height_mm,
        rotation_deg: 0.0,
        file_name,
        image_data_base64: Some(Arc::from(b64)),
    };
    Ok((cfg, [w, h]))
}

fn boards_center_and_width(baseboards: &[BaseboardConfig]) -> (f64, f64, f64) {
    if baseboards.is_empty() {
        return (0.0, 0.0, 2000.0);
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for b in baseboards {
        let bb = crate::board_tools::get_baseboard_bounds(b);
        min_x = min_x.min(bb.x);
        max_x = max_x.max(bb.x + bb.width);
        min_y = min_y.min(bb.y);
        max_y = max_y.max(bb.y + bb.depth);
    }
    let bw = (max_x - min_x).max(400.0);
    ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5, bw)
}

/// Scales a [`BackgroundImageConfig`] so the world distance between `pt_a` and `pt_b`
/// becomes `real_dist_mm`, keeping `pt_a` anchored at the same world position.
pub fn apply_two_point_calibration(
    cfg: &mut BackgroundImageConfig,
    pt_a: Vec2,
    pt_b: Vec2,
    real_dist_mm: f64,
) -> Result<f64, String> {
    if !real_dist_mm.is_finite() || real_dist_mm < 1.0 {
        return Err("Target distance must be at least 1 mm".to_string());
    }
    let measured = (pt_b.x - pt_a.x).hypot(pt_b.y - pt_a.y);
    if !measured.is_finite() || measured < 1e-3 {
        return Err("Calibration points must not coincide".to_string());
    }
    let factor = real_dist_mm / measured;
    let new_w = cfg.width_mm * factor;
    let new_h = cfg.height_mm * factor;
    if !new_w.is_finite() || !new_h.is_finite() || new_w < 10.0 || new_h < 10.0 {
        return Err("Resulting image size is out of valid range".to_string());
    }
    cfg.width_mm = new_w.clamp(10.0, 500_000.0);
    cfg.height_mm = new_h.clamp(10.0, 500_000.0);
    cfg.x_mm = pt_a.x + (cfg.x_mm - pt_a.x) * factor;
    cfg.y_mm = pt_a.y + (cfg.y_mm - pt_a.y) * factor;
    Ok(factor)
}

/// Renders the configured background image underlay under the millimeter grid.
pub fn draw_background_image_2d(
    ctx: &egui::Context,
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera2D,
    cfg: Option<&BackgroundImageConfig>,
    runtime: &mut BackgroundImageRuntime,
) {
    let Some(cfg) = cfg else {
        runtime.cached_key = None;
        runtime.texture = None;
        return;
    };
    if !cfg.visible || cfg.opacity <= 0.01 || cfg.width_mm <= 0.0 || cfg.height_mm <= 0.0 {
        return;
    }
    let Some(tex) = runtime.ensure_texture(ctx, cfg) else {
        return;
    };

    let hw = cfg.width_mm * 0.5;
    let hh = cfg.height_mm * 0.5;
    let rad = cfg.rotation_deg.to_radians();
    let (sin_r, cos_r) = rad.sin_cos();
    let local_corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
    let uvs = [
        Pos2::new(0.0, 0.0),
        Pos2::new(1.0, 0.0),
        Pos2::new(1.0, 1.0),
        Pos2::new(0.0, 1.0),
    ];
    let alpha = (cfg.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let tint = Color32::from_white_alpha(alpha);

    let mut mesh = egui::Mesh::with_texture(tex.id());
    for ((lx, ly), uv) in local_corners.into_iter().zip(uvs) {
        let wx = cfg.x_mm + lx * cos_r - ly * sin_r;
        let wy = cfg.y_mm + lx * sin_r + ly * cos_r;
        let pos = camera.world_to_screen(rect, wx, wy);
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv,
            color: tint,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Handles clicks & draws the 2-point scale calibration overlay when active.
/// Returns `true` if calibration mode is active and captured primary/secondary clicks.
pub fn handle_and_draw_calibration_2d(
    ui: &egui::Ui,
    rect: Rect,
    response: &egui::Response,
    painter: &egui::Painter,
    hover_pos: Option<Pos2>,
    camera: &Camera2D,
    is_de: bool,
    runtime: &mut BackgroundImageRuntime,
) -> bool {
    if !runtime.calibrating {
        return false;
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);

    if response.clicked_by(egui::PointerButton::Secondary) {
        runtime.cancel_calibration();
        return true;
    }
    if response.clicked_by(egui::PointerButton::Primary) {
        if let Some(pos) = response.interact_pointer_pos() {
            let world = camera.screen_to_world(rect, pos);
            if runtime.cal_point_a.is_none() {
                runtime.cal_point_a = Some(world);
            } else if runtime.cal_point_b.is_none() {
                runtime.cal_point_b = Some(world);
            } else {
                runtime.cal_point_a = Some(world);
                runtime.cal_point_b = None;
            }
        }
    }

    let accent = Color32::from_rgb(245, 158, 11);
    let hover_world = hover_pos
        .filter(|p| rect.contains(*p))
        .map(|p| camera.screen_to_world(rect, p));
    if let Some(pa) = runtime.cal_point_a {
        let sa = camera.world_to_screen(rect, pa.x, pa.y);
        draw_crosshair(painter, sa, accent, "A");
        if let Some(pb) = runtime.cal_point_b.or(hover_world) {
            let sb = camera.world_to_screen(rect, pb.x, pb.y);
            painter.line_segment([sa, sb], Stroke::new(2.0, accent));
            if runtime.cal_point_b.is_some() {
                draw_crosshair(painter, sb, accent, "B");
            }
            let dist = (pb.x - pa.x).hypot(pb.y - pa.y);
            let mid = Pos2::new((sa.x + sb.x) * 0.5, (sa.y + sb.y) * 0.5 - 14.0);
            draw_pill(painter, mid, &format!("{dist:.1} mm"), accent);
        }
    }

    let msg = if is_de {
        match (runtime.cal_point_a, runtime.cal_point_b) {
            (None, _) => "Kalibrierung: Punkt A auf dem Bild anklicken (Esc/Rechtsklick = Abbruch)",
            (Some(_), None) => "Kalibrierung: Punkt B auf dem Bild anklicken",
            (Some(_), Some(_)) => "Punkte gesetzt — Realmaß im Tab 'Anlagenplatte' eingeben & anwenden",
        }
    } else {
        match (runtime.cal_point_a, runtime.cal_point_b) {
            (None, _) => "Calibration: Click Point A on background image (Esc/Right-click = Cancel)",
            (Some(_), None) => "Calibration: Click Point B on background image",
            (Some(_), Some(_)) => "Points captured — enter target mm in Board tab & Apply",
        }
    };
    draw_pill(
        painter,
        Pos2::new(rect.center().x, rect.min.y + 24.0),
        msg,
        accent,
    );
    true
}

fn draw_crosshair(painter: &egui::Painter, center: Pos2, color: Color32, tag: &str) {
    let r = 8.0;
    painter.line_segment(
        [Pos2::new(center.x - r, center.y), Pos2::new(center.x + r, center.y)],
        Stroke::new(1.8, color),
    );
    painter.line_segment(
        [Pos2::new(center.x, center.y - r), Pos2::new(center.x, center.y + r)],
        Stroke::new(1.8, color),
    );
    painter.circle_stroke(center, 5.0, Stroke::new(1.6, color));
    painter.text(
        Pos2::new(center.x + 9.0, center.y - 10.0),
        egui::Align2::LEFT_CENTER,
        tag,
        FontId::proportional(11.0),
        color,
    );
}

fn draw_pill(painter: &egui::Painter, center: Pos2, text: &str, border: Color32) {
    let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(11.0), Color32::WHITE);
    let pad = EguiVec2::new(14.0, 6.0);
    let pill = Rect::from_center_size(center, galley.size() + pad);
    painter.rect_filled(pill, 6.0, Color32::from_rgba_unmultiplied(15, 23, 42, 235));
    painter.rect_stroke(pill, 6.0, Stroke::new(1.2, border), egui::StrokeKind::Inside);
    painter.galley(
        Pos2::new(pill.center().x - galley.size().x * 0.5, pill.center().y - galley.size().y * 0.5),
        galley,
        Color32::WHITE,
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgImagePanelAction {
    None,
    ModifiedDiscrete,
    ModifiedContinuous,
    StartCalibration,
}

/// Renders the Board-tab controls for the 2D background image underlay.
pub fn draw_background_image_panel(
    ui: &mut egui::Ui,
    is_de: bool,
    bg_slot: &mut Option<BackgroundImageConfig>,
    baseboards: &[BaseboardConfig],
    runtime: &mut BackgroundImageRuntime,
    status_error: &mut Option<String>,
) -> BgImagePanelAction {
    let mut action = BgImagePanelAction::None;
    ui.add_space(6.0);
    ui.group(|ui| {
        ui.set_min_width(ui.available_width());
        ui.strong(if is_de {
            "Hintergrundbild (2D-Vorlage)"
        } else {
            "Background Image (2D Underlay)"
        });
        ui.small(if is_de {
            "PNG/JPG/WebP laden oder direkt ins 2D-Feld ziehen"
        } else {
            "Load PNG/JPG/WebP or drag & drop onto 2D canvas"
        });
        ui.horizontal(|ui| {
            if ui
                .button(if is_de { "Bild laden…" } else { "Load Image…" })
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                {
                    match std::fs::read(&path) {
                        Ok(bytes) => {
                            let fname =
                                path.file_name().and_then(|n| n.to_str()).map(String::from);
                            match load_background_image_from_bytes(&bytes, fname, baseboards) {
                                Ok((cfg, _)) => {
                                    *bg_slot = Some(cfg);
                                    runtime.invalidate();
                                    runtime.cancel_calibration();
                                    action = BgImagePanelAction::ModifiedDiscrete;
                                }
                                Err(e) => *status_error = Some(e),
                            }
                        }
                        Err(e) => *status_error = Some(format!("Read error: {e}")),
                    }
                }
            }
            if bg_slot.is_some()
                && ui
                    .button(if is_de { "Entfernen" } else { "Clear" })
                    .clicked()
            {
                *bg_slot = None;
                runtime.invalidate();
                runtime.cancel_calibration();
                action = BgImagePanelAction::ModifiedDiscrete;
            }
        });

        if let Some(err) = runtime.decode_error.as_deref() {
            ui.colored_label(Color32::from_rgb(248, 113, 113), err);
        }

        let Some(cfg) = bg_slot.as_mut() else {
            return;
        };
        if let Some(name) = cfg.file_name.as_deref() {
            let dim = runtime
                .pixel_size
                .map(|[w, h]| format!(" ({w}×{h} px)"))
                .unwrap_or_default();
            ui.small(format!("{name}{dim}"));
        }

        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut cfg.visible, if is_de { "Sichtbar" } else { "Visible" })
                .changed()
            {
                action = BgImagePanelAction::ModifiedDiscrete;
            }
            if ui
                .checkbox(&mut cfg.locked, if is_de { "Sperren" } else { "Lock" })
                .changed()
            {
                action = BgImagePanelAction::ModifiedDiscrete;
            }
        });

        ui.horizontal(|ui| {
            ui.label(if is_de { "Deckkraft" } else { "Opacity" });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{:.0}%", cfg.opacity * 100.0)).strong(),
                );
            });
        });
        if crate::theme::railbench_slider(ui, &mut cfg.opacity, 0.05..=1.0, None, None).changed() {
            action = BgImagePanelAction::ModifiedContinuous;
        }

        ui.add_enabled_ui(!cfg.locked, |ui| {
            ui.horizontal(|ui| {
                ui.label("X:");
                if ui
                    .add(egui::DragValue::new(&mut cfg.x_mm).speed(5.0).suffix(" mm"))
                    .changed()
                {
                    action = BgImagePanelAction::ModifiedContinuous;
                }
                ui.label("Y:");
                if ui
                    .add(egui::DragValue::new(&mut cfg.y_mm).speed(5.0).suffix(" mm"))
                    .changed()
                {
                    action = BgImagePanelAction::ModifiedContinuous;
                }
            });
            ui.horizontal(|ui| {
                ui.label(if is_de { "B:" } else { "W:" });
                if ui
                    .add(
                        egui::DragValue::new(&mut cfg.width_mm)
                            .range(10.0..=500_000.0)
                            .speed(5.0)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    action = BgImagePanelAction::ModifiedContinuous;
                }
                ui.label("H:");
                if ui
                    .add(
                        egui::DragValue::new(&mut cfg.height_mm)
                            .range(10.0..=500_000.0)
                            .speed(5.0)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    action = BgImagePanelAction::ModifiedContinuous;
                }
            });
            ui.horizontal(|ui| {
                ui.label(if is_de { "Drehung:" } else { "Rotation:" });
                if ui
                    .add(
                        egui::DragValue::new(&mut cfg.rotation_deg)
                            .range(-180.0..=180.0)
                            .speed(0.5)
                            .suffix("°"),
                    )
                    .changed()
                {
                    action = BgImagePanelAction::ModifiedContinuous;
                }
                if !baseboards.is_empty()
                    && ui
                        .small_button(if is_de { "Zentrieren" } else { "Center" })
                        .clicked()
                {
                    let (cx, cy, _) = boards_center_and_width(baseboards);
                    cfg.x_mm = cx;
                    cfg.y_mm = cy;
                    action = BgImagePanelAction::ModifiedDiscrete;
                }
            });

            ui.separator();
            if !runtime.calibrating {
                if ui
                    .button(if is_de {
                        "2-Punkt-Maßstab kalibrieren…"
                    } else {
                        "2-Point Scale Calibration…"
                    })
                    .clicked()
                {
                    runtime.start_calibration();
                    action = BgImagePanelAction::StartCalibration;
                }
            } else {
                let pa = if runtime.cal_point_a.is_some() { "✓" } else { "–" };
                let pb = if runtime.cal_point_b.is_some() { "✓" } else { "–" };
                ui.small(format!("A: {pa}   B: {pb}"));
                ui.horizontal(|ui| {
                    ui.label(if is_de { "Realmaß:" } else { "Target:" });
                    ui.add(
                        egui::DragValue::new(&mut runtime.cal_real_mm)
                            .range(10.0..=100_000.0)
                            .speed(10.0)
                            .suffix(" mm"),
                    );
                });
                let ready = runtime.cal_point_a.is_some() && runtime.cal_point_b.is_some();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            ready,
                            egui::Button::new(if is_de { "Anwenden" } else { "Apply" }),
                        )
                        .clicked()
                    {
                        if let (Some(a), Some(b)) = (runtime.cal_point_a, runtime.cal_point_b) {
                            match apply_two_point_calibration(cfg, a, b, runtime.cal_real_mm) {
                                Ok(_) => {
                                    runtime.cancel_calibration();
                                    action = BgImagePanelAction::ModifiedDiscrete;
                                }
                                Err(e) => *status_error = Some(e),
                            }
                        }
                    }
                    if ui
                        .button(if is_de { "Abbrechen" } else { "Cancel" })
                        .clicked()
                    {
                        runtime.cancel_calibration();
                    }
                });
            }
        });
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_png_bytes() -> Vec<u8> {
        let mut img = image::RgbaImage::new(4, 2);
        for p in img.pixels_mut() {
            *p = image::Rgba([40, 120, 220, 255]);
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).expect("encode png");
        buf.into_inner()
    }

    #[test]
    fn load_background_image_preserves_aspect_and_decodes_base64() {
        let bytes = tiny_png_bytes();
        let (cfg, px) =
            load_background_image_from_bytes(&bytes, Some("plan.png".into()), &[])
                .expect("load image");
        assert_eq!(px, [4, 2]);
        assert_eq!(cfg.width_mm, 2000.0);
        assert!((cfg.height_mm - 1000.0).abs() < 1e-6);
        assert!(cfg.visible);
        let b64 = cfg.image_data_base64.as_deref().expect("base64 present");
        let (decoded, dpx) = decode_color_image_from_base64(b64).expect("decode roundtrip");
        assert_eq!(dpx, [4, 2]);
        assert_eq!(decoded.size, [4, 2]);
    }

    #[test]
    fn two_point_calibration_scales_dimensions_and_keeps_anchor() {
        let bytes = tiny_png_bytes();
        let (mut cfg, _) =
            load_background_image_from_bytes(&bytes, None, &[]).expect("load image");
        cfg.x_mm = 100.0;
        cfg.y_mm = 50.0;
        cfg.width_mm = 1000.0;
        cfg.height_mm = 500.0;
        let pt_a = Vec2 { x: 100.0, y: 50.0 };
        let pt_b = Vec2 { x: 350.0, y: 50.0 };
        let factor = apply_two_point_calibration(&mut cfg, pt_a, pt_b, 500.0).expect("calibrate");
        assert!((factor - 2.0).abs() < 1e-9);
        assert!((cfg.width_mm - 2000.0).abs() < 1e-6);
        assert!((cfg.height_mm - 1000.0).abs() < 1e-6);
        assert!((cfg.x_mm - 100.0).abs() < 1e-6);
    }

    #[test]
    fn two_point_calibration_rejects_coincident_or_invalid_distance() {
        let bytes = tiny_png_bytes();
        let (mut cfg, _) = load_background_image_from_bytes(&bytes, None, &[]).expect("load");
        let pt = Vec2 { x: 10.0, y: 20.0 };
        assert!(apply_two_point_calibration(&mut cfg, pt, pt, 500.0).is_err());
        assert!(
            apply_two_point_calibration(&mut cfg, pt, Vec2 { x: 50.0, y: 20.0 }, 0.0).is_err()
        );
    }
}
