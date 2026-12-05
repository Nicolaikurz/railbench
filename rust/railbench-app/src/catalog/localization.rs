use railbench_core::types::{Catalog, CatalogEntry};

/// Translates a catalog category name while preserving custom user categories.
pub fn translate_catalog_category(category: &str, is_de: bool) -> String {
    let trimmed = category.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "geraden" => {
            if is_de { "Geraden" } else { "Straights" }.into()
        }
        "bögen" | "boegen" | "bogen" | "kurven" => {
            if is_de { "Bögen" } else { "Curves" }.into()
        }
        "weichen" => {
            if is_de { "Weichen" } else { "Turnouts" }.into()
        }
        "kreuzungen" => {
            if is_de { "Kreuzungen" } else { "Crossings" }.into()
        }
        "anschluss" => {
            if is_de { "Anschluss" } else { "Power & Feeders" }.into()
        }
        "funktionsgleise" => {
            if is_de { "Funktionsgleise" } else { "Functional Tracks" }.into()
        }
        "zubehör" | "zubehoer" => {
            if is_de { "Zubehör" } else { "Accessories" }.into()
        }
        _ => trimmed.to_string(),
    }
}

fn translate_catalog_title_str(raw: &str, is_de: bool) -> String {
    let mut s = raw.trim().to_string();
    if s.contains("Straßensystem / Streets") {
        if is_de {
            s = s.replace("Straßensystem / Streets", "Straßensystem");
        } else {
            s = s.replace("Straßensystem / Streets", "Streets").replace("1:22,5", "1:22.5");
        }
    } else if s.contains("Straßen / Roads") {
        s = s.replace("Straßen / Roads", if is_de { "Straßen" } else { "Roads" });
    }
    if !is_de {
        for (src, dst) in [
            ("Gleissystem", "Track System"),
            ("TT-Bettungsgleis", "TT Roadbed Track"),
            ("Bettungsgleis", "Roadbed Track"),
            ("Modellgleis", "Model Track"),
            ("Messinggleis", "Brass Track"),
            ("Elite-Gleis", "Elite Track"),
            ("C-Gleis", "C-Track"),
            ("K-Gleis", "K-Track"),
            ("M-Gleis", "M-Track"),
            ("A-Gleis", "A-Track"),
            ("Kühn-Gleis", "Kühn Track"),
            ("Spur ", "Scale "),
        ] {
            if s.contains(src) {
                s = s.replace(src, dst);
            }
        }
    }
    s
}

/// Returns the localized display name for a track or road catalog while keeping user-defined names intact.
pub fn localized_catalog_name(cat: &Catalog, is_de: bool) -> String {
    translate_catalog_title_str(&cat.name, is_de)
}

/// Returns the localized system name for a track or road catalog, falling back to `localized_catalog_name`.
pub fn localized_catalog_system(cat: &Catalog, is_de: bool) -> String {
    if let Some(sys) = cat.system.as_deref().filter(|s| !s.trim().is_empty()) {
        translate_catalog_title_str(sys, is_de)
    } else {
        localized_catalog_name(cat, is_de)
    }
}

/// Returns the localized name for a catalog entry.
pub fn localized_entry_name(entry: &CatalogEntry, is_de: bool) -> &str {
    if is_de {
        entry.name.as_str()
    } else {
        entry
            .name_en
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&entry.name)
    }
}

/// Returns the localized description for a catalog entry.
pub fn localized_entry_description(entry: &CatalogEntry, is_de: bool) -> &str {
    if is_de {
        entry.description.as_str()
    } else {
        entry
            .description_en
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&entry.description)
    }
}

/// Returns a human-readable localized label for a track `kind`.
pub fn localized_track_kind(kind: &str, is_de: bool) -> &'static str {
    match kind.trim().to_ascii_lowercase().as_str() {
        "straight" => if is_de { "Gerade" } else { "Straight" },
        "curve" => if is_de { "Bogen" } else { "Curve" },
        "flex" => if is_de { "Flexgleis" } else { "Flex Track" },
        "turnout-left" => if is_de { "Weiche links" } else { "Left Turnout" },
        "turnout-right" => if is_de { "Weiche rechts" } else { "Right Turnout" },
        "curved-turnout-left" => if is_de { "Bogenweiche links" } else { "Curved Left Turnout" },
        "curved-turnout-right" => if is_de { "Bogenweiche rechts" } else { "Curved Right Turnout" },
        "three-way" => if is_de { "Dreiwegweiche" } else { "Three-Way Turnout" },
        "double-slip" => if is_de { "Doppelkreuzungsweiche (DKW)" } else { "Double Slip Switch (DKW)" },
        "crossing" => if is_de { "Kreuzung" } else { "Crossing" },
        "buffer" | "buffer-stop" => if is_de { "Prellbock" } else { "Buffer Stop" },
        "feeder" => if is_de { "Anschlussgleis" } else { "Feeder Track" },
        "uncoupler" => if is_de { "Entkupplungsgleis" } else { "Uncoupler Track" },
        "isolating" | "isolator" => if is_de { "Trenngleis" } else { "Isolating Track" },
        "turntable" => if is_de { "Drehscheibe" } else { "Turntable" },
        "transfer-table" => if is_de { "Schiebebühne" } else { "Transfer Table" },
        "accessory" => if is_de { "Zubehör" } else { "Accessory" },
        _ => "-",
    }
}

/// Returns a localized display label for a 3D model category while preserving custom category strings.
pub fn localized_model_category(category: &str, is_de: bool) -> String {
    let trimmed = category.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "buildings" => if is_de { "Gebäude" } else { "Buildings" }.into(),
        "railway" => if is_de { "Bahn" } else { "Railway" }.into(),
        "nature" => if is_de { "Natur" } else { "Nature" }.into(),
        "custom" => if is_de { "Eigene" } else { "Custom" }.into(),
        "terrain" => if is_de { "Gelände" } else { "Terrain" }.into(),
        _ => trimmed.to_string(),
    }
}

