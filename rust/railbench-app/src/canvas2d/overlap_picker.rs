//! 2D selection list for overlapping tracks/roads.
//!
//! When the option "Auswahlliste bei überlagerten Gleisen/Straßen" is on and a click hits a
//! track or road that is covered by another one by at least 60 % in x and y, a small list
//! pops up at the click point. Each entry shows the article/description and the height; hovering
//! an entry highlights the piece, clicking it selects it.

use super::*;

const PICKER_ID: &str = "railbench_overlap_picker_2d";

#[derive(Clone, Debug)]
pub(super) struct OverlapPickerState {
    /// Click position in world coordinates (the list follows pan/zoom).
    pub world: Vec2,
    /// Candidate piece ids, closest hit first.
    pub candidates: Vec<String>,
    pub shift: bool,
    pub alt: bool,
    /// Pass in which the list was opened (the opening click must not close it again).
    pub opened_pass: u64,
}

fn picker_id() -> egui::Id {
    egui::Id::new(PICKER_ID)
}

pub(super) fn open_overlap_picker(ctx: &egui::Context, state: OverlapPickerState) {
    ctx.data_mut(|d| d.insert_temp(picker_id(), state));
}

pub(super) fn close_overlap_picker(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<OverlapPickerState>(picker_id()));
}

pub(super) fn overlap_picker_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<OverlapPickerState>(picker_id()).is_some())
}

/// Selects `id` like a normal canvas click: expands to its group unless Alt is held,
/// Shift adds/removes instead of replacing the selection.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_click_selection(
    layout: &Layout,
    catalogs: &[Catalog],
    selected: &mut HashSet<String>,
    id: &str,
    shift: bool,
    alt: bool,
    layer_protection: bool,
    selection_scope: crate::SelectionScope,
) {
    if !shift {
        selected.clear();
    }
    let group_ids: Vec<String> = if !alt {
        layout
            .pieces
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.group_id.clone())
            .map(|gid| {
                layout
                    .pieces
                    .iter()
                    .filter(|p| {
                        p.group_id.as_deref() == Some(gid.as_str())
                            && selection_scope.allows_piece(catalogs, p)
                            && is_layer_editable_with_protection(layout, p.layer_id.as_deref(), layer_protection)
                    })
                    .map(|p| p.id.clone())
                    .collect()
            })
            .unwrap_or_else(|| vec![id.to_string()])
    } else {
        vec![id.to_string()]
    };
    if shift && selected.contains(id) {
        for gid in &group_ids {
            selected.remove(gid);
        }
    } else {
        for gid in group_ids {
            selected.insert(gid);
        }
    }
}

/// Text shown for one candidate: (title, description, height line).
pub(super) fn candidate_texts(layout: &Layout, catalogs: &[Catalog], piece: &TrackPiece, is_de: bool) -> (String, String, String) {
    let entry = find_entry(catalogs, &piece.catalog_id);
    let is_road = entry.is_some_and(|e| e.is_road == Some(true));
    let kind = match (is_road, is_de) {
        (true, true) => "Straße",
        (true, false) => "Road",
        (false, true) => "Gleis",
        (false, false) => "Track",
    };
    let name = entry
        .map(|e| crate::catalog::localized_entry_name(e, is_de))
        .unwrap_or("");
    let title = if name.is_empty() {
        format!("{kind} #{}", piece.catalog_id)
    } else {
        format!("{kind} #{} · {name}", piece.catalog_id)
    };
    let desc = entry
        .map(|e| crate::catalog::localized_entry_description(e, is_de))
        .unwrap_or("")
        .to_string();

    let lid = piece.layer_id.as_deref().unwrap_or("layer-1");
    let layer = layout.layers.as_ref().and_then(|ls| ls.iter().find(|l| l.id == lid));
    let layer_h = layer.and_then(|l| l.height_mm).unwrap_or(0.0);
    let layer_name = layer.map(|l| l.name.as_str()).unwrap_or(if is_de { "Ebene 0" } else { "Layer 0" });
    let h0 = layer_h + piece.elevation.map_or(0.0, |e| e.start);
    let h1 = layer_h + piece.elevation.map_or(0.0, |e| e.end);
    let h_label = if is_de { "Höhe" } else { "Height" };
    let height = if (h1 - h0).abs() < 0.05 {
        format!("{h_label}: {h0:.1} mm · {layer_name}")
    } else {
        format!("{h_label}: {h0:.1} -> {h1:.1} mm · {layer_name}")
    };
    (title, desc, height)
}

/// Draws the open selection list (if any). Returns true when the selection changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_overlap_picker(
    ui: &mut egui::Ui,
    rect: Rect,
    response: &egui::Response,
    painter: &egui::Painter,
    layout: &Layout,
    cache: &Canvas2DCache,
    catalogs: &[Catalog],
    camera: &Camera2D,
    selected: &mut HashSet<String>,
    layer_protection: bool,
    selection_scope: crate::SelectionScope,
    is_de: bool,
    dark_mode: bool,
) -> bool {
    let ctx = ui.ctx().clone();
    let Some(state) = ctx.data(|d| d.get_temp::<OverlapPickerState>(picker_id())) else {
        return false;
    };
    if !cache.overlap_picker_enabled {
        close_overlap_picker(&ctx);
        return false;
    }

    // Drop candidates that no longer exist (deleted/undo) and close if nothing to choose remains
    let candidates: Vec<(usize, &TrackPiece)> = state
        .candidates
        .iter()
        .filter_map(|id| {
            cache
                .piece_id_to_idx
                .get(id)
                .copied()
                .filter(|&i| layout.pieces.get(i).is_some_and(|p| &p.id == id))
                .or_else(|| layout.pieces.iter().position(|p| &p.id == id))
                .map(|i| (i, &layout.pieces[i]))
        })
        .collect();
    let this_pass = ctx.cumulative_pass_nr();
    let canvas_clicked = this_pass != state.opened_pass
        && (response.clicked() || response.secondary_clicked() || response.drag_started());
    if candidates.len() < 2 || canvas_clicked || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close_overlap_picker(&ctx);
        return false;
    }

    let anchor = camera.world_to_screen(rect, state.world.x, state.world.y) + egui::vec2(14.0, 10.0);
    let (bg, border, text_main, text_sub, accent, hover_bg) = if dark_mode {
        (
            Color32::from_rgba_unmultiplied(15, 23, 42, 242),
            Color32::from_rgba_unmultiplied(148, 163, 184, 70),
            Color32::from_rgb(241, 245, 249),
            Color32::from_rgb(148, 163, 184),
            Color32::from_rgb(56, 189, 248),
            Color32::from_rgba_unmultiplied(56, 189, 248, 36),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 246),
            Color32::from_rgba_unmultiplied(15, 23, 42, 40),
            Color32::from_rgb(20, 24, 31),
            Color32::from_rgb(82, 88, 98),
            Color32::from_rgb(2, 132, 199),
            Color32::from_rgba_unmultiplied(2, 132, 199, 26),
        )
    };

    let mut picked: Option<String> = None;
    let mut hovered_idx: Option<usize> = None;

    egui::Area::new(picker_id().with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .constrain_to(rect)
        .show(&ctx, |ui| {
            egui::Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, border))
                .corner_radius(egui::CornerRadius::same(9))
                .inner_margin(egui::Margin::same(6))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(if dark_mode { 120 } else { 48 }),
                })
                .show(ui, |ui| {
                    ui.set_max_width(340.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(if is_de { "Überlagerte Objekte" } else { "Overlapping objects" })
                                    .strong()
                                    .size(11.5)
                                    .color(text_main),
                            )
                            .selectable(false),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(if is_de { "– bitte auswählen" } else { "– pick one" })
                                    .size(10.5)
                                    .color(text_sub),
                            )
                            .selectable(false),
                        );
                    });
                    ui.add_space(2.0);

                    for (row_no, &(pidx, piece)) in candidates.iter().enumerate() {
                        let (title, desc, height) = candidate_texts(layout, catalogs, piece, is_de);
                        let is_sel = selected.contains(&piece.id);
                        let row = egui::Frame::new()
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width().max(260.0));
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&title)
                                                .strong()
                                                .size(11.5)
                                                .color(if is_sel { accent } else { text_main }),
                                        )
                                        .selectable(false)
                                        .truncate(),
                                    );
                                    if !desc.is_empty() {
                                        ui.add(
                                            egui::Label::new(egui::RichText::new(&desc).size(10.0).color(text_sub))
                                                .selectable(false)
                                                .wrap(),
                                        );
                                    }
                                    ui.add(
                                        egui::Label::new(egui::RichText::new(&height).size(10.5).color(text_main))
                                            .selectable(false),
                                    );
                                });
                            })
                            .response;
                        let resp = ui.interact(row.rect, picker_id().with(("row", row_no)), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(row.rect, 6.0, hover_bg);
                            hovered_idx = Some(pidx);
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            picked = Some(piece.id.clone());
                        }
                    }
                });
        });

    // Highlight the hovered candidate on the canvas so the user sees which one it is
    if let Some(g) = hovered_idx.and_then(|i| cache.pieces.get(i)) {
        let stroke = Stroke::new(5.0_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 210));
        for branch in &g.branches {
            let pts: Vec<Pos2> = branch.iter().map(|p| camera.world_to_screen(rect, p.x, p.y)).collect();
            if pts.len() >= 2 {
                painter.add(egui::Shape::line(pts, stroke));
            }
        }
        if let PieceHitShape::Circle { cx, cy, radius } = g.hit_shape {
            let c = camera.world_to_screen(rect, cx, cy);
            painter.circle_stroke(c, (radius * camera.zoom as f64) as f32, stroke);
        }
    }

    if let Some(id) = picked {
        apply_click_selection(
            layout,
            catalogs,
            selected,
            &id,
            state.shift,
            state.alt,
            layer_protection,
            selection_scope,
        );
        close_overlap_picker(&ctx);
        return true;
    }
    false
}
