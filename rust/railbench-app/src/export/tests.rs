use super::*;
use crate::catalog::{builtin_catalogs, create_piece};
use railbench_core::types::{BaseboardConfig, Layer, Model3D, Transform};

fn sample_export_layout() -> (Layout, Vec<Catalog>) {
    let catalogs = builtin_catalogs();
    let straight = find_entry(&catalogs, "24188").unwrap();
    let curve = find_entry(&catalogs, "24130").unwrap();
    let p1 = create_piece("p1".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let p2 = create_piece("p2".into(), curve, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, Some("layer-2".into()));
    let m1 = Model3D {
        id: "m1".into(),
        name: "Bahnhof".into(),
        category: "buildings".into(),
        transform: Transform { x: 100.0, y: -120.0, rotation: 0.0 },
        elevation: Some(0.0),
        scale: Some(1.0),
        layer_id: Some("layer-1".into()),
        width: 320.0,
        depth: 140.0,
        height: 120.0,
        model_type: "builtin".into(),
        builtin_id: Some("station".into()),
        mountain_style: None,
        mountain_path: None,
        ground_terrain_type: None,
        file_data: None,
        file_name: None,
    };
    let bb = BaseboardConfig {
        id: Some("board-1".into()),
        name: Some("Tisch".into()),
        enabled: true,
        shape: Some("l-shape".into()),
        custom_polygon: None,
        triangle_type: None,
        width: 2400.0,
        depth: 1200.0,
        rotation: Some(0.0),
        l_wing_width: Some(800.0),
        l_wing_depth: Some(600.0),
        l_side: Some("left".into()),
        u_left_wing_width: None,
        u_right_wing_width: None,
        u_back_depth: None,
        t_bar_depth: None,
        t_stem_width: None,
        position_mode: "center".into(),
        custom_x: None,
        custom_y: None,
        style: "wood".into(),
        corner_radius: Some(12.0),
        show_dimensions: Some(true),
        module_profile: None,
    };
    let layout = Layout {
        name: "ExportTest".into(),
        scale: "H0".into(),
        pieces: vec![p1, p2],
        models: Some(vec![m1]),
        feed_voltage: Some(16.0),
        catenary_feed_voltage: Some(15.0),
        catenary_circuit_mode: Some("separate".into()),
        loco_current_ma: Some(450.0),
        loco_count: Some(2),
        train_current_amps: None,
        turnout_lantern_current_ma: Some(20.0),
        turnout_decoder_current_ma: Some(15.0),
        layers: Some(vec![
            Layer {
                id: "layer-1".into(),
                name: "Ebene 0".into(),
                color: Some("#38bdf8".into()),
                visible: true,
                locked: false,
                height_mm: Some(0.0),
                wood_plate_mode: Some("table".into()),
                wood_plate_thickness_mm: Some(20.0),
                wood_plate_style: None,
                plates: None,
                terrain_field: None,
            },
            Layer {
                id: "layer-2".into(),
                name: "Ebene 1".into(),
                color: Some("#f59e0b".into()),
                visible: true,
                locked: false,
                height_mm: Some(85.0),
                wood_plate_mode: None,
                wood_plate_thickness_mm: None,
                wood_plate_style: None,
                plates: None,
                terrain_field: None,
            },
        ]),
        active_layer_id: Some("layer-1".into()),
        baseboard: Some(bb.clone()),
        baseboards: Some(vec![bb]),
        terrain_field: None,
        simulation: None,
        background_image: None,
    };
    (layout, catalogs)
}

#[test]
fn bom_summary_and_csv_separate_tracks_roads_and_models() {
    let (layout, catalogs) = sample_export_layout();
    let sum = get_piece_list_summary(&layout, &catalogs, true);
    assert_eq!(sum.tracks.total_pieces, 2);
    assert_eq!(sum.total_buildings, 1);
    assert_eq!(sum.total_objects, 3);
    let csv = export_bom_csv(&layout, &catalogs, false);
    assert!(csv.contains("24188"));
    assert!(csv.contains("24130"));
    assert!(csv.contains("Bahnhof"));
    assert!(csv.contains("--- 1. Railway Tracks ---"));

    let mut owned = std::collections::BTreeMap::new();
    owned.insert("24188".to_string(), 3); // excess owned caps at needed = 1
    owned.insert(bom_model_inventory_key("Bahnhof"), 1);
    let totals = compute_bom_inventory_totals(&layout, &catalogs, &owned);
    assert_eq!(totals.needed, 3);
    assert_eq!(totals.owned_covered, 2);
    assert_eq!(totals.missing, 1);

    let csv_en = export_bom_csv_with_inventory(&layout, &catalogs, &owned, false);
    assert!(csv_en.contains("Part List for Layout:"));
    assert!(csv_en.contains("Needed;Owned;Missing;Track Length (m)"));
    assert!(csv_en.contains(";1;3;0;"));
    assert!(csv_en.contains(";1;0;1;"));
    assert!(csv_en.contains("3;2;1"));
    assert!(!csv_en.to_ascii_lowercase().contains("price"));

    let csv_de = export_bom_csv_with_inventory(&layout, &catalogs, &owned, true);
    assert!(csv_de.contains("Benoetigt;Vorhanden;Fehlt;Laenge (m)"));
    assert!(csv_de.contains("--- Gesamtbestand ---"));
    assert!(!csv_de.to_ascii_lowercase().contains("preis"));
}

#[test]
fn xml_export_includes_multi_table_layers_pieces_and_models() {
    let (layout, catalogs) = sample_export_layout();
    let xml = export_layout_xml(&layout);
    assert!(xml.starts_with("<?xml"));
    assert!(xml.contains("<baseboards>"));
    assert!(xml.contains("shape=\"l-shape\""));
    assert!(xml.contains("<layers activeLayerId=\"layer-1\">"));
    assert!(xml.contains("catalogId=\"24188\""));
    assert!(xml.contains("<model id=\"m1\""));

    let imported = import_layout_xml(&xml, &catalogs).expect("import_layout_xml failed");
    assert_eq!(imported.name, layout.name);
    assert_eq!(imported.scale, layout.scale);
    assert_eq!(imported.pieces.len(), layout.pieces.len());
    assert_eq!(imported.pieces[0].catalog_id, "24188");
    assert_eq!(imported.models.as_ref().map(|m| m.len()), Some(1));
    assert_eq!(imported.layers.as_ref().map(|l| l.len()), Some(2));
    assert_eq!(imported.baseboards.as_ref().map(|b| b.len()), Some(1));
    assert_eq!(
        imported.baseboards.as_ref().unwrap()[0].shape.as_deref(),
        Some("l-shape")
    );
}

#[test]
fn svg_and_multipage_pdf_export_valid_structure() {
    let (layout, catalogs) = sample_export_layout();
    let opts = BlueprintExportOptions {
        include_overview: true,
        include_layer_pages: true,
        include_bom_page: true,
        ..Default::default()
    };
    let svg = export_layout_svg_with_options(&layout, &catalogs, &opts);
    assert!(svg.contains("<polygon points="));
    assert!(svg.contains("<polyline points="));

    let pdf_bytes = export_layout_pdf_with_options(&layout, &catalogs, &opts, false);
    let pdf_text = String::from_utf8_lossy(&pdf_bytes);
    assert!(pdf_text.starts_with("%PDF-1.4"));
    assert!(pdf_text.contains("/Count 4"));
    assert!(pdf_text.contains("Part List"));
    assert!(!pdf_text.contains("Bill of Materials"));
    assert!(pdf_text.contains("%%EOF"));

    let mut tt_layout = layout.clone();
    let tt_entry = find_entry(&catalogs, "74862").expect("74862 turntable");
    let tf_entry = find_entry(&catalogs, "72941").expect("72941 transfer table");
    tt_layout.pieces.push(create_piece(
        "tt1".into(),
        tt_entry,
        Transform {
            x: 600.0,
            y: 400.0,
            rotation: 15.0,
        },
        Some("layer-1".into()),
    ));
    tt_layout.pieces.push(create_piece(
        "tf1".into(),
        tf_entry,
        Transform {
            x: 1100.0,
            y: 300.0,
            rotation: 30.0,
        },
        Some("layer-1".into()),
    ));
    let tt_svg = export_layout_svg_with_options(&tt_layout, &catalogs, &opts);
    assert!(tt_svg.contains("<circle cx=\"600.0\" cy=\"400.0\" r=\"189.0\""));
    assert!(tt_svg.contains("<polygon points="));
    assert!(tt_svg.contains("74862"));
    assert!(tt_svg.contains("72941"));

    let tt_pdf = export_layout_pdf_with_options(&tt_layout, &catalogs, &opts, false);
    let tt_pdf_text = String::from_utf8_lossy(&tt_pdf);
    assert!(tt_pdf_text.starts_with("%PDF-1.4"));
    assert!(tt_pdf_text.contains("74862"));
    assert!(tt_pdf_text.contains("72941"));
    assert!(tt_pdf_text.contains("%%EOF"));
}

#[test]
fn svg_and_pdf_grid_and_electrical_annotations_plus_xml_roundtrip() {
    let catalogs = builtin_catalogs();
    let e24188 = find_entry(&catalogs, "24188").expect("24188");
    let mut p0 = create_piece(
        "elec-1".into(),
        e24188,
        Transform { x: 100.0, y: 100.0, rotation: 0.0 },
        Some("layer-1".into()),
    );
    p0.power_feed = Some(true);
    p0.is_isolator = Some(true);
    p0.isolated_connector_index = Some(1);
    p0.has_signal = Some(true);
    p0.signal_side = Some("left".into());
    p0.signal_direction = Some("backward".into());
    p0.group_id = Some("grp-1".into());
    p0.elevation = Some(railbench_core::types::Elevation { start: 35.0, end: 45.0 });

    let layout = Layout {
        name: "Grid & Elec".into(),
        scale: "H0".into(),
        pieces: vec![p0],
        models: None,
        feed_voltage: Some(16.0),
        catenary_feed_voltage: None,
        catenary_circuit_mode: None,
        loco_current_ma: None,
        loco_count: None,
        train_current_amps: None,
        turnout_lantern_current_ma: None,
        turnout_decoder_current_ma: None,
        layers: None,
        active_layer_id: None,
        baseboard: None,
        baseboards: None,
        terrain_field: None,
        simulation: None,
        background_image: None,
    };
    let opts = BlueprintExportOptions {
        show_grid: true,
        show_electrical: true,
        ..Default::default()
    };
    let svg = export_layout_svg_with_options(&layout, &catalogs, &opts);
    assert!(svg.contains("<line x1="));
    assert!(svg.contains("+40mm"));
    let pdf = export_layout_pdf_with_options(&layout, &catalogs, &opts, false);
    let pdf_txt = String::from_utf8_lossy(&pdf);
    assert!(pdf_txt.contains("+PWR"));
    assert!(pdf_txt.contains("SIG"));
    assert!(pdf_txt.contains("+40mm"));

    let xml = super::export_layout_xml(&layout);
    let imported = super::import_layout_xml(&xml, &catalogs).expect("xml re-imports");
    let rp = &imported.pieces[0];
    assert_eq!(rp.isolated_connector_index, Some(1));
    assert_eq!(rp.signal_side.as_deref(), Some("left"));
    assert_eq!(rp.signal_direction.as_deref(), Some("backward"));
    assert_eq!(rp.group_id.as_deref(), Some("grp-1"));
}

#[test]
fn tiled_poster_1to1_pdf_generates_index_tiles_and_calibration_bar() {
    let catalogs = builtin_catalogs();
    let e24188 = find_entry(&catalogs, "24188").expect("24188");
    let p0 = create_piece(
        "tile-0".into(),
        e24188,
        Transform { x: 0.0, y: 0.0, rotation: 0.0 },
        Some("layer-1".into()),
    );
    let p1 = create_piece(
        "tile-1".into(),
        e24188,
        Transform { x: 600.0, y: 0.0, rotation: 0.0 },
        Some("layer-1".into()),
    );
    let layout = Layout {
        name: "PosterTest".into(),
        scale: "H0".into(),
        pieces: vec![p0, p1],
        models: None,
        feed_voltage: None,
        catenary_feed_voltage: None,
        catenary_circuit_mode: None,
        loco_current_ma: None,
        loco_count: None,
        train_current_amps: None,
        turnout_lantern_current_ma: None,
        turnout_decoder_current_ma: None,
        layers: None,
        active_layer_id: None,
        baseboard: None,
        baseboards: None,
        terrain_field: None,
        simulation: None,
        background_image: None,
    };
    let opts = BlueprintExportOptions {
        tiled_1to1_mode: true,
        paper_format: PaperFormat::A4,
        tile_overlap_mm: 10.0,
        tile_skip_empty: true,
        tile_include_index_page: true,
        ..Default::default()
    };
    let plan = compute_tile_grid_plan(&layout, &catalogs, &opts);
    assert!(plan.cols >= 2, "expected multiple horizontal 1:1 tiles, got {}", plan.cols);
    assert!(plan.non_empty_count >= 2);
    assert_eq!(plan.tiles[0].label, "A1");

    let pdf = export_layout_pdf_with_options(&layout, &catalogs, &opts, false);
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.starts_with("%PDF-1.4"));
    assert!(text.contains("/Type /Pages"));
    assert!(text.contains("100 mm Check Scale"));
    assert!(text.contains("1:1 Tiled Template"));
    assert!(text.contains("%%EOF"));
}

#[test]
fn pdf_mountain_and_heightfield_render_2d_topographic_contours_and_peaks() {
    use railbench_core::types::{MountainBrushNode, TerrainHeightfield};
    use std::sync::Arc;

    let catalogs = builtin_catalogs();
    let e24188 = find_entry(&catalogs, "24188").expect("24188");
    let p0 = create_piece(
        "t-tun".into(),
        e24188,
        Transform { x: 400.0, y: 400.0, rotation: 0.0 },
        Some("layer-1".into()),
    );
    let mtn = Model3D {
        id: "mtn-1".into(),
        name: "Alpenberg".into(),
        category: "scenery".into(),
        transform: Transform { x: 500.0, y: 400.0, rotation: 0.0 },
        elevation: Some(0.0),
        scale: Some(1.0),
        layer_id: Some("layer-1".into()),
        width: 480.0,
        depth: 360.0,
        height: 180.0,
        model_type: "builtin".into(),
        builtin_id: Some("mountain".into()),
        mountain_style: Some("alpine".into()),
        mountain_path: Some(vec![
            MountainBrushNode { x: -80.0, y: 0.0, radius: 140.0, height: 150.0 },
            MountainBrushNode { x: 80.0, y: 0.0, radius: 130.0, height: 180.0 },
        ]),
        ground_terrain_type: None,
        file_data: None,
        file_name: None,
    };

    // Brushed heightfield peak centered around (250, 250) on a 1200x800 baseboard
    let cols = 13usize;
    let rows = 9usize;
    let mut heights = vec![0.0_f32; cols * rows];
    let mut materials = vec![0_u8; cols * rows];
    for iz in 0..rows {
        for ix in 0..cols {
            let wx = ix as f32 * 100.0;
            let wz = iz as f32 * 100.0;
            let d = ((wx - 250.0).powi(2) + (wz - 250.0).powi(2)).sqrt();
            if d < 180.0 {
                heights[iz * cols + ix] = 140.0 * (1.0 - d / 180.0);
                materials[iz * cols + ix] = 3;
            }
        }
    }
    let hf = TerrainHeightfield {
        cols,
        rows,
        min_x: 0.0,
        min_z: 0.0,
        max_x: 1200.0,
        max_z: 800.0,
        heights: Arc::new(heights),
        materials: Arc::new(materials),
        revision: 1,
    };

    let layout = Layout {
        name: "TopoMountainPdf".into(),
        scale: "H0".into(),
        pieces: vec![p0],
        models: Some(vec![mtn]),
        feed_voltage: None,
        catenary_feed_voltage: None,
        catenary_circuit_mode: None,
        loco_current_ma: None,
        loco_count: None,
        train_current_amps: None,
        turnout_lantern_current_ma: None,
        turnout_decoder_current_ma: None,
        layers: Some(vec![Layer {
            id: "layer-1".into(),
            name: "Ebene 1".into(),
            color: Some("#38bdf8".into()),
            visible: true,
            locked: false,
            height_mm: Some(0.0),
            wood_plate_mode: None,
            wood_plate_thickness_mm: None,
            wood_plate_style: None,
            plates: None,
            terrain_field: Some(hf),
        }]),
        active_layer_id: Some("layer-1".into()),
        baseboard: Some(BaseboardConfig {
            id: Some("board-1".into()),
            name: Some("Board 1".into()),
            enabled: true,
            shape: Some("rect".into()),
            custom_polygon: None,
            triangle_type: None,
            width: 1200.0,
            depth: 800.0,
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
            corner_radius: None,
            show_dimensions: Some(false),
        module_profile: None,
        }),
        baseboards: None,
        terrain_field: None,
        simulation: None,
        background_image: None,
    };

    let opts = BlueprintExportOptions {
        include_overview: true,
        include_layer_pages: false,
        include_bom_page: false,
        show_labels: true,
        monochrome: false,
        ..Default::default()
    };
    let pdf = export_layout_pdf_with_options(&layout, &catalogs, &opts, false);
    let txt = String::from_utf8_lossy(&pdf);
    assert!(txt.starts_with("%PDF-1.4"));
    assert!(txt.contains("%%EOF"));
    assert!(
        !txt.contains("[4.0 2.5] 0 d"),
        "crude dashed mountain ellipse overlay should be replaced with 2D contours"
    );
    assert!(
        txt.contains("mm) Tj"),
        "expected summit triangulation elevation label in PDF"
    );

    let mut mono_opts = opts.clone();
    mono_opts.monochrome = true;
    let mono_pdf = export_layout_pdf_with_options(&layout, &catalogs, &mono_opts, false);
    assert!(String::from_utf8_lossy(&mono_pdf).starts_with("%PDF-1.4"));

    let mut tiled_opts = opts;
    tiled_opts.tiled_1to1_mode = true;
    let tiled_pdf = export_layout_pdf_with_options(&layout, &catalogs, &tiled_opts, false);
    let tiled_txt = String::from_utf8_lossy(&tiled_pdf);
    assert!(tiled_txt.starts_with("%PDF-1.4"));
    assert!(tiled_txt.contains("mm) Tj"));

    // Separate-layer view: ghost tracks use slender dashed lines and summit labels draw AFTER them
    let mut layer_layout = layout.clone();
    layer_layout.layers = Some(vec![
        Layer {
            id: "layer-1".into(),
            name: "Main Level".into(),
            visible: true,
            locked: false,
            height_mm: Some(0.0),
            color: Some("#38bdf8".into()),
            wood_plate_mode: Some("table".into()),
            wood_plate_thickness_mm: Some(20.0),
            wood_plate_style: None,
            plates: None,
            terrain_field: None,
        },
        Layer {
            id: "layer-2".into(),
            name: "Upper Level".into(),
            visible: true,
            locked: false,
            height_mm: Some(80.0),
            color: Some("#f59e0b".into()),
            wood_plate_mode: None,
            wood_plate_thickness_mm: None,
            wood_plate_style: None,
            plates: None,
            terrain_field: None,
        },
    ]);
    let straight_entry = find_entry(&catalogs, "24188").unwrap();
    let upper_piece = create_piece(
        "p-upper".into(),
        straight_entry,
        Transform { x: 0.0, y: 20.0, rotation: 0.0 },
        Some("layer-2".into()),
    );
    layer_layout.pieces.push(upper_piece);

    let sep_opts = BlueprintExportOptions {
        include_overview: false,
        include_layer_pages: true,
        include_bom_page: false,
        separate_terrain_page: false,
        ghost_other_layers: true,
        show_labels: true,
        ..Default::default()
    };
    let sep_pdf = export_layout_pdf_with_options(&layer_layout, &catalogs, &sep_opts, false);
    let sep_txt = String::from_utf8_lossy(&sep_pdf);
    assert!(sep_txt.contains("/Count 2"));
    let ghost_pos = sep_txt
        .find("[2.8 2.2] 0 d")
        .expect("ghost tracks should render as slender dashed centerlines");
    let summit_pos = sep_txt
        .find("BT /F2 6.0 Tf")
        .expect("summit elevation label should appear on layer-1 page");
    assert!(
        summit_pos > ghost_pos,
        "summit elevation labels ({summit_pos}) must be drawn AFTER ghost tracks ({ghost_pos})"
    );

    // Dedicated Terrain & Topography page moves terrain off separate layer pages onto page 3
    let mut dedicated_opts = sep_opts;
    dedicated_opts.separate_terrain_page = true;
    let ded_pdf = export_layout_pdf_with_options(&layer_layout, &catalogs, &dedicated_opts, false);
    let ded_txt = String::from_utf8_lossy(&ded_pdf);
    assert!(
        ded_txt.contains("/Count 3"),
        "expected 2 layer pages + 1 dedicated Terrain & Topography page"
    );
    assert!(ded_txt.contains("Terrain & Topography"));
    assert!(ded_txt.contains("BT /F2 6.0 Tf"));
    // Layer-1 page stream (first page before Terrain & Topography) should not repeat summit labels
    let terrain_page_idx = ded_txt.find("Terrain & Topography").unwrap();
    let first_summit_idx = ded_txt.find("BT /F2 6.0 Tf").unwrap();
    assert!(
        first_summit_idx > terrain_page_idx,
        "when separate_terrain_page is enabled, terrain summit labels move onto the Terrain page"
    );
}

#[test]
fn bom_csv_neutralizes_formula_injection_and_escapes_quotes() {
    let (mut layout, catalogs) = sample_export_layout();
    layout.name = "=SUM(A1;B1)\"injected".into();
    if let Some(ref mut models) = layout.models {
        models[0].name = "+cmd|' /C calc'!A0".into();
    }
    let csv = export_bom_csv(&layout, &catalogs, false);
    assert!(csv.contains("\"'=SUM(A1;B1)\"\"injected\""));
    assert!(csv.contains("\"'+cmd|' /C calc'!A0\""));
}

#[test]
fn svg_and_pdf_export_generic_z_turntable_and_transfer_table() {
    use railbench_core::types::{Catalog, CatalogEntry, LocalConnector};

    let mut catalogs = builtin_catalogs();
    let entry_tt = CatalogEntry {
        id: "8998-exp".into(),
        name: "Turntable 8998".into(),
        name_en: None,
        kind: "turntable".into(),
        category: "Zubehör".into(),
        description: String::new(),
        description_en: None,
        length: Some(170.0),
        width: None,
        radius: Some(85.0),
        angle: Some(15.0),
        branch_radius: None,
        branch_angle: None,
        branch_length: None,
        gauge: Some(6.5),
        has_roadbed: Some(false),
        is_road: None,
        road_width: None,
        local_connectors: None,
        hidden: None,
    };
    let entry_tf = CatalogEntry {
        id: "8994-exp".into(),
        name: "Transfer Table 8994".into(),
        name_en: None,
        kind: "transfer-table".into(),
        category: "Zubehör".into(),
        description: String::new(),
        description_en: None,
        length: Some(180.0),
        width: Some(250.0),
        radius: None,
        angle: None,
        branch_radius: None,
        branch_angle: None,
        branch_length: None,
        gauge: Some(6.5),
        has_roadbed: Some(false),
        is_road: None,
        road_width: None,
        local_connectors: Some(vec![
            LocalConnector { x: 0.0, y: 0.0, angle: 180.0 },
            LocalConnector { x: 180.0, y: 0.0, angle: 0.0 },
            LocalConnector { x: 0.0, y: 200.0, angle: 180.0 },
            LocalConnector { x: 180.0, y: 200.0, angle: 0.0 },
        ]),
        hidden: None,
    };
    catalogs.push(Catalog {
        id: "z-export-test".into(),
        name: "Z Export Test".into(),
        scale: "Z".into(),
        manufacturer: None,
        system: None,
        gauge: Some(6.5),
        is_road: None,
        has_roadbed: Some(false),
        conductors: Some(2),
        entries: vec![entry_tt.clone(), entry_tf.clone()],
    });

    let tt_piece = create_piece(
        "tt-exp".into(),
        &entry_tt,
        Transform { x: 200.0, y: 200.0, rotation: 0.0 },
        Some("layer-1".into()),
    );
    let tf_piece = create_piece(
        "tf-exp".into(),
        &entry_tf,
        Transform { x: 500.0, y: 100.0, rotation: 15.0 },
        Some("layer-1".into()),
    );

    let layout = Layout {
        name: "Z Generic Export".into(),
        scale: "Z".into(),
        pieces: vec![tt_piece, tf_piece],
        models: None,
        feed_voltage: None,
        catenary_feed_voltage: None,
        catenary_circuit_mode: None,
        loco_current_ma: None,
        loco_count: None,
        train_current_amps: None,
        turnout_lantern_current_ma: None,
        turnout_decoder_current_ma: None,
        layers: None,
        active_layer_id: None,
        baseboard: None,
        baseboards: None,
        terrain_field: None,
        simulation: None,
        background_image: None,
    };

    let opts = BlueprintExportOptions {
        include_overview: true,
        include_layer_pages: false,
        include_bom_page: false,
        show_labels: true,
        ..Default::default()
    };

    let svg = export_layout_svg_with_options(&layout, &catalogs, &opts);
    assert!(svg.contains("<circle cx=\"200.0\" cy=\"200.0\" r=\"85.0\""));
    assert!(svg.contains("<polygon points="));
    assert!(svg.contains("8998-exp"));
    assert!(svg.contains("8994-exp"));

    let pdf = export_layout_pdf_with_options(&layout, &catalogs, &opts, false);
    let pdf_txt = String::from_utf8_lossy(&pdf);
    assert!(pdf_txt.starts_with("%PDF-1.4"));
    assert!(pdf_txt.contains("8998-exp"));
    assert!(pdf_txt.contains("8994-exp"));
    assert!(pdf_txt.contains("%%EOF"));
}
