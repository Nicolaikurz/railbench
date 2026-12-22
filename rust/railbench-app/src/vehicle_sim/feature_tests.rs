use super::*;
use crate::catalog::{builtin_catalogs, create_piece, find_entry};
use railbench_core::snapping::update_layout_connections;
use railbench_core::types::{TrackPiece, Transform};

fn make_test_layout(pieces: Vec<TrackPiece>) -> Layout {
    Layout {
        name: "FeatureTest".into(),
        scale: "H0".into(),
        pieces,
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
        active_layer_id: Some("layer-1".into()),
        baseboard: None,
        baseboards: None,
        terrain_field: None,
        simulation: None,
        background_image: None,
    }
}

#[test]
fn signals_cycle_enforce_hp0_stop_hp2_caution_and_autoblock() {
    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let p0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut p1 = create_piece("t1".into(), straight, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    p1.has_signal = Some(true);
    p1.signal_direction = Some("forward".into());
    let p2 = create_piece("t2".into(), straight, Transform { x: 376.6, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let p3 = create_piece("t3".into(), straight, Transform { x: 564.9, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut layout = make_test_layout(vec![p0, p1, p2, p3]);
    update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    assert_eq!(sim.signal_aspect("t1"), railbench_core::types::SignalAspect::Hp1);
    assert_eq!(sim.cycle_signal("t1"), railbench_core::types::SignalAspect::Hp2);
    assert_eq!(sim.cycle_signal("t1"), railbench_core::types::SignalAspect::Hp0);
    assert_eq!(sim.cycle_signal("t1"), railbench_core::types::SignalAspect::Hp1);

    sim.set_signal_aspect("t1", railbench_core::types::SignalAspect::Hp0);
    let vid = sim.spawn_vehicle(&layout, &cats, VehicleKind::Br243, Some("t0")).unwrap();
    sim.vehicles[0].throttle = 1.0;
    sim.running = true;
    for _ in 0..90 {
        sim.step(0.05, &layout, &cats);
    }
    let loco = sim.vehicles.iter().find(|v| v.id == vid).unwrap();
    assert!(loco.stopped_at_signal, "loco must halt ahead of Hp0 signal");
    assert!(loco.current_speed_mm_s < 2.0);
    assert_ne!(loco.piece_id, "t2");

    // Switching to Hp2 lets the train proceed under 45% speed restriction.
    sim.set_signal_aspect("t1", railbench_core::types::SignalAspect::Hp2);
    let mut saw_caution = false;
    let caution_cap = sim.vehicles[0].kind.def().max_speed_mm_s * 0.45 + 5.0;
    for _ in 0..45 {
        sim.step(0.05, &layout, &cats);
        let v = sim.vehicles.iter().find(|v| v.id == vid).unwrap();
        if v.caution_speed_limit {
            saw_caution = true;
            assert!(
                v.current_speed_mm_s <= caution_cap,
                "Hp2 caution speed {} exceeded 45% cap {}",
                v.current_speed_mm_s,
                caution_cap
            );
        }
    }
    assert!(saw_caution, "expected Hp2 caution flag before passing t1");

    // Auto-block: occupying t1 forces Hp0; vacating t1 restores Hp1.
    sim.auto_block_signals = true;
    sim.set_signal_aspect("t1", railbench_core::types::SignalAspect::Hp1);
    sim.vehicles[0].piece_id = "t1".into();
    sim.step(0.02, &layout, &cats);
    assert_eq!(sim.signal_aspect("t1"), railbench_core::types::SignalAspect::Hp0);
    sim.vehicles[0].piece_id = "t3".into();
    sim.step(0.02, &layout, &cats);
    assert_eq!(sim.signal_aspect("t1"), railbench_core::types::SignalAspect::Hp1);
}

#[test]
fn shuttle_mode_brakes_pauses_and_reverses_at_dead_end() {
    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let p0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let p1 = create_piece("t1".into(), straight, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut layout = make_test_layout(vec![p0, p1]);
    update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    let vid = sim.spawn_vehicle(&layout, &cats, VehicleKind::Br243, Some("t0")).unwrap();
    sim.vehicles[0].shuttle_enabled = true;
    sim.vehicles[0].shuttle_dwell_s = 1.0;
    sim.vehicles[0].throttle = 1.0;
    sim.running = true;

    let mut entered_dwell = false;
    let mut reversed_to_t0 = false;
    for _ in 0..240 {
        sim.step(0.05, &layout, &cats);
        let v = sim.vehicles.iter().find(|v| v.id == vid).unwrap();
        if v.shuttle_wait_remaining_s > 0.0 {
            entered_dwell = true;
        }
        if entered_dwell && v.reverse && v.piece_id == "t0" {
            reversed_to_t0 = true;
            break;
        }
    }
    assert!(entered_dwell, "shuttle should pause at end-of-track buffer");
    assert!(reversed_to_t0, "shuttle should flip direction after dwell and return onto t0");
}

#[test]
fn simulation_state_roundtrips_through_layout_json() {
    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let mut p0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    p0.has_signal = Some(true);
    let mut layout = make_test_layout(vec![p0]);

    let mut sim = VehicleSimState::default();
    let vid = sim.spawn_vehicle(&layout, &cats, VehicleKind::V60Diesel, Some("t0")).unwrap();
    sim.add_wagon(&vid, VehicleKind::FreightCar, &layout, &cats);
    sim.vehicles[0].shuttle_enabled = true;
    sim.vehicles[0].shuttle_dwell_s = 4.5;
    sim.set_signal_aspect("t0", railbench_core::types::SignalAspect::Hp0);
    sim.turnout_states.insert("sw-1".into(), 1);
    sim.auto_block_signals = true;
    sim.routes.push(railbench_core::types::SavedRoute {
        id: "rt-1".into(),
        name: "Einfahrt Gl.1".into(),
        start_piece_id: "t0".into(),
        end_piece_id: "t0".into(),
        path_piece_ids: vec!["t0".into()],
        turnout_states: vec![("sw-1".into(), 1)],
        entry_signal_id: Some("t0".into()),
    });

    layout.simulation = sim.export_saved_state();
    let json = serde_json::to_string(&layout).expect("serialize layout");
    let decoded: Layout = serde_json::from_str(&json).expect("deserialize layout");

    let mut sim2 = VehicleSimState::default();
    sim2.restore_saved_state(
        decoded.simulation.as_ref().expect("simulation saved"),
        &decoded,
        &cats,
    );
    assert_eq!(sim2.vehicles.len(), 1);
    assert!(sim2.vehicles[0].shuttle_enabled);
    assert!((sim2.vehicles[0].shuttle_dwell_s - 4.5).abs() < 1e-6);
    assert_eq!(sim2.vehicles[0].coupled_cars, vec![VehicleKind::FreightCar]);
    assert_eq!(sim2.signal_aspect("t0"), railbench_core::types::SignalAspect::Hp0);
    assert_eq!(sim2.turnout_states.get("sw-1").copied(), Some(1));
    assert!(sim2.auto_block_signals);
    assert_eq!(sim2.routes.len(), 1);
    assert_eq!(sim2.routes[0].name, "Einfahrt Gl.1");
}

#[test]
fn stellwerk_route_bfs_sets_turnouts_and_releases_signal() {
    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let turnout = find_entry(&cats, "24611").unwrap();
    let mut t0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    t0.has_signal = Some(true);
    let sw_anchor = t0.connectors[1].clone();
    let sw = create_piece("sw".into(), turnout, Transform { x: sw_anchor.x, y: sw_anchor.y, rotation: sw_anchor.angle }, Some("layer-1".into()));
    let c_main = sw.connectors[1].clone();
    let p_main = create_piece("main".into(), straight, Transform { x: c_main.x, y: c_main.y, rotation: c_main.angle }, Some("layer-1".into()));
    let c_div = sw.connectors[2].clone();
    let p_div = create_piece("div".into(), straight, Transform { x: c_div.x, y: c_div.y, rotation: c_div.angle }, Some("layer-1".into()));
    let mut layout = make_test_layout(vec![t0, sw, p_main, p_div]);
    update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let route = super::routes::find_rail_route(&layout, &cats, "t0", "div")
        .expect("route from t0 to diverging track div must exist");
    assert_eq!(route.path_piece_ids.first().map(String::as_str), Some("t0"));
    assert_eq!(route.path_piece_ids.last().map(String::as_str), Some("div"));
    assert!(route.turnout_states.contains(&("sw".into(), 1)));

    let mut sim = VehicleSimState::default();
    sim.set_signal_aspect("t0", railbench_core::types::SignalAspect::Hp0);
    sim.activate_route_data(&route);
    assert_eq!(sim.turnout_states.get("sw").copied(), Some(1));
    assert_eq!(sim.signal_aspect("t0"), railbench_core::types::SignalAspect::Hp2);
    assert!(sim.locked_route_piece_ids().contains("div"));

    sim.release_all_routes();
    assert!(sim.active_routes.is_empty());
    assert_eq!(sim.signal_aspect("t0"), railbench_core::types::SignalAspect::Hp0);
}

#[test]
fn level_crossing_detects_same_height_overlap_and_ignores_elevated_overpass() {
    use super::level_crossings::detect_level_crossings;

    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");

    let t0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r_flat = create_piece("r-flat".into(), road, Transform { x: 94.0, y: -90.0, rotation: 90.0 }, Some("layer-1".into()));
    let mut r_bridge = create_piece("r-bridge".into(), road, Transform { x: 140.0, y: -90.0, rotation: 90.0 }, Some("layer-1".into()));
    r_bridge.elevation = Some(railbench_core::types::Elevation { start: 85.0, end: 85.0 });

    let layout = make_test_layout(vec![t0, r_flat, r_bridge]);
    let crossings = detect_level_crossings(&layout, &cats);
    assert_eq!(crossings.len(), 1, "expected only same-height overlap to form a level crossing");
    assert_eq!(crossings[0].rail_piece_id, "t0");
    assert_eq!(crossings[0].road_piece_id, "r-flat");
    assert!((crossings[0].x - 94.0).abs() < 2.0);
    assert!(crossings[0].y.abs() < 2.0);
}

#[test]
fn level_crossing_stops_car_when_next_track_occupied_and_opens_on_red_signal_or_clear() {
    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");
    let r_probe = create_piece("rp".into(), road, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r_len = (r_probe.connectors[1].x - r_probe.connectors[0].x).abs().max(50.0);

    // Rail line: t0 -> t1(signal) -> t2(crossing) -> t3
    let t0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut t1 = create_piece("t1".into(), straight, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    t1.has_signal = Some(true);
    t1.signal_direction = Some("forward".into());
    let t2 = create_piece("t2".into(), straight, Transform { x: 376.6, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let t3 = create_piece("t3".into(), straight, Transform { x: 564.9, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));

    let cx = 470.75;
    let r0 = create_piece("r0".into(), road, Transform { x: cx, y: -r_len * 1.5, rotation: 90.0 }, Some("layer-1".into()));
    let r1 = create_piece("r1".into(), road, Transform { x: cx, y: -r_len * 0.5, rotation: 90.0 }, Some("layer-1".into()));
    let r2 = create_piece("r2".into(), road, Transform { x: cx, y: r_len * 0.5, rotation: 90.0 }, Some("layer-1".into()));

    let mut layout = make_test_layout(vec![t0, t1, t2, t3, r0, r1, r2]);
    update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    sim.sync_level_crossings(&layout, &cats, 1);
    assert_eq!(sim.level_crossings.len(), 1);

    // 1. Spawn train on t0 (green Hp1 ahead -> crossing MUST close) and car on r0 heading toward r1 crossing
    let loco_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Br243, Some("t0")).unwrap();
    sim.vehicles[0].throttle = 0.0;
    let car_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Sedan, Some("r0")).unwrap();
    sim.vehicles[1].throttle = 0.9;
    sim.running = true;

    for _ in 0..80 {
        sim.step(0.05, &layout, &cats);
    }
    assert!(sim.has_closed_crossing(), "crossing must close when approaching rail tracks are occupied");
    let car = sim.vehicles.iter().find(|v| v.id == car_id).unwrap();
    assert!(car.stopped_at_signal, "car must stop ahead of closed crossing");
    assert!(car.world_y < -8.0, "car must wait outside rails (y={})", car.world_y);

    // 2. Flip t1 protecting signal to Red (Hp0) while train remains held behind it -> crossing OPENS and car crosses!
    sim.set_signal_aspect("t1", railbench_core::types::SignalAspect::Hp0);
    sim.vehicles.iter_mut().find(|v| v.id == loco_id).unwrap().stopped_at_signal = true;
    for _ in 0..80 {
        sim.step(0.05, &layout, &cats);
    }
    assert!(
        !sim.has_closed_crossing(),
        "crossing must open when approaching train is held by a red Hp0 signal"
    );
    let car_after = sim.vehicles.iter().find(|v| v.id == car_id).unwrap();
    assert!(
        car_after.world_y > 10.0,
        "car should drive across open crossing once signal turns red (y={})",
        car_after.world_y
    );

    // 3. Even far behind cleared area? Check empty rail state keeps crossing open
    sim.vehicles.retain(|v| v.id != loco_id);
    sim.update_crossing_states(&layout, &cats);
    assert!(!sim.has_closed_crossing());
}

#[test]
fn level_crossing_emits_3d_static_deck_and_flashing_lights() {
    use super::level_crossings::{
        detect_level_crossings, level_crossing_road_surface_offset, push_level_crossing_lights_3d,
        push_level_crossings_static_3d,
    };

    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");

    let t0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r0 = create_piece("r0".into(), road, Transform { x: 94.0, y: -90.0, rotation: 90.0 }, Some("layer-1".into()));
    let layout = make_test_layout(vec![t0, r0]);
    let crossings = detect_level_crossings(&layout, &cats);
    assert_eq!(crossings.len(), 1);

    let mut static_v = Vec::new();
    let mut static_i = Vec::new();
    push_level_crossings_static_3d(&mut static_v, &mut static_i, &crossings);
    assert!(!static_v.is_empty() && !static_i.is_empty());

    // Verify smooth sloped ramp vertices exist strictly between road top (2.2 mm) and deck top (9.3 mm)
    let c = &crossings[0];
    let has_mid_ramp_y = static_v
        .iter()
        .any(|v| v.pos[1] > 3.5 && v.pos[1] < 8.0 && (v.pos[2] - c.y as f32).abs() > 16.0);
    assert!(
        has_mid_ramp_y,
        "level crossing must emit sloped ramp geometry smoothing height difference from road to track"
    );

    // Verify cars smoothly rise and pitch upward when climbing the crossing approach ramp
    let (dy_far, pitch_far) =
        level_crossing_road_surface_offset(c.x, c.y - 75.0, c.z, std::f64::consts::FRAC_PI_2, &crossings);
    assert!(dy_far.abs() < 1e-6 && pitch_far.abs() < 1e-6);

    let (dy_ramp, pitch_ramp) =
        level_crossing_road_surface_offset(c.x, c.y - 32.0, c.z, std::f64::consts::FRAC_PI_2, &crossings);
    assert!(
        dy_ramp > 1.0 && dy_ramp < 6.5 && pitch_ramp > 0.05,
        "car climbing ramp should lift and pitch nose-up (dy={dy_ramp:.2}, pitch={pitch_ramp:.3})"
    );

    let (dy_deck, pitch_deck) =
        level_crossing_road_surface_offset(c.x, c.y, c.z, std::f64::consts::FRAC_PI_2, &crossings);
    assert!(
        dy_deck > 6.5 && pitch_deck.abs() < 1e-6,
        "car on crossing deck should sit level at rail deck height (dy={dy_deck:.2}, pitch={pitch_deck:.3})"
    );

    let mut open_v = Vec::new();
    let mut open_i = Vec::new();
    push_level_crossing_lights_3d(&mut open_v, &mut open_i, &crossings, &[false], 0.1);
    assert!(open_v.is_empty(), "open crossing must emit no active red glow lamps");

    let mut closed_v = Vec::new();
    let mut closed_i = Vec::new();
    push_level_crossing_lights_3d(&mut closed_v, &mut closed_i, &crossings, &[true], 0.1);
    assert!(!closed_v.is_empty(), "closed crossing must emit emissive red warning lights");
    assert!(closed_v.iter().any(|v| v.color[0] > 220 && v.color[2] < 80 && v.mat[2] > 0));
    assert!(
        closed_v.iter().any(|v| v.color[0] > 220 && v.color[1] > 220 && v.color[2] > 200 && v.mat[2] > 0),
        "closed crossing must also emit white DB Bü 1 train monitoring signal light"
    );
}

#[test]
fn multi_track_level_crossing_merges_parallel_tracks_and_checks_all_tracks() {
    use super::level_crossings::{detect_level_crossings, push_level_crossing_lights_3d};

    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");

    // Two parallel tracks 64 mm apart (standard H0 double-track spacing) crossed by one street
    let t_a = create_piece("t-a".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let t_b = create_piece("t-b".into(), straight, Transform { x: 0.0, y: 64.0, rotation: 0.0 }, Some("layer-1".into()));
    let r0 = create_piece("r0".into(), road, Transform { x: 94.0, y: -60.0, rotation: 90.0 }, Some("layer-1".into()));

    let layout = make_test_layout(vec![t_a, t_b, r0]);
    let crossings = detect_level_crossings(&layout, &cats);
    assert_eq!(
        crossings.len(),
        1,
        "one street crossing two parallel tracks must merge into a single unified LevelCrossing"
    );
    let c = &crossings[0];
    assert_eq!(c.tracks.len(), 2, "unified crossing must track both crossed rail tracks");
    assert!((c.y - 32.0).abs() < 2.0, "unified crossing center should sit midway between tracks (y={})", c.y);
    assert!(
        c.deck_half_span_mm > 45.0,
        "continuous multi-track deck half-span must span both tracks (got {})",
        c.deck_half_span_mm
    );

    // Train on track B alone must close the entire unified crossing
    let mut sim = VehicleSimState::default();
    sim.sync_level_crossings(&layout, &cats, 1);
    assert!(!sim.has_closed_crossing());
    let loco_b = sim.spawn_vehicle(&layout, &cats, VehicleKind::Br243, Some("t-b")).unwrap();
    sim.update_crossing_states(&layout, &cats);
    assert!(sim.has_closed_crossing(), "train on second parallel track must close unified crossing");

    // Removing train from track B re-opens the crossing
    sim.vehicles.retain(|v| v.id != loco_b);
    sim.update_crossing_states(&layout, &cats);
    assert!(!sim.has_closed_crossing());

    // Emissive lights when closed must include both German road red and DB Bü 1 white for both tracks
    let mut lv = Vec::new();
    let mut li = Vec::new();
    push_level_crossing_lights_3d(&mut lv, &mut li, &crossings, &[true], 0.2);
    let red_verts = lv.iter().filter(|v| v.color[0] > 220 && v.color[2] < 80 && v.mat[2] > 0).count();
    let white_verts = lv
        .iter()
        .filter(|v| v.color[0] > 220 && v.color[1] > 220 && v.color[2] > 200 && v.mat[2] > 0)
        .count();
    // 2 road signal posts (1 pair) * 20 verts/box = 40 red verts;
    // 2 tracks * 2 Bü signals/track * 20 verts/box = 80 white verts.
    assert_eq!(red_verts, 40, "unified multi-track crossing must have exactly 2 outer road red lamps");
    assert_eq!(white_verts, 80, "2-track crossing must emit 4 DB Bü 1 white train signal lamps");
}

#[test]
fn rigid_flat_vehicles_share_gpu_instanced_prototype_mesh() {
    let cats = builtin_catalogs();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");
    let r0 = create_piece("r0".into(), road, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r1 = create_piece("r1".into(), road, Transform { x: 0.0, y: 120.0, rotation: 0.0 }, Some("layer-1".into()));
    let layout = make_test_layout(vec![r0, r1]);

    let mut sim = VehicleSimState::default();
    sim.spawn_vehicle(&layout, &cats, VehicleKind::Sedan, Some("r0"))
        .expect("spawn first sedan");
    sim.spawn_vehicle(&layout, &cats, VehicleKind::Sedan, Some("r1"))
        .expect("spawn second sedan");
    // Match liveries so both sedans share one single GPU-instanced prototype
    let liv = sim.vehicles[0].livery_rgb;
    sim.vehicles[1].livery_rgb = liv;
    sim.vehicles[1].cached_poses[0].livery_rgb = liv;

    let (_ver, mesh) = sim
        .get_or_build_vehicles_mesh_3d("H0")
        .expect("should build GPU-instanced vehicle mesh");
    assert_eq!(
        mesh.instanced_tracks.len(),
        1,
        "two identical flat sedans must share 1 GPU-instanced prototype"
    );
    assert_eq!(
        mesh.instanced_tracks[0].instances.len(),
        2,
        "shared vehicle prototype must carry 2 GPU instances"
    );
    assert!(mesh.triangle_count() > 100);
}

#[test]
fn road_vehicles_drive_in_right_hand_lane_and_oncoming_traffic_passes_cleanly() {
    let cats = builtin_catalogs();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");
    let r_probe = create_piece("rp".into(), road, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r_len = (r_probe.connectors[1].x - r_probe.connectors[0].x).abs().max(50.0);

    let r0 = create_piece("r0".into(), road, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r1 = create_piece("r1".into(), road, Transform { x: r_len, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut layout = make_test_layout(vec![r0, r1]);
    update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    let east_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Sedan, Some("r0")).unwrap();
    let west_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Bus, Some("r1")).unwrap();

    // Put the bus facing West (-X) in the opposite lane
    {
        let west = sim.vehicles.iter_mut().find(|v| v.id == west_id).unwrap();
        west.forward = false;
        west.throttle = 0.85;
    }
    {
        let east = sim.vehicles.iter_mut().find(|v| v.id == east_id).unwrap();
        east.forward = true;
        east.throttle = 0.85;
    }
    sim.running = true;
    sim.step(0.02, &layout, &cats);

    let east_y = sim.vehicles.iter().find(|v| v.id == east_id).unwrap().world_y;
    let west_y = sim.vehicles.iter().find(|v| v.id == west_id).unwrap().world_y;
    assert!(
        (east_y - 15.0).abs() < 1.0,
        "eastbound car must sit in right-hand lane (+15 mm, got {east_y:.2})"
    );
    assert!(
        (west_y + 15.0).abs() < 1.0,
        "westbound bus must sit in opposite right-hand lane (-15 mm, got {west_y:.2})"
    );

    // Step forward until the two oncoming vehicles pass each other cleanly
    for _ in 0..50 {
        sim.step(0.05, &layout, &cats);
    }
    let east = sim.vehicles.iter().find(|v| v.id == east_id).unwrap();
    let west = sim.vehicles.iter().find(|v| v.id == west_id).unwrap();
    assert!(
        east.world_x > west.world_x + 20.0,
        "oncoming road vehicles in separate right-hand lanes must pass each other (east_x={:.1}, west_x={:.1})",
        east.world_x,
        west.world_x
    );

    // Verify all 3 overhauled 3D road vehicle models generate rich geometry touching y = 0.0
    for kind in [VehicleKind::Sedan, VehicleKind::Truck, VehicleKind::Bus] {
        let def = kind.def();
        let mut v = Vec::new();
        let mut i = Vec::new();
        crate::models3d_mesh::push_vehicle_3d(
            &mut v,
            &mut i,
            kind.id(),
            [0.0, 0.0, 0.0],
            0.0,
            0.0,
            [def.length_h0_mm as f32, def.height_h0_mm as f32, def.width_h0_mm as f32],
            16.5,
            def.default_rgb,
            true,
            false,
        );
        assert!(i.len() / 3 > 300, "{} should have rich overhauled 3D mesh", kind.id());
        let min_y = v.iter().map(|vx| vx.pos[1]).fold(f32::INFINITY, f32::min);
        assert!(
            min_y.abs() < 0.25,
            "{} tires must touch street surface at y=0.0 (min_y={min_y:.3})",
            kind.id()
        );
    }
}

#[test]
fn stellwerk_crossing_overrides_and_bulk_signal_controls_work() {
    use railbench_core::types::SignalAspect;

    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");

    let mut t0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    t0.has_signal = Some(true);
    let mut t1 = create_piece("t1".into(), straight, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    t1.has_signal = Some(true);
    let r0 = create_piece("r0".into(), road, Transform { x: 94.0, y: -90.0, rotation: 90.0 }, Some("layer-1".into()));

    let layout = make_test_layout(vec![t0, t1, r0]);
    let mut sim = VehicleSimState::default();
    sim.sync_level_crossings(&layout, &cats, 1);
    assert_eq!(sim.level_crossings.len(), 1);
    assert!(!sim.has_closed_crossing());
    assert_eq!(sim.crossing_override(0), None);

    // Cycle Auto -> Forced Closed (Bü 1) even with no trains present
    sim.cycle_crossing_override(0, &layout, &cats);
    assert_eq!(sim.crossing_override(0), Some(true));
    assert!(sim.has_closed_crossing(), "manual BÜ lock must close crossing even without trains");

    // Cycle Forced Closed -> Forced Open (Bü 0)
    sim.cycle_crossing_override(0, &layout, &cats);
    assert_eq!(sim.crossing_override(0), Some(false));
    assert!(!sim.has_closed_crossing());

    // Cycle Forced Open -> Auto
    sim.cycle_crossing_override(0, &layout, &cats);
    assert_eq!(sim.crossing_override(0), None);

    // Bulk signal All Hp0 / All Hp1 controls
    sim.set_all_signals_aspect(&layout, SignalAspect::Hp0);
    assert_eq!(sim.signal_aspect("t0"), SignalAspect::Hp0);
    assert_eq!(sim.signal_aspect("t1"), SignalAspect::Hp0);
    sim.set_all_signals_aspect(&layout, SignalAspect::Hp1);
    assert_eq!(sim.signal_aspect("t0"), SignalAspect::Hp1);
    assert_eq!(sim.signal_aspect("t1"), SignalAspect::Hp1);
}

#[test]
fn train_line_plan_runs_automatically_a_to_b_dwells_and_reverses_to_a() {
    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let t0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let t1 = create_piece("t1".into(), straight, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let t2 = create_piece("t2".into(), straight, Transform { x: 376.6, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let t3 = create_piece("t3".into(), straight, Transform { x: 564.9, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));

    let mut layout = make_test_layout(vec![t0, t1, t2, t3]);
    update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    let loco_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Br243, Some("t0")).unwrap();
    assert!(
        sim.assign_train_line_plan(&layout, &cats, &loco_id, "t0", "t3", 0.6),
        "valid A <-> B line plan must succeed"
    );
    sim.running = true;

    let mut reached_b = false;
    let mut returned_to_a = false;
    for _ in 0..500 {
        sim.step(0.05, &layout, &cats);
        let v = &sim.vehicles[0];
        let lp = v.line_plan.as_ref().unwrap();
        if v.piece_id == "t3" && lp.completed_trips >= 1 {
            reached_b = true;
        }
        if reached_b && v.piece_id == "t0" && lp.completed_trips >= 2 {
            returned_to_a = true;
            break;
        }
    }

    assert!(reached_b, "train must automatically drive from Station A (t0) to Station B (t3) and dwell");
    assert!(
        returned_to_a,
        "train must automatically reverse after dwelling at B and return to Station A (t0)"
    );
}

#[test]
fn multi_stop_automation_supports_three_stops_for_trains_and_road_vehicles() {
    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");
    let r_probe = create_piece("rp".into(), road, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r_len = (r_probe.connectors[1].x - r_probe.connectors[0].x).abs().max(50.0);

    // 3-stop rail corridor: t0 (Stop 1) -> t1 (Stop 2, continue forward) -> t2 (Stop 3, reverse)
    let t0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let t1 = create_piece("t1".into(), straight, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let t2 = create_piece("t2".into(), straight, Transform { x: 376.6, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));

    // 3-stop road corridor: r0 (Stop 1) -> r1 (Stop 2) -> r2 (Stop 3)
    let r0 = create_piece("r0".into(), road, Transform { x: 0.0, y: 200.0, rotation: 0.0 }, Some("layer-1".into()));
    let r1 = create_piece("r1".into(), road, Transform { x: r_len, y: 200.0, rotation: 0.0 }, Some("layer-1".into()));
    let r2 = create_piece("r2".into(), road, Transform { x: r_len * 2.0, y: 200.0, rotation: 0.0 }, Some("layer-1".into()));

    let mut layout = make_test_layout(vec![t0, t1, t2, r0, r1, r2]);
    update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    let loco_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Br243, Some("t0")).unwrap();
    let bus_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Bus, Some("r0")).unwrap();

    // Rejects wrong-domain stop (road piece for train, rail piece for bus)
    assert!(!sim.add_line_stop(&layout, &cats, &loco_id, "r0", 0.5, true));
    assert!(!sim.add_line_stop(&layout, &cats, &bus_id, "t0", 0.5, true));

    // Add 3 stops for train (middle stop continues forward, ends reverse)
    assert!(sim.add_line_stop(&layout, &cats, &loco_id, "t0", 0.5, true));
    assert!(sim.add_line_stop(&layout, &cats, &loco_id, "t1", 0.5, false));
    assert!(sim.add_line_stop(&layout, &cats, &loco_id, "t2", 0.5, true));
    sim.vehicles[0].line_plan.as_mut().unwrap().active = true;

    // Add 3 stops for city bus
    assert!(sim.add_line_stop(&layout, &cats, &bus_id, "r0", 0.5, true));
    assert!(sim.add_line_stop(&layout, &cats, &bus_id, "r1", 0.5, false));
    assert!(sim.add_line_stop(&layout, &cats, &bus_id, "r2", 0.5, true));
    sim.vehicles[1].line_plan.as_mut().unwrap().active = true;

    sim.running = true;
    let mut loco_hit_2 = false;
    let mut loco_hit_3 = false;
    let mut bus_hit_2 = false;
    let mut bus_hit_3 = false;

    for _ in 0..500 {
        sim.step(0.05, &layout, &cats);
        let loco = &sim.vehicles[0];
        let bus = &sim.vehicles[1];
        if loco.piece_id == "t1" && loco.line_plan.as_ref().unwrap().completed_trips >= 1 {
            loco_hit_2 = true;
        }
        if loco_hit_2 && loco.piece_id == "t2" && loco.line_plan.as_ref().unwrap().completed_trips >= 2 {
            loco_hit_3 = true;
        }
        if bus.piece_id == "r1" && bus.line_plan.as_ref().unwrap().completed_trips >= 1 {
            bus_hit_2 = true;
        }
        if bus_hit_2 && bus.piece_id == "r2" && bus.line_plan.as_ref().unwrap().completed_trips >= 2 {
            bus_hit_3 = true;
        }
        if loco_hit_3 && bus_hit_3 {
            break;
        }
    }

    assert!(loco_hit_2 && loco_hit_3, "train must automatically visit Stop 2 then Stop 3");
    assert!(bus_hit_2 && bus_hit_3, "road bus must automatically visit Stop 2 then Stop 3");
}

#[test]
fn road_vehicle_uturns_onto_opposite_lane_at_dead_end() {
    let cats = builtin_catalogs();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");
    let r0 = create_piece("r0".into(), road, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let layout = make_test_layout(vec![r0]);

    let mut sim = VehicleSimState::default();
    let car_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Sedan, Some("r0")).unwrap();
    {
        let car = sim.vehicles.iter_mut().find(|v| v.id == car_id).unwrap();
        car.forward = true;
        car.reverse = false;
        car.throttle = 0.85;
    }
    sim.running = true;
    sim.step(0.02, &layout, &cats);

    let initial_y = sim.vehicles[0].world_y;
    assert!(
        (initial_y - 15.0).abs() < 1.0,
        "eastbound car should start in +15 mm right-hand lane (got {initial_y:.2})"
    );

    // Drive until the car reaches the dead end and turns around
    let mut turned = false;
    for _ in 0..80 {
        sim.step(0.05, &layout, &cats);
        let car = &sim.vehicles[0];
        if !car.forward {
            turned = true;
            assert!(!car.reverse, "U-turn must keep driving forward (reverse=false), not backing up");
            assert!(
                (car.world_y + 15.0).abs() < 1.0,
                "after U-turn westbound car must switch to opposite -15 mm lane (got {:.2})",
                car.world_y
            );
            break;
        }
    }
    assert!(turned, "car must turn around when hitting the end of a dead-end street");

    // Step a bit further and verify it actually drives forward back along the opposite lane
    let x_after_turn = sim.vehicles[0].world_x;
    for _ in 0..20 {
        sim.step(0.05, &layout, &cats);
    }
    assert!(
        sim.vehicles[0].world_x < x_after_turn - 15.0,
        "car must continue driving forward back along the opposite lane"
    );
}

#[test]
fn car_turns_at_4way_crossing_and_drives_through_round_loop() {
    let cats = builtin_catalogs();
    let e_str = find_entry(&cats, "ST-S200").expect("ST-S200");
    let e_cross = find_entry(&cats, "ST-X-90").expect("ST-X-90");
    let e_loop = find_entry(&cats, "ST-LOOP").expect("ST-LOOP");

    // 1. Car approaching a 4-way crossing where only a 90° side branch is connected must turn onto it
    let r_in = create_piece("r-in".into(), e_str, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let x1 = create_piece("x1".into(), e_cross, Transform { x: 200.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    // Connect side road to x1's c[2] at (300, 100, angle 90°)
    let r_side = create_piece("r-side".into(), e_str, Transform { x: 300.0, y: 100.0, rotation: 90.0 }, Some("layer-1".into()));
    let mut layout = make_test_layout(vec![r_in, x1, r_side]);
    railbench_core::snapping::update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    sim.running = true;
    sim.spawn_vehicle(&layout, &cats, VehicleKind::Sedan, Some("r-in")).unwrap();
    sim.vehicles[0].throttle = 0.8;
    sim.vehicles[0].dist_mm = 120.0;
    let mut entered_side = false;
    for _ in 0..120 {
        sim.step(0.05, &layout, &cats);
        if sim.vehicles[0].piece_id == "r-side" {
            entered_side = true;
            break;
        }
    }
    assert!(entered_side, "car must turn 90° at 4-way crossing onto connected side road");

    // 2. Car entering ST-LOOP must drive smoothly around the round loop and exit back onto the road
    let r_lead = create_piece("r-lead".into(), e_str, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let loop_p = create_piece("loop1".into(), e_loop, Transform { x: 200.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut loop_layout = make_test_layout(vec![r_lead, loop_p]);
    railbench_core::snapping::update_layout_connections(&mut loop_layout, 4.0, 35.0, 1.0);

    let mut sim2 = VehicleSimState::default();
    sim2.running = true;
    sim2.spawn_vehicle(&loop_layout, &cats, VehicleKind::Sedan, Some("r-lead")).unwrap();
    sim2.vehicles[0].throttle = 0.8;
    sim2.vehicles[0].dist_mm = 140.0;
    let mut visited_loop = false;
    let mut exited_back_westbound = false;
    for _ in 0..160 {
        sim2.step(0.05, &loop_layout, &cats);
        let car = &sim2.vehicles[0];
        if car.piece_id == "loop1" {
            visited_loop = true;
        } else if visited_loop && car.piece_id == "r-lead" && !car.forward {
            exited_back_westbound = true;
            break;
        }
    }
    assert!(visited_loop, "car must enter the round turnaround loop");
    assert!(exited_back_westbound, "car must drive all the way through the loop and exit back onto the road");
}

#[test]
fn bus_automation_discovers_and_adds_all_bus_stops_in_nearest_order() {
    let cats = builtin_catalogs();
    let e_str = find_entry(&cats, "ST-S200").expect("ST-S200");
    let e_bus = find_entry(&cats, "ST-BUS").expect("ST-BUS");

    // Road line: bus1 (0) -> str1 (200) -> bus2 (400) -> str2 (600) -> bus3 (800)
    // Intentionally insert bus3 before bus2 in layout.pieces to verify nearest-neighbor ordering
    let p_bus1 = create_piece("bus1".into(), e_bus, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let p_str1 = create_piece("str1".into(), e_str, Transform { x: 200.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let p_bus3 = create_piece("bus3".into(), e_bus, Transform { x: 800.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let p_str2 = create_piece("str2".into(), e_str, Transform { x: 600.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let p_bus2 = create_piece("bus2".into(), e_bus, Transform { x: 400.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut layout = make_test_layout(vec![p_bus1, p_str1, p_bus3, p_str2, p_bus2]);
    railbench_core::snapping::update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let stops_found = super::layout_bus_stops(&layout, &cats);
    assert_eq!(stops_found.len(), 3);

    let mut sim = VehicleSimState::default();
    let bus_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Bus, Some("bus1")).unwrap();
    let added = sim.add_all_bus_stops(&layout, &cats, &bus_id, 5.0);
    assert_eq!(added, 3);
    // Calling again adds 0 duplicates
    assert_eq!(sim.add_all_bus_stops(&layout, &cats, &bus_id, 5.0), 0);

    let lp = sim.vehicles[0].line_plan.as_ref().expect("line plan created");
    let order: Vec<&str> = lp.stops.iter().map(|s| s.piece_id.as_str()).collect();
    assert_eq!(order, vec!["bus1", "bus2", "bus3"]);
    assert!(lp.stops.iter().all(|s| s.name.starts_with("Bus H ")));
}

#[test]
fn bus_automation_drives_forward_through_turnaround_loops_without_hanging() {
    let cats = builtin_catalogs();
    let e_bus = find_entry(&cats, "ST-BUS").expect("ST-BUS");
    let e_loop = find_entry(&cats, "ST-LOOP").expect("ST-LOOP");

    // Street with turnaround loops at both ends:
    // loop_w (x=0, rot=180) <-> bus1 (x=0..200) <-> bus2 (x=200..400) <-> loop_e (x=400, rot=0)
    let loop_w = create_piece("loop-w".into(), e_loop, Transform { x: 0.0, y: 0.0, rotation: 180.0 }, Some("layer-1".into()));
    let bus1 = create_piece("bus1".into(), e_bus, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let bus2 = create_piece("bus2".into(), e_bus, Transform { x: 200.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let loop_e = create_piece("loop-e".into(), e_loop, Transform { x: 400.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut layout = make_test_layout(vec![loop_w, bus1, bus2, loop_e]);
    railbench_core::snapping::update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    let bus_id = sim.spawn_vehicle(&layout, &cats, VehicleKind::Bus, Some("bus1")).unwrap();
    sim.add_all_bus_stops(&layout, &cats, &bus_id, 1.0);
    sim.vehicles[0].line_plan.as_mut().unwrap().active = true;
    sim.running = true;

    let mut visited_loop_e = false;
    let mut ever_reversed_in_loop = false;
    for _ in 0..400 {
        sim.step(0.05, &layout, &cats);
        let bus = &sim.vehicles[0];
        if bus.piece_id == "loop-e" || bus.piece_id == "loop-w" {
            if bus.piece_id == "loop-e" {
                visited_loop_e = true;
            }
            if bus.reverse {
                ever_reversed_in_loop = true;
            }
        }
        if bus.line_plan.as_ref().is_some_and(|lp| lp.completed_trips >= 2) {
            break;
        }
    }
    let trips = sim.vehicles[0].line_plan.as_ref().unwrap().completed_trips;
    assert!(visited_loop_e, "bus should use the east turnaround loop to turn around");
    assert!(!ever_reversed_in_loop, "bus must never drive backwards inside a turnaround loop");
    assert!(
        trips >= 2,
        "bus automation must complete round-trip through the turnaround loop without hanging (trips={trips})"
    );
}

#[test]
fn car_drives_around_roundabout_island_without_crossing_center() {
    let cats = builtin_catalogs();
    let e_str = find_entry(&cats, "ST-S200").expect("ST-S200");
    let e_rnd = find_entry(&cats, "ST-RND").expect("ST-RND");

    // West road (0..200) -> Roundabout (200..460, center at (330, 0), island radius ~44 mm) -> East road (460..660)
    let r_w = create_piece("r-w".into(), e_str, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let rnd = create_piece("rnd1".into(), e_rnd, Transform { x: 200.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r_e = create_piece("r-e".into(), e_str, Transform { x: 460.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let mut layout = make_test_layout(vec![r_w, rnd, r_e]);
    railbench_core::snapping::update_layout_connections(&mut layout, 4.0, 35.0, 1.0);

    let mut sim = VehicleSimState::default();
    sim.running = true;
    sim.spawn_vehicle(&layout, &cats, VehicleKind::Sedan, Some("r-w")).unwrap();
    sim.vehicles[0].throttle = 0.8;
    sim.vehicles[0].dist_mm = 130.0;

    let mut entered_rnd = false;
    let mut reached_east = false;
    let mut min_dist_to_island_center = f64::INFINITY;
    for _ in 0..160 {
        sim.step(0.05, &layout, &cats);
        let car = &sim.vehicles[0];
        if car.piece_id == "rnd1" {
            entered_rnd = true;
            let d = (car.world_x - 330.0).hypot(car.world_y - 0.0);
            min_dist_to_island_center = min_dist_to_island_center.min(d);
        } else if entered_rnd && car.piece_id == "r-e" {
            reached_east = true;
            break;
        }
    }
    assert!(entered_rnd, "car must enter the roundabout");
    assert!(reached_east, "car must exit the roundabout onto the east road");
    assert!(
        min_dist_to_island_center > 44.0,
        "car must circle around the central island (r=44 mm), not cut across it (min_d={min_dist_to_island_center:.1})"
    );
}

#[test]
fn hidden_level_crossing_lights_are_not_rendered_but_crossing_logic_keeps_running() {
    let cats = builtin_catalogs();
    let straight = find_entry(&cats, "24188").unwrap();
    let road = find_entry(&cats, "ST-BUS").expect("H0 straight street ST-BUS");
    let t0 = create_piece("t0".into(), straight, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let t1 = create_piece("t1".into(), straight, Transform { x: 188.3, y: 0.0, rotation: 0.0 }, Some("layer-1".into()));
    let r0 = create_piece("r0".into(), road, Transform { x: 94.0, y: -90.0, rotation: 90.0 }, Some("layer-1".into()));
    let layout = make_test_layout(vec![t0, t1, r0]);

    let mut sim = VehicleSimState::default();
    sim.sync_level_crossings(&layout, &cats, 1);
    sim.cycle_crossing_override(0, &layout, &cats); // force closed -> flashing lights
    assert!(sim.has_closed_crossing());
    let (_, lit) = sim.get_or_build_vehicles_mesh_3d("H0").expect("crossing lights mesh");
    assert!(lit.triangle_count() > 0);

    sim.set_level_crossings_rendered(false);
    assert!(sim.get_or_build_vehicles_mesh_3d("H0").is_none(), "hidden crossing must not render lights");
    assert!(sim.has_closed_crossing(), "crossing state must be unaffected by the render filter");

    sim.set_level_crossings_rendered(true);
    assert!(sim.get_or_build_vehicles_mesh_3d("H0").is_some());
}
