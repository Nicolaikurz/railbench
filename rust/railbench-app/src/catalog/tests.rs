use super::*;

#[test]
fn all_embedded_catalogs_parse() {
    let cats = builtin_catalogs();
    assert_eq!(cats.len(), TRACK_CATALOG_JSONS.len() + ROAD_CATALOG_JSONS.len());
    assert!(cats.iter().all(|c| !c.entries.is_empty()));
}

#[test]
fn indexed_catalog_lookup_matches_linear_scan() {
    let cats = builtin_catalogs();
    for cat in &cats {
        for entry in &cat.entries {
            let linear = cats.iter().find_map(|c| c.entries.iter().find(|e| e.id == entry.id));
            let indexed = find_entry(&cats, &entry.id);
            assert_eq!(
                indexed.map(|e| (&e.id, &e.kind)),
                linear.map(|e| (&e.id, &e.kind)),
                "mismatch for catalog_id {}",
                entry.id
            );
        }
    }
    assert!(find_entry(&cats, "__missing_id__").is_none());
    // Subset slice fallback
    let single = &cats[0..1];
    let first_id = &cats[0].entries[0].id;
    assert_eq!(find_entry(single, first_id).map(|e| e.id.as_str()), Some(first_id.as_str()));
    // Three-rail detection: Maerklin C H0 (24188) vs Piko A H0 (55200)
    assert!(has_three_rail_catalog(&cats, "24188"));
    assert!(!has_three_rail_catalog(&cats, "55200"));
    assert!(!has_three_rail_catalog(&cats, "__missing__"));
    // Case-insensitive flex id fallback without allocation
    assert!(is_flex_id(&cats, "CUSTOM-FLEX-01"));
    assert!(!is_flex_id(&cats, "abc"));
}

#[test]
fn flex_snap_endpoint_aligns_tangent_bends_and_shortens() {
    let cats = builtin_catalogs();
    let entry = find_entry(&cats, "24900")
        .or_else(|| cats.iter().flat_map(|c| c.entries.iter()).find(|e| e.kind == "flex"))
        .expect("flex entry");
    let mut piece = create_piece(
        "flex-1".into(),
        entry,
        Transform { x: 0.0, y: 0.0, rotation: 0.0 },
        Some("layer-1".into()),
    );
    let orig_len = entry.length.unwrap_or(900.0);

    // Snap connector 1 to a track 450 mm ahead, 80 mm lateral offset, facing 150° (so flex exits at 330° / -30°)
    let ok = snap_flex_endpoint(&mut piece, &cats, 1, Vec2 { x: 450.0, y: 80.0 }, 150.0);
    assert!(ok, "flex endpoint should snap within range");
    assert!((piece.connectors[0].x - 0.0).abs() < 1e-6);
    assert!((piece.connectors[0].y - 0.0).abs() < 1e-6);
    assert!((piece.connectors[1].x - 450.0).abs() < 1e-6);
    assert!((piece.connectors[1].y - 80.0).abs() < 1e-6);
    // Exact 180° opposite of target connector angle (150° + 180° = 330°)
    assert!((piece.connectors[1].angle - 330.0).abs() < 1e-6);
    // Auto-shortened from ~900 mm down to curved arc length (~460-490 mm)
    let new_len = piece.custom_length.expect("custom_length set");
    assert!(new_len < orig_len && new_len > 450.0 && new_len < 520.0, "unexpected len {new_len}");
    assert!(piece.custom_offsets.is_none());

    // Now snap connector 0 while keeping connector 1 locked
    let ok0 = snap_flex_endpoint(&mut piece, &cats, 0, Vec2 { x: 50.0, y: -20.0 }, 10.0);
    assert!(ok0, "connector 0 should also snap while connector 1 stays anchored");
    assert!((piece.connectors[1].x - 450.0).abs() < 1e-6);
    assert!((piece.connectors[1].y - 80.0).abs() < 1e-6);
    assert!((piece.connectors[0].x - 50.0).abs() < 1e-6);
    assert!((piece.connectors[0].y - (-20.0)).abs() < 1e-6);
    assert!((piece.connectors[0].angle - 190.0).abs() < 1e-6);

    // Should expose all 5 handles (3 interior + c[1] + c[0])
    let handles = flex_bend_handles_world(&piece).expect("5 flex handles");
    assert!((handles[3].x - piece.connectors[1].x).abs() < 1e-6);
    assert!((handles[4].x - piece.connectors[0].x).abs() < 1e-6);

    // Over-length target beyond max flex length should be rejected
    assert!(!snap_flex_endpoint(&mut piece, &cats, 1, Vec2 { x: 5000.0, y: 0.0 }, 180.0));
}

#[test]
fn flex_endpoint_drag_both_ends_and_spline_preserves_locked_angles() {
    let cats = builtin_catalogs();
    let entry = cats
        .iter()
        .flat_map(|c| c.entries.iter())
        .find(|e| e.kind == "flex")
        .expect("flex entry");
    let mut piece = create_piece(
        "flex-2".into(),
        entry,
        Transform { x: 0.0, y: 0.0, rotation: 0.0 },
        Some("layer-1".into()),
    );

    // Free-drag c[1] to shorten to ~300 mm and bend
    apply_flex_endpoint_drag(&mut piece, &cats, 1, Vec2 { x: 280.0, y: 60.0 });
    let len1 = piece.custom_length.unwrap();
    assert!(len1 > 270.0 && len1 < 330.0, "expected shortened len, got {len1}");
    assert!((piece.connectors[0].x - 0.0).abs() < 1e-6);

    // Mark c[0] as connected and drag an interior bend handle -> c[0].angle must stay locked!
    let locked_a0 = piece.connectors[0].angle;
    piece.connectors[0].connected_to = Some(railbench_core::types::ConnectorRef {
        piece_id: "track-a".into(),
        connector_index: 1,
    });
    apply_flex_spline_offset(&mut piece, &cats, 1, Vec2 { x: 140.0, y: -40.0 });
    assert!((piece.connectors[0].angle - locked_a0).abs() < 1e-6);
    assert!(piece.custom_length.unwrap() > 250.0);
}

#[test]
fn flex_bend_cut_flip_reset_and_ramp_info() {
    let cats = builtin_catalogs();
    let entry = find_entry(&cats, "24094").expect("24094 flex");
    let mut flex = create_piece(
        "flx-a".into(),
        entry,
        Transform { x: 0.0, y: 0.0, rotation: 0.0 },
        None,
    );
    flex.elevation = Some(railbench_core::types::Elevation { start: 0.0, end: 18.0 });
    bend_flex_track(&mut flex, &cats, 600.0, Some(30.0));
    assert_eq!(flex.custom_radius, Some(600.0));
    let ri = get_flex_track_ramp_info(&flex, &cats);
    assert!(ri.is_ramp);
    assert!((ri.rise_mm - 18.0).abs() < 1e-6);

    let (first, second) = cut_flex_track(&flex, &cats, "flx-b".into()).expect("cut halves");
    assert_eq!(first.id, "flx-a");
    assert_eq!(second.id, "flx-b");
    assert!((first.elevation.unwrap().end - 9.0).abs() < 0.1);
    assert!((second.elevation.unwrap().start - 9.0).abs() < 0.1);

    let orig_end = (flex.connectors[1].x, flex.connectors[1].y);
    flip_flex_track_piece(&mut flex, &cats);
    assert!((flex.transform.x - orig_end.0).abs() < 0.2);
    assert!((flex.elevation.unwrap().start - 18.0).abs() < 0.1);

    reset_flex_track_to_original(&mut flex, &cats);
    assert!(flex.custom_radius.is_none());
    assert!(flex.custom_angle.is_none());
}

#[test]
fn all_builtin_catalog_entries_have_clean_english_translations() {
    let cats = builtin_catalogs();
    assert!(!cats.is_empty());

    let forbidden_words = [
        "Gleis",
        "Weiche",
        "Bogen",
        "Kreuzung",
        "Prellbock",
        "Anschluss",
        "Gerade",
        "Straße",
        "Strasse",
        "Schwellen",
        "Bettung",
        "Spur ",
    ];
    let forbidden_cats = [
        "Geraden",
        "Bögen",
        "Weichen",
        "Kreuzungen",
        "Anschluss",
        "Funktionsgleise",
        "Zubehör",
    ];

    let mut total_entries = 0usize;
    for cat in &cats {
        let cat_name_en = localized_catalog_name(cat, false);
        let cat_sys_en = localized_catalog_system(cat, false);
        for pat in [
            "Straßensystem",
            "Gleissystem",
            "Spur ",
            "Messinggleis",
            "Bettungsgleis",
            "Modellgleis",
            "-Gleis",
        ] {
            assert!(
                !cat_name_en.contains(pat),
                "catalog {} name_en still has {pat}: {cat_name_en}",
                cat.id
            );
            assert!(
                !cat_sys_en.contains(pat),
                "catalog {} sys_en still has {pat}: {cat_sys_en}",
                cat.id
            );
        }

        for entry in &cat.entries {
            total_entries += 1;
            let ne = entry
                .name_en
                .as_deref()
                .unwrap_or_else(|| panic!("missing name_en for {}/{}", cat.id, entry.id));
            assert!(
                !ne.trim().is_empty(),
                "empty name_en for {}/{}",
                cat.id,
                entry.id
            );
            let de = entry
                .description_en
                .as_deref()
                .unwrap_or_else(|| panic!("missing description_en for {}/{}", cat.id, entry.id));
            assert!(
                !de.trim().is_empty(),
                "empty description_en for {}/{}",
                cat.id,
                entry.id
            );

            for (field, val) in [("name_en", ne), ("description_en", de)] {
                assert!(
                    !val.chars().any(|c| "äöüÄÖÜß".contains(c)),
                    "German umlaut/eszett in {field} for {}/{}: {val}",
                    cat.id,
                    entry.id
                );
                for fw in forbidden_words {
                    assert!(
                        !val.contains(fw),
                        "German word {fw} in {field} for {}/{}: {val}",
                        cat.id,
                        entry.id
                    );
                }
            }

            let tr_cat = translate_catalog_category(&entry.category, false);
            for fc in forbidden_cats {
                assert_ne!(
                    tr_cat, fc,
                    "untranslated category for {}/{}: {tr_cat}",
                    cat.id, entry.id
                );
            }
        }
    }
    assert!(total_entries >= 800, "unexpected catalog count {total_entries}");
}

#[test]
fn all_builtin_models_and_key_actions_have_english_labels() {
    for m in crate::model_tools::BUILTIN_MODELS {
        assert!(!m.name_en.trim().is_empty(), "empty name_en for model {}", m.id);
        assert!(!m.desc_en.trim().is_empty(), "empty desc_en for model {}", m.id);
        let cat_en = localized_model_category(m.category, false);
        assert!(!cat_en.trim().is_empty());
    }
    for k in crate::settings::KEY_ACTION_DEFS {
        assert!(!k.label_en.trim().is_empty(), "empty label_en for key {}", k.id);
        assert!(!k.desc_en.trim().is_empty(), "empty desc_en for key {}", k.id);
    }
}

#[test]
fn tillig_tt_catalog_entries_match_official_ids_and_do_not_trigger_legacy_migration() {
    let cats = builtin_catalogs();
    let tillig = cats
        .iter()
        .find(|c| c.id == "tillig-tt")
        .expect("tillig-tt catalog exists");

    // Verify all legacy compatibility targets exist and are hidden from palette
    for legacy_id in [
        "83106-legacy",
        "83108-legacy",
        "83143-legacy",
        "83158-legacy",
        "83170-legacy",
    ] {
        let e = find_entry(&cats, legacy_id)
            .unwrap_or_else(|| panic!("missing legacy compatibility entry {legacy_id}"));
        assert_eq!(e.hidden, Some(true), "{legacy_id} must be hidden");
    }

    // Creating every entry in the updated Tillig TT catalog must NEVER trigger legacy migration
    let pieces: Vec<TrackPiece> = tillig
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            create_piece(
                format!("tt-{i}"),
                e,
                Transform { x: i as f64 * 250.0, y: 0.0, rotation: (i as f64 * 17.0) % 360.0 },
                None,
            )
        })
        .collect();
    let mut layout = railbench_core::types::Layout {
        name: "Tillig TT New".into(),
        scale: "TT".into(),
        pieces,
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
    let migrated = railbench_core::io::migrate_legacy_catalog_ids(&mut layout);
    assert_eq!(migrated, 0, "new tillig-tt entries must not be re-migrated");
}
