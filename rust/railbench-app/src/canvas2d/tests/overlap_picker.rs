use super::*;
use crate::canvas2d::overlap_picker::candidate_texts;
use crate::ui_panels::default_layer;
use railbench_core::types::Elevation;

fn straight(id: &str, x: f64, y: f64, rot: f64, layer: &str) -> TrackPiece {
    let cats = builtin_catalogs();
    let e = find_entry(&cats, "24188").unwrap();
    create_piece(id.into(), e, Transform { x, y, rotation: rot }, Some(layer.into()))
}

fn two_layer_layout(pieces: Vec<TrackPiece>) -> Layout {
    let mut layout = make_layout_with_pieces(pieces);
    let mut l1 = default_layer();
    l1.id = "layer-1".into();
    let mut l2 = default_layer();
    l2.id = "layer-2".into();
    l2.name = "Ebene 2".into();
    l2.height_mm = Some(80.0);
    layout.layers = Some(vec![l1, l2]);
    layout
}

fn candidates_at(layout: &Layout, wp: Vec2) -> Vec<String> {
    let cats = builtin_catalogs();
    let mut cache = Canvas2DCache::default();
    cache.ensure_fresh(layout, &cats, 1);
    find_overlapping_pieces_at(layout, &cache, &cats, wp, 20.0, false, crate::SelectionScope::All)
}

#[test]
fn footprint_overlap_needs_60_percent_on_both_axes() {
    let a = (0.0, 0.0, 100.0, 30.0);
    assert!(footprints_overlap(a, (0.0, 0.0, 100.0, 30.0), 0.6));
    assert!(footprints_overlap(a, (30.0, 5.0, 130.0, 35.0), 0.6)); // 70 % / 83 %
    assert!(!footprints_overlap(a, (50.0, 0.0, 150.0, 30.0), 0.6)); // x only 50 %
    assert!(!footprints_overlap(a, (0.0, 20.0, 100.0, 50.0), 0.6)); // y only 33 %
    // Narrow track lying on a wide road: the track is fully covered -> counts
    assert!(footprints_overlap((0.0, -15.0, 188.0, 15.0), (0.0, -34.0, 188.0, 34.0), 0.6));
    // Right angle: neither piece is covered on both axes -> no list
    assert!(!footprints_overlap((0.0, -15.0, 188.0, 15.0), (60.0, -94.0, 128.0, 94.0), 0.6));
}

#[test]
fn track_lying_on_a_road_offers_both_in_the_list() {
    let cats = builtin_catalogs();
    let road_e = find_entry(&cats, "ST-BUS").expect("road straight");
    let road = create_piece("road".into(), road_e, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-2".into()));
    let layout = two_layer_layout(vec![straight("track", 0.0, 0.0, 0.0, "layer-1"), road]);
    let c = candidates_at(&layout, Vec2 { x: 90.0, y: 0.0 });
    assert_eq!(c.len(), 2, "{c:?}");
}

#[test]
fn stacked_tracks_offer_a_choice_but_parallel_and_crossing_tracks_do_not() {
    // Same position on two layers -> 100 % overlap -> list with both
    let layout = two_layer_layout(vec![
        straight("lower", 0.0, 0.0, 0.0, "layer-1"),
        straight("upper", 0.0, 0.0, 0.0, "layer-2"),
    ]);
    let c = candidates_at(&layout, Vec2 { x: 90.0, y: 0.0 });
    assert_eq!(c.len(), 2);
    assert!(c.contains(&"lower".to_string()) && c.contains(&"upper".to_string()));

    // Slightly shifted copy (40 mm along x) still covers > 60 %
    let layout = two_layer_layout(vec![
        straight("a", 0.0, 0.0, 0.0, "layer-1"),
        straight("b", 40.0, 0.0, 0.0, "layer-2"),
    ]);
    assert_eq!(candidates_at(&layout, Vec2 { x: 100.0, y: 0.0 }).len(), 2);

    // Parallel track 40 mm beside it: both within click tolerance, but no y overlap -> no list
    let layout = two_layer_layout(vec![
        straight("a", 0.0, 0.0, 0.0, "layer-1"),
        straight("b", 0.0, 40.0, 0.0, "layer-1"),
    ]);
    assert!(candidates_at(&layout, Vec2 { x: 90.0, y: 20.0 }).is_empty());

    // Right-angle crossing (bridge over a track): covered far less than 60 % -> no list
    let layout = two_layer_layout(vec![
        straight("a", 0.0, 0.0, 0.0, "layer-1"),
        straight("b", 94.0, -94.0, 90.0, "layer-2"),
    ]);
    assert!(candidates_at(&layout, Vec2 { x: 94.0, y: 0.0 }).is_empty());
}

#[test]
fn candidate_text_shows_description_and_height_with_one_decimal() {
    let cats = builtin_catalogs();
    let mut p = straight("upper", 0.0, 0.0, 0.0, "layer-2");
    p.elevation = Some(Elevation { start: 12.34, end: 30.0 });
    let layout = two_layer_layout(vec![p.clone()]);
    let (title, _desc, height) = candidate_texts(&layout, &cats, &p, true);
    assert!(title.starts_with("Gleis #24188"), "{title}");
    assert_eq!(height, "Höhe: 92.3 -> 110.0 mm · Ebene 2");

    p.elevation = None;
    let (_, _, height) = candidate_texts(&layout, &cats, &p, true);
    assert_eq!(height, "Höhe: 80.0 mm · Ebene 2");
}

#[test]
fn hidden_object_types_are_not_offered_in_the_overlap_list() {
    // Zusammenspiel mit dem Objekttypen-Panel: ausgeblendete Typen erscheinen nicht in der Auswahlliste
    let cats = builtin_catalogs();
    let road_e = find_entry(&cats, "ST-BUS").expect("road straight");
    let road = create_piece("road".into(), road_e, Transform { x: 0.0, y: 0.0, rotation: 0.0 }, Some("layer-2".into()));
    let layout = two_layer_layout(vec![
        straight("lower", 0.0, 0.0, 0.0, "layer-1"),
        straight("upper", 0.0, 0.0, 0.0, "layer-2"),
        road,
    ]);
    let wp = Vec2 { x: 90.0, y: 0.0 };
    let with_vis = |vis: crate::object_types::ObjectTypeVisibility| {
        let mut cache = Canvas2DCache::default();
        cache.ensure_fresh(&layout, &cats, 1);
        cache.type_vis = vis;
        find_overlapping_pieces_at(&layout, &cache, &cats, wp, 20.0, false, crate::SelectionScope::All)
    };
    assert_eq!(with_vis(Default::default()).len(), 3);

    let no_roads = with_vis(crate::object_types::ObjectTypeVisibility { roads: false, ..Default::default() });
    assert_eq!(no_roads.len(), 2, "{no_roads:?}");
    assert!(!no_roads.contains(&"road".to_string()));

    // Gleise ausgeblendet: nur noch die Straße -> keine Auswahl nötig
    let no_tracks = with_vis(crate::object_types::ObjectTypeVisibility { tracks: false, ..Default::default() });
    assert!(no_tracks.is_empty(), "{no_tracks:?}");
}
