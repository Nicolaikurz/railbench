//! View-only visibility filter per object type (tracks, roads, 3D models, plates, terrain).
//!
//! Independent of layer visibility: an object is shown only if its layer is visible
//! AND its object type is visible. The filter never modifies the layout itself.

use railbench_core::types::{Catalog, Layout, Model3D, TrackPiece};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectTypeKind {
    Tracks,
    Roads,
    Models,
    Boards,
    Terrain,
    Vehicles,
}

impl ObjectTypeKind {
    pub const ALL: [ObjectTypeKind; 6] = [
        ObjectTypeKind::Tracks,
        ObjectTypeKind::Roads,
        ObjectTypeKind::Models,
        ObjectTypeKind::Boards,
        ObjectTypeKind::Terrain,
        ObjectTypeKind::Vehicles,
    ];

    pub fn label(self, is_de: bool) -> &'static str {
        match (self, is_de) {
            (Self::Tracks, true) => "Gleise",
            (Self::Tracks, false) => "Tracks",
            (Self::Roads, true) => "Straßen",
            (Self::Roads, false) => "Roads",
            (Self::Models, _) => "3D",
            (Self::Boards, true) => "Platte",
            (Self::Boards, false) => "Boards",
            (Self::Terrain, true) => "Gelände",
            (Self::Terrain, false) => "Terrain",
            (Self::Vehicles, true) => "Fahrzeuge",
            (Self::Vehicles, false) => "Vehicles",
        }
    }

    pub fn description(self, is_de: bool) -> &'static str {
        match (self, is_de) {
            (Self::Tracks, true) => "Gleise, Weichen, Drehscheiben",
            (Self::Tracks, false) => "Tracks, turnouts, turntables",
            (Self::Roads, true) => "Straßen & Kreuzungen",
            (Self::Roads, false) => "Roads & junctions",
            (Self::Models, true) => "Gebäude, Bäume, Modelle",
            (Self::Models, false) => "Buildings, trees, models",
            (Self::Boards, true) => "Anlagenplatten & Holzplatten",
            (Self::Boards, false) => "Baseboards & wood plates",
            (Self::Terrain, true) => "Berge, Boden, Höhenfeld",
            (Self::Terrain, false) => "Mountains, ground, heightfield",
            (Self::Vehicles, true) => "Loks, Wagen, Autos",
            (Self::Vehicles, false) => "Locomotives, wagons, cars",
        }
    }

    pub fn settings_key(self) -> &'static str {
        match self {
            Self::Tracks => "tracks",
            Self::Roads => "roads",
            Self::Models => "models",
            Self::Boards => "boards",
            Self::Terrain => "terrain",
            Self::Vehicles => "vehicles",
        }
    }

    /// Swatch color for the row accent bar in the object types panel.
    pub fn accent_rgb(self) -> [u8; 3] {
        match self {
            Self::Tracks => [56, 189, 248],
            Self::Roads => [148, 163, 184],
            Self::Models => [245, 158, 11],
            Self::Boards => [180, 130, 80],
            Self::Terrain => [34, 197, 94],
            Self::Vehicles => [239, 68, 68],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectTypeVisibility {
    pub tracks: bool,
    pub roads: bool,
    pub models: bool,
    pub boards: bool,
    pub terrain: bool,
    /// Rendered locomotives, wagons and road vehicles (view only; the simulation keeps running).
    pub vehicles: bool,
}

impl Default for ObjectTypeVisibility {
    fn default() -> Self {
        Self {
            tracks: true,
            roads: true,
            models: true,
            boards: true,
            terrain: true,
            vehicles: true,
        }
    }
}

impl ObjectTypeVisibility {
    pub fn get(&self, kind: ObjectTypeKind) -> bool {
        match kind {
            ObjectTypeKind::Tracks => self.tracks,
            ObjectTypeKind::Roads => self.roads,
            ObjectTypeKind::Models => self.models,
            ObjectTypeKind::Boards => self.boards,
            ObjectTypeKind::Terrain => self.terrain,
            ObjectTypeKind::Vehicles => self.vehicles,
        }
    }

    pub fn set(&mut self, kind: ObjectTypeKind, visible: bool) {
        match kind {
            ObjectTypeKind::Tracks => self.tracks = visible,
            ObjectTypeKind::Roads => self.roads = visible,
            ObjectTypeKind::Models => self.models = visible,
            ObjectTypeKind::Boards => self.boards = visible,
            ObjectTypeKind::Terrain => self.terrain = visible,
            ObjectTypeKind::Vehicles => self.vehicles = visible,
        }
    }

    pub fn all_visible(&self) -> bool {
        self.tracks && self.roads && self.models && self.boards && self.terrain && self.vehicles
    }

    /// True when the static layout objects (everything except vehicles) are all shown.
    pub fn layout_all_visible(&self) -> bool {
        self.tracks && self.roads && self.models && self.boards && self.terrain
    }

    /// Which vehicle domains are drawn: `(rail, road)`.
    ///
    /// Vehicles are hidden when the "Fahrzeuge" type is off. Otherwise rail vehicles follow the
    /// visibility of tracks and road vehicles that of roads — unless `show_without_route`
    /// ("Fahrzeuge auf ausgeblendeter Trasse darstellen") is enabled, then they stay visible on hidden routes.
    pub fn vehicle_domains_visible(&self, show_without_route: bool) -> (bool, bool) {
        if !self.vehicles {
            return (false, false);
        }
        (self.tracks || show_without_route, self.roads || show_without_route)
    }

    pub fn hidden_count(&self) -> usize {
        ObjectTypeKind::ALL.iter().filter(|k| !self.get(**k)).count()
    }

    /// Compact bitmask (bit set = visible) of the static layout types, for the 3D scene key.
    /// Vehicles are excluded: they live in their own mesh and must not trigger a scene rebuild.
    pub fn bits(&self) -> u8 {
        (self.tracks as u8)
            | ((self.roads as u8) << 1)
            | ((self.models as u8) << 2)
            | ((self.boards as u8) << 3)
            | ((self.terrain as u8) << 4)
    }

    #[inline]
    pub fn piece_visible(&self, is_road: bool) -> bool {
        if is_road {
            self.roads
        } else {
            self.tracks
        }
    }

    pub fn allows_piece(&self, catalogs: &[Catalog], piece: &TrackPiece) -> bool {
        if self.tracks && self.roads {
            return true;
        }
        self.piece_visible(crate::catalog::is_road_id(catalogs, &piece.catalog_id))
    }

    pub fn allows_model(&self, model: &Model3D) -> bool {
        if crate::terrain_tools::is_terrain_model(model) {
            self.terrain
        } else {
            self.models
        }
    }

    /// Returns a copy of `layout` without the hidden tracks, roads, 3D models and terrain.
    /// Baseboards/plates are NOT removed here (terrain is clipped to them); they are hidden
    /// by the renderer via `boards`.
    pub fn filtered_layout(&self, layout: &Layout, catalogs: &[Catalog]) -> Layout {
        let mut out = layout.clone();
        if !(self.tracks && self.roads) {
            out.pieces
                .retain(|p| self.piece_visible(crate::catalog::is_road_id(catalogs, &p.catalog_id)));
            let kept: std::collections::HashSet<String> =
                out.pieces.iter().map(|p| p.id.clone()).collect();
            for p in &mut out.pieces {
                for c in &mut p.connectors {
                    if c.connected_to.as_ref().is_some_and(|r| !kept.contains(&r.piece_id)) {
                        c.connected_to = None;
                    }
                }
            }
        }
        if !(self.models && self.terrain) {
            if let Some(models) = &mut out.models {
                models.retain(|m| self.allows_model(m));
            }
        }
        if !self.terrain {
            out.terrain_field = None;
            if let Some(layers) = &mut out.layers {
                for l in layers {
                    l.terrain_field = None;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_all_visible_and_bits_roundtrip() {
        let mut v = ObjectTypeVisibility::default();
        assert!(v.all_visible());
        assert_eq!(v.bits(), 0b1_1111);
        v.set(ObjectTypeKind::Boards, false);
        assert!(!v.get(ObjectTypeKind::Boards));
        assert_eq!(v.hidden_count(), 1);
        assert_eq!(v.bits(), 0b1_0111);
        v.set(ObjectTypeKind::Vehicles, false);
        assert_eq!(v.bits(), 0b1_0111, "vehicles must not change the 3D scene key");
        assert!(!v.layout_all_visible());
    }

    #[test]
    fn vehicle_domains_follow_routes_unless_option_set() {
        let mut v = ObjectTypeVisibility::default();
        assert_eq!(v.vehicle_domains_visible(false), (true, true));
        v.tracks = false;
        assert_eq!(v.vehicle_domains_visible(false), (false, true));
        assert_eq!(v.vehicle_domains_visible(true), (true, true));
        v.roads = false;
        assert_eq!(v.vehicle_domains_visible(false), (false, false));
        assert_eq!(v.vehicle_domains_visible(true), (true, true));
        v.vehicles = false;
        assert_eq!(v.vehicle_domains_visible(true), (false, false));
    }

    fn model(id: &str, builtin: &str) -> Model3D {
        Model3D {
            id: id.into(),
            name: id.into(),
            category: "buildings".into(),
            transform: railbench_core::types::Transform::default(),
            elevation: None,
            scale: None,
            layer_id: None,
            width: 10.0,
            depth: 10.0,
            height: 10.0,
            model_type: "builtin".into(),
            builtin_id: Some(builtin.into()),
            mountain_style: None,
            mountain_path: None,
            ground_terrain_type: None,
            file_data: None,
            file_name: None,
        }
    }

    #[test]
    fn filtered_layout_drops_hidden_models_and_terrain() {
        let mut layout = crate::app_state::make_empty_layout_for_lang(true);
        layout.models = Some(vec![model("house", "house"), model("mtn", "mountain")]);
        let vis = ObjectTypeVisibility {
            terrain: false,
            ..Default::default()
        };
        let f = vis.filtered_layout(&layout, &[]);
        let ids: Vec<&str> = f.models.as_ref().unwrap().iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["house"]);

        let vis = ObjectTypeVisibility {
            models: false,
            ..Default::default()
        };
        let f = vis.filtered_layout(&layout, &[]);
        let ids: Vec<&str> = f.models.as_ref().unwrap().iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["mtn"]);
    }
}
