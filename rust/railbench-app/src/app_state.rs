use crate::*;

pub(crate) const MAX_UNDO_STEPS: usize = 60;
pub(crate) const MIN_UNDO_STEPS: usize = 8;
pub(crate) const UNDO_MEMORY_BUDGET_BYTES: usize = 48 * 1024 * 1024;

pub(crate) fn estimate_layout_ram_bytes(layout: &Layout) -> usize {
    let pieces_bytes = layout.pieces.len() * 640
        + layout
            .pieces
            .iter()
            .map(|p| p.connectors.len() * 48)
            .sum::<usize>();
    // Note: `Model3D::file_data` is a shared `Arc<str>` across undo snapshots, so only count per-model struct overhead.
    let models_bytes = layout.models.as_ref().map_or(0, |ms| {
        ms.len() * 320
            + ms.iter()
                .filter_map(|m| m.mountain_path.as_ref())
                .map(|path| path.len() * 32)
                .sum::<usize>()
    });
    let layers_bytes = layout.layers.as_ref().map_or(0, |ls| ls.len() * 256);
    let boards_bytes = layout.baseboards.as_ref().map_or(0, |bs| bs.len() * 256);
    pieces_bytes + models_bytes + layers_bytes + boards_bytes + 512
}

pub(crate) fn dedup_model_file_data(models: &mut [Model3D], library: &[Model3D]) {
    let mut seen: HashSet<Arc<str>> = HashSet::new();
    for m in library {
        if let Some(ref fd) = m.file_data {
            seen.insert(Arc::clone(fd));
        }
    }
    for m in models {
        if let Some(ref fd) = m.file_data {
            if let Some(existing) = seen.get(fd) {
                m.file_data = Some(Arc::clone(existing));
            } else {
                seen.insert(Arc::clone(fd));
            }
        }
    }
}


pub(crate) fn handle_window_resize_borders(ctx: &egui::Context) {
    crate::theme::draw_window_g2_chrome(ctx);
    let is_max_or_full = ctx.input(|i| {
        i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
    });
    if is_max_or_full {
        return;
    }
    let screen = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let margin = 5.0_f32;
    let left = pos.x <= screen.min.x + margin;
    let right = pos.x >= screen.max.x - margin;
    let top = pos.y <= screen.min.y + margin;
    let bottom = pos.y >= screen.max.y - margin;

    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe)),
        (_, true, true, _) => Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw)),
        (true, _, _, true) => Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw)),
        (_, true, _, true) => Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe)),
        (true, _, _, _) => Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal)),
        (_, true, _, _) => Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal)),
        (_, _, true, _) => Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical)),
        (_, _, _, true) => Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical)),
        _ => None,
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
        }
    }
}

pub(crate) fn make_empty_layout() -> Layout {
    make_empty_layout_for_lang(true)
}

pub(crate) fn make_empty_layout_for_lang(is_de: bool) -> Layout {
    let default_board = BaseboardConfig {
        id: Some("board-1".into()),
        name: Some(if is_de { "Tisch" } else { "Table" }.into()),
        enabled: true,
        shape: Some("rect".into()),
        custom_polygon: None,
        triangle_type: None,
        width: 2400.0,
        depth: 1200.0,
        rotation: Some(0.0),
        l_wing_width: None,
        l_wing_depth: None,
        l_side: None,
        u_left_wing_width: None,
        u_right_wing_width: None,
        u_back_depth: None,
        t_bar_depth: None,
        t_stem_width: None,
        position_mode: "center".into(),
        custom_x: Some(0.0),
        custom_y: Some(0.0),
        style: "wood".into(),
        corner_radius: Some(12.0),
        show_dimensions: Some(true),
        module_profile: None,
    };
    let mut layer = default_layer();
    if !is_de {
        layer.name = "Layer 0".into();
    }
    Layout {
        name: if is_de { "Neue Anlage" } else { "New Layout" }.into(),
        scale: "H0".into(),
        pieces: Vec::new(),
        models: Some(Vec::new()),
        feed_voltage: Some(16.0),
        catenary_feed_voltage: None,
        catenary_circuit_mode: None,
        loco_current_ma: Some(450.0),
        loco_count: Some(1),
        train_current_amps: None,
        turnout_lantern_current_ma: Some(20.0),
        turnout_decoder_current_ma: Some(15.0),
        layers: Some(vec![layer]),
        active_layer_id: Some("layer-1".into()),
        baseboard: Some(default_board.clone()),
        baseboards: Some(vec![default_board]),
        terrain_field: None,
        simulation: None,
        background_image: None,
    }
}

impl RailbenchApp {
    pub fn apply_auto_ramp_one_shot(&mut self) {
        if let Some((chain, start_h, end_h)) =
            ramp_tools::calculate_auto_ramp(&self.layout, &self.selected, &self.catalogs)
        {
            if (end_h - start_h).abs() >= 0.2 {
                self.push_undo();
                match ramp_tools::apply_auto_ramp_for_chain(
                    &mut self.layout,
                    &self.catalogs,
                    &chain,
                    start_h,
                    end_h,
                    self.ramp_profile,
                ) {
                    Ok(sum) => {
                        self.mark_layout_dirty();
                        let msg = if self.lang == Lang::De {
                            format!(
                                "Auto-Rampe: {:.0} -> {:.0} mm ueber {} Gleise ({:.1}%)",
                                start_h, end_h, sum.piece_count, sum.max_gradient_pct
                            )
                        } else {
                            format!(
                                "Auto-Ramp: {:.0} -> {:.0} mm across {} pieces ({:.1}%)",
                                start_h, end_h, sum.piece_count, sum.max_gradient_pct
                            )
                        };
                        self.show_toast(msg);
                        return;
                    }
                    Err(e) => self.status_message = Some(e),
                }
            }
        }
        self.height_tab = 1;
        self.show_height_dialog = true;
    }

    pub fn run_close_gap(&mut self) {
        let mut temp_layout = self.layout.clone();
        let mut temp_seq = self.next_piece_seq;
        match cad_tools::close_gap_between_selected(
            &mut temp_layout,
            &self.catalogs,
            &self.selected,
            &mut temp_seq,
            self.selected_catalog_idx,
        ) {
            Ok((added, msg)) => {
                self.push_undo();
                self.layout = temp_layout;
                self.next_piece_seq = temp_seq;
                self.selected.clear();
                for id in added {
                    self.selected.insert(id);
                }
                self.status_message = Some(msg);
                self.mark_layout_dirty();
            }
            Err(err) => {
                self.status_message = Some(err);
            }
        }
    }

    pub fn run_parallel_tracks(&mut self) {
        if let Some(first_id) = self.selected.iter().next() {
            if let Some(p) = self.layout.pieces.iter().find(|pc| &pc.id == first_id) {
                let is_default = (self.cad_tools.parallel_spacing_mm - 64.3).abs() < 0.05;
                if is_default {
                    self.cad_tools.parallel_spacing_mm =
                        cad_tools::CadToolsState::default_spacing_for_catalog(
                            &self.layout.scale,
                            &p.catalog_id,
                        );
                }
            }
        }
        let mut temp_layout = self.layout.clone();
        let mut temp_seq = self.next_piece_seq;
        match cad_tools::generate_parallel_tracks(
            &mut temp_layout,
            &self.catalogs,
            &self.selected,
            self.cad_tools.parallel_spacing_mm,
            self.cad_tools.parallel_side,
            &mut temp_seq,
        ) {
            Ok(added) => {
                let cnt = added.len();
                self.push_undo();
                self.layout = temp_layout;
                self.next_piece_seq = temp_seq;
                self.selected.clear();
                for id in added {
                    self.selected.insert(id);
                }
                self.status_message = Some(format!(
                    "Generated {cnt} parallel track piece(s) ({:.1} mm)",
                    self.cad_tools.parallel_spacing_mm
                ));
                self.mark_layout_dirty();
            }
            Err(err) => {
                self.status_message = Some(err);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct BomUiState {
    pub category: String,
    pub only_missing: bool,
    pub module_filter: Option<String>,
    pub export_module_filter: Option<String>,
    pub insert_module_rot_deg: f64,
}

impl Default for BomUiState {
    fn default() -> Self {
        Self {
            category: "all".into(),
            only_missing: false,
            module_filter: None,
            export_module_filter: None,
            insert_module_rot_deg: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LayerDialogState {
    pub show: bool,
    pub edit_id: Option<String>,
    pub name: String,
    pub height_mm: f64,
    pub color: String,
    pub wood_mode: String,
    pub wood_thickness: f64,
    pub focus_name: bool,
    pub custom_color_open: bool,
}

impl Default for LayerDialogState {
    fn default() -> Self {
        Self {
            show: false,
            edit_id: None,
            name: String::new(),
            height_mm: 0.0,
            color: "#38bdf8".into(),
            wood_mode: "none".into(),
            wood_thickness: 10.0,
            focus_name: false,
            custom_color_open: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RampGenState {
    pub shape: RampShape,
    pub curve_left: bool,
    pub target_h: f64,
    pub max_grade: f64,
    pub helix_turns: f64,
    pub curve_id: Option<String>,
    pub anchor_piece_id: Option<String>,
    pub pick_mode: bool,
    pub target_layer_choice: String,
    pub preview_pieces: Vec<railbench_core::types::TrackPiece>,
    pub conn_idx: Option<usize>,
    pub target_layer_id: Option<String>,
    pub slope_up: bool,
    pub arc_angle_deg: f64,
}

impl Default for RampGenState {
    fn default() -> Self {
        Self {
            shape: RampShape::Straight,
            curve_left: false,
            target_h: 80.0,
            max_grade: 2.8,
            helix_turns: 0.0,
            curve_id: None,
            anchor_piece_id: None,
            pick_mode: false,
            target_layer_choice: String::new(),
            preview_pieces: Vec::new(),
            conn_idx: None,
            target_layer_id: None,
            slope_up: true,
            arc_angle_deg: 180.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CabUiState {
    pub show_window: bool,
    pub view_layout: u8,
    pub stellwerk_zoom: f32,
    pub stellwerk_pan: [f32; 2],
    pub stellwerk_split_layers: bool,
    pub stellwerk_selected_layer: Option<String>,
    pub stellwerk_layer_views: HashMap<String, (f32, [f32; 2])>,
    pub camera_mode: viewer3d::CabCameraMode,
    pub look_yaw: f32,
    pub look_pitch: f32,
    pub cam_smooth: ui_panels::CabCameraSmoother,
    pub route_pick_mode: bool,
    pub route_start_piece: Option<String>,
    pub pending_route: Option<railbench_core::types::SavedRoute>,
    pub route_name_draft: String,
    /// Interactive stop picker & dedicated Automation (*Automatik*) panel next to Signal Box.
    pub show_automation_panel: bool,
    pub line_pick_vehicle_id: Option<String>,
    pub line_pick_stage: u8,
}

impl Default for CabUiState {
    fn default() -> Self {
        Self {
            show_window: false,
            view_layout: 2,
            stellwerk_zoom: 1.0,
            stellwerk_pan: [0.0, 0.0],
            stellwerk_split_layers: true,
            stellwerk_selected_layer: None,
            stellwerk_layer_views: HashMap::new(),
            camera_mode: viewer3d::CabCameraMode::Cab,
            look_yaw: 0.0,
            look_pitch: 0.0,
            cam_smooth: ui_panels::CabCameraSmoother::default(),
            route_pick_mode: false,
            route_start_piece: None,
            pending_route: None,
            route_name_draft: String::new(),
            show_automation_panel: false,
            line_pick_vehicle_id: None,
            line_pick_stage: 0,
        }
    }
}

