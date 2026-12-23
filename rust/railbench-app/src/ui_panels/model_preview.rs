use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind};

/// Draws a crisp miniature architectural / 3D preview icon inside `rect` for a built-in
/// or custom 3D model, matching the visual language of track & street catalog previews.
pub(super) fn draw_model_preview_icon(
    painter: &egui::Painter,
    rect: Rect,
    builtin_id: Option<&str>,
    dark_mode: bool,
    bg: Color32,
    border: Color32,
) {
    painter.rect(rect, CornerRadius::same(6), bg, Stroke::new(1.0, border), StrokeKind::Inside);

    let p = painter.with_clip_rect(rect.shrink(1.0));
    let l = rect.min.x;
    let t = rect.min.y;
    let w = rect.width();
    let h = rect.height();
    let pt = |fx: f32, fy: f32| Pos2::new(l + w * fx, t + h * fy);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pt(x0, y0), pt(x1, y1));

    let brick = Color32::from_rgb(180, 83, 62);
    let brick_dark = Color32::from_rgb(138, 56, 42);
    let roof_red = Color32::from_rgb(194, 65, 52);
    let roof_slate = Color32::from_rgb(71, 85, 105);
    let plaster = if dark_mode {
        Color32::from_rgb(226, 217, 198)
    } else {
        Color32::from_rgb(241, 232, 212)
    };
    let timber = Color32::from_rgb(92, 61, 46);
    let steel = Color32::from_rgb(148, 163, 184);
    let steel_dark = Color32::from_rgb(71, 85, 105);
    let glass = Color32::from_rgb(56, 189, 248);
    let win_warm = Color32::from_rgb(253, 224, 71);
    let ground = if dark_mode {
        Color32::from_rgba_unmultiplied(148, 163, 184, 55)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 40)
    };

    // Subtle ground baseline for architectural grounding
    p.line_segment([pt(0.12, 0.85), pt(0.88, 0.85)], Stroke::new(1.0, ground));

    match builtin_id {
        Some("station") => {
            // Main station hall
            p.rect_filled(r(0.14, 0.50, 0.86, 0.85), 1.0, plaster);
            // Center clock tower
            p.rect_filled(r(0.41, 0.28, 0.59, 0.85), 1.0, plaster);
            // Gabled side roof + tower spire
            p.rect_filled(r(0.12, 0.43, 0.88, 0.51), 1.0, roof_red);
            p.add(Shape::convex_polygon(
                vec![pt(0.38, 0.30), pt(0.50, 0.14), pt(0.62, 0.30)],
                roof_slate,
                Stroke::NONE,
            ));
            // Clock face
            p.circle_filled(pt(0.50, 0.40), w * 0.055, Color32::WHITE);
            p.circle_stroke(pt(0.50, 0.40), w * 0.055, Stroke::new(0.8, roof_slate));
            // Windows & canopy
            for fx in [0.22_f32, 0.31, 0.65, 0.74] {
                p.rect_filled(r(fx, 0.58, fx + 0.06, 0.69), 0.5, roof_slate);
            }
            p.rect_filled(r(0.46, 0.68, 0.54, 0.85), 0.5, timber);
            p.line_segment([pt(0.12, 0.72), pt(0.88, 0.72)], Stroke::new(1.4, steel));
        }
        Some("signal-box") => {
            // Brick lower tower
            p.rect_filled(r(0.26, 0.50, 0.74, 0.85), 1.0, brick);
            // Cantilevered upper control room
            p.rect_filled(r(0.18, 0.30, 0.82, 0.52), 1.0, plaster);
            // Panoramic control windows
            p.rect_filled(r(0.22, 0.34, 0.78, 0.46), 1.0, glass);
            for fx in [0.36_f32, 0.50, 0.64] {
                p.line_segment([pt(fx, 0.34), pt(fx, 0.46)], Stroke::new(0.9, roof_slate));
            }
            // Overhanging hipped roof
            p.add(Shape::convex_polygon(
                vec![pt(0.13, 0.31), pt(0.26, 0.19), pt(0.74, 0.19), pt(0.87, 0.31)],
                roof_slate,
                Stroke::NONE,
            ));
            // Lower door
            p.rect_filled(r(0.45, 0.67, 0.55, 0.85), 0.5, brick_dark);
        }
        Some("engine-shed") => {
            // Brick body
            p.rect_filled(r(0.16, 0.44, 0.84, 0.85), 1.0, brick);
            // Gabled roof
            p.add(Shape::convex_polygon(
                vec![pt(0.12, 0.45), pt(0.50, 0.22), pt(0.88, 0.45)],
                roof_slate,
                Stroke::NONE,
            ));
            // Exhaust chimney
            p.rect_filled(r(0.66, 0.16, 0.74, 0.36), 0.5, steel_dark);
            // Wide locomotive portal doorway
            p.rect_filled(r(0.32, 0.54, 0.68, 0.85), 1.5, Color32::from_rgb(30, 41, 59));
            p.rect_stroke(r(0.32, 0.54, 0.68, 0.85), 1.5, Stroke::new(1.0, steel), StrokeKind::Inside);
            // Rails entering shed
            p.line_segment([pt(0.42, 0.85), pt(0.46, 0.74)], Stroke::new(1.0, steel));
            p.line_segment([pt(0.58, 0.85), pt(0.54, 0.74)], Stroke::new(1.0, steel));
        }
        Some("town-house") => {
            // Half-timbered facade
            p.rect_filled(r(0.24, 0.44, 0.76, 0.85), 1.0, plaster);
            // Steep gabled roof
            p.add(Shape::convex_polygon(
                vec![pt(0.18, 0.46), pt(0.50, 0.15), pt(0.82, 0.46)],
                roof_red,
                Stroke::NONE,
            ));
            // Timber framing beams
            let beam = Stroke::new(1.1, timber);
            p.line_segment([pt(0.24, 0.62), pt(0.76, 0.62)], beam);
            p.line_segment([pt(0.50, 0.44), pt(0.50, 0.85)], beam);
            p.line_segment([pt(0.24, 0.44), pt(0.38, 0.62)], beam);
            p.line_segment([pt(0.76, 0.44), pt(0.62, 0.62)], beam);
            // Warm lit windows
            p.rect_filled(r(0.31, 0.68, 0.43, 0.78), 0.5, win_warm);
            p.rect_filled(r(0.57, 0.68, 0.69, 0.78), 0.5, win_warm);
        }
        Some("apartment-house") => {
            // Wide 3-storey multi-family residential facade
            p.rect_filled(r(0.14, 0.36, 0.86, 0.85), 1.0, plaster);
            // Pitched terracotta roof + penthouse dormer
            p.add(Shape::convex_polygon(
                vec![pt(0.10, 0.38), pt(0.50, 0.14), pt(0.90, 0.38)],
                roof_red,
                Stroke::NONE,
            ));
            p.rect_filled(r(0.37, 0.23, 0.63, 0.37), 0.8, plaster);
            p.rect_filled(r(0.41, 0.26, 0.59, 0.34), 0.5, win_warm);
            // Central glazed stairwell column
            p.rect_filled(r(0.45, 0.40, 0.55, 0.85), 0.5, glass);
            p.rect_filled(r(0.44, 0.72, 0.56, 0.85), 0.5, timber);
            // 2 balconies + lit windows for the 4 main units
            for fy in [0.43_f32, 0.60, 0.74] {
                p.rect_filled(r(0.20, fy, 0.30, fy + 0.08), 0.5, win_warm);
                p.rect_filled(r(0.32, fy, 0.41, fy + 0.08), 0.5, roof_slate);
                p.rect_filled(r(0.59, fy, 0.68, fy + 0.08), 0.5, roof_slate);
                p.rect_filled(r(0.70, fy, 0.80, fy + 0.08), 0.5, win_warm);
            }
            for by in [0.53_f32, 0.69] {
                p.line_segment([pt(0.18, by), pt(0.42, by)], Stroke::new(1.5, steel_dark));
                p.line_segment([pt(0.58, by), pt(0.82, by)], Stroke::new(1.5, steel_dark));
            }
        }
        Some("water-tower") => {
            // Tapered stone shaft
            p.add(Shape::convex_polygon(
                vec![pt(0.35, 0.85), pt(0.39, 0.46), pt(0.61, 0.46), pt(0.65, 0.85)],
                brick,
                Stroke::NONE,
            ));
            // Wider cylindrical water tank
            p.rect_filled(r(0.28, 0.28, 0.72, 0.48), 1.5, timber);
            p.line_segment([pt(0.28, 0.35), pt(0.72, 0.35)], Stroke::new(0.9, steel));
            p.line_segment([pt(0.28, 0.42), pt(0.72, 0.42)], Stroke::new(0.9, steel));
            // Conical roof
            p.add(Shape::convex_polygon(
                vec![pt(0.24, 0.29), pt(0.50, 0.12), pt(0.76, 0.29)],
                roof_slate,
                Stroke::NONE,
            ));
        }
        Some("coaling-station") => {
            // Coal bunker pile on left
            p.add(Shape::convex_polygon(
                vec![pt(0.14, 0.85), pt(0.26, 0.66), pt(0.42, 0.85)],
                Color32::from_rgb(30, 41, 59),
                Stroke::NONE,
            ));
            // Elevated coal hopper + steel support legs
            p.line_segment([pt(0.50, 0.85), pt(0.50, 0.48)], Stroke::new(1.5, steel_dark));
            p.line_segment([pt(0.78, 0.85), pt(0.78, 0.48)], Stroke::new(1.5, steel_dark));
            p.rect_filled(r(0.46, 0.30, 0.82, 0.50), 1.0, steel_dark);
            p.rect_filled(r(0.50, 0.26, 0.78, 0.32), 0.5, Color32::from_rgb(30, 41, 59));
            // Crane jib arm
            p.line_segment([pt(0.30, 0.68), pt(0.52, 0.22)], Stroke::new(1.5, steel));
            p.line_segment([pt(0.52, 0.22), pt(0.36, 0.42)], Stroke::new(0.9, steel));
        }
        Some("diesel-fuel-station") => {
            // Horizontal cylindrical diesel tank
            p.rect_filled(r(0.16, 0.44, 0.60, 0.68), 5.0, steel);
            p.line_segment([pt(0.24, 0.68), pt(0.24, 0.85)], Stroke::new(1.6, steel_dark));
            p.line_segment([pt(0.52, 0.68), pt(0.52, 0.85)], Stroke::new(1.6, steel_dark));
            // Fuel dispenser canopy on right
            p.rect_filled(r(0.62, 0.36, 0.88, 0.42), 1.0, Color32::from_rgb(2, 132, 199));
            p.line_segment([pt(0.75, 0.42), pt(0.75, 0.85)], Stroke::new(1.5, steel_dark));
            p.rect_filled(r(0.68, 0.62, 0.82, 0.85), 1.0, Color32::from_rgb(234, 88, 12));
        }
        Some("light-signal") => {
            // Steel mast + base
            p.line_segment([pt(0.50, 0.22), pt(0.50, 0.85)], Stroke::new(2.0, steel));
            p.rect_filled(r(0.38, 0.80, 0.62, 0.86), 1.0, steel_dark);
            // Black signal head
            p.rect_filled(r(0.37, 0.16, 0.63, 0.54), 3.0, Color32::from_rgb(24, 30, 42));
            p.rect_stroke(r(0.37, 0.16, 0.63, 0.54), 3.0, Stroke::new(0.9, steel), StrokeKind::Inside);
            // Red & Green lenses
            p.circle_filled(pt(0.50, 0.27), w * 0.065, Color32::from_rgb(239, 68, 68));
            p.circle_filled(pt(0.50, 0.43), w * 0.065, Color32::from_rgb(34, 197, 94));
        }
        Some("buffer-stop") => {
            // Track rails
            p.line_segment([pt(0.14, 0.80), pt(0.84, 0.80)], Stroke::new(1.8, steel));
            // Steel A-frame struts
            p.line_segment([pt(0.28, 0.80), pt(0.66, 0.38)], Stroke::new(2.0, steel_dark));
            p.line_segment([pt(0.76, 0.80), pt(0.66, 0.38)], Stroke::new(2.0, steel_dark));
            // Red/white buffer beam
            p.rect_filled(r(0.58, 0.34, 0.74, 0.50), 1.0, Color32::from_rgb(220, 38, 38));
            p.rect_filled(r(0.63, 0.36, 0.69, 0.48), 0.5, Color32::WHITE);
        }
        Some("pine-tree") => {
            // Trunk
            p.rect_filled(r(0.45, 0.70, 0.55, 0.85), 0.5, timber);
            // 3 layered conifer tiers
            let dark_pine = Color32::from_rgb(21, 128, 61);
            let mid_pine = Color32::from_rgb(22, 163, 74);
            let light_pine = Color32::from_rgb(34, 197, 94);
            p.add(Shape::convex_polygon(
                vec![pt(0.20, 0.74), pt(0.50, 0.42), pt(0.80, 0.74)],
                dark_pine,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![pt(0.26, 0.56), pt(0.50, 0.28), pt(0.74, 0.56)],
                mid_pine,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![pt(0.33, 0.39), pt(0.50, 0.14), pt(0.67, 0.39)],
                light_pine,
                Stroke::NONE,
            ));
        }
        Some("christmas-tree") => {
            p.rect_filled(r(0.46, 0.76, 0.54, 0.88), 0.5, timber);
            for (y0, y1, half, col) in [
                (0.78, 0.48, 0.30, Color32::from_rgb(20, 83, 45)),
                (0.60, 0.33, 0.23, Color32::from_rgb(22, 101, 52)),
                (0.43, 0.18, 0.16, Color32::from_rgb(21, 128, 61)),
            ] {
                p.add(Shape::convex_polygon(vec![pt(0.50 - half, y0), pt(0.50, y1), pt(0.50 + half, y0)], col, Stroke::NONE));
            }
            // Baubles, lights & star
            let (red, gold) = (Color32::from_rgb(220, 38, 38), Color32::from_rgb(250, 204, 21));
            for (x, y, col) in [
                (0.26, 0.78, red), (0.42, 0.79, gold), (0.58, 0.78, red), (0.74, 0.79, gold), (0.44, 0.67, red), (0.60, 0.68, gold),
                (0.32, 0.60, gold), (0.50, 0.61, red), (0.68, 0.60, gold), (0.40, 0.43, red), (0.60, 0.43, gold), (0.50, 0.34, red),
            ] {
                p.circle_filled(pt(x, y), w * 0.026, col);
            }
            let star: Vec<_> = (0..10)
                .map(|k| {
                    let a = std::f32::consts::PI * (0.5 + k as f32 / 5.0);
                    let rad = if k % 2 == 0 { 0.085 } else { 0.036 };
                    pt(0.50 + a.cos() * rad, 0.17 - a.sin() * rad)
                })
                .collect();
            for k in 0..10 {
                p.add(Shape::convex_polygon(vec![pt(0.50, 0.17), star[k], star[(k + 1) % 10]], gold, Stroke::NONE));
            }
        }
        Some("deciduous-tree") => {
            // Trunk & fork
            p.rect_filled(r(0.44, 0.58, 0.56, 0.85), 1.0, timber);
            // Multi-lobe oak canopy
            let leaf_dark = Color32::from_rgb(22, 163, 74);
            let leaf_mid = Color32::from_rgb(34, 197, 94);
            let leaf_hi = Color32::from_rgb(74, 222, 128);
            p.circle_filled(pt(0.34, 0.48), w * 0.16, leaf_dark);
            p.circle_filled(pt(0.66, 0.48), w * 0.16, leaf_dark);
            p.circle_filled(pt(0.50, 0.34), w * 0.19, leaf_mid);
            p.circle_filled(pt(0.45, 0.44), w * 0.14, leaf_hi);
        }
        Some("platform-lamp") => {
            // Curved swan-neck mast
            p.line_segment([pt(0.38, 0.85), pt(0.38, 0.26)], Stroke::new(1.8, steel));
            p.line_segment([pt(0.38, 0.26), pt(0.46, 0.18)], Stroke::new(1.6, steel));
            p.line_segment([pt(0.46, 0.18), pt(0.62, 0.22)], Stroke::new(1.6, steel));
            // Glow + lantern head
            p.circle_filled(
                pt(0.64, 0.27),
                w * 0.15,
                Color32::from_rgba_unmultiplied(253, 224, 71, 60),
            );
            p.circle_filled(pt(0.64, 0.25), w * 0.065, win_warm);
            p.rect_filled(r(0.31, 0.80, 0.45, 0.86), 0.5, steel_dark);
        }
        Some("platform") => {
            // Concrete platform deck
            p.rect_filled(r(0.12, 0.72, 0.88, 0.85), 1.0, steel);
            // Support pillars
            p.line_segment([pt(0.30, 0.44), pt(0.30, 0.72)], Stroke::new(1.6, steel_dark));
            p.line_segment([pt(0.70, 0.44), pt(0.70, 0.72)], Stroke::new(1.6, steel_dark));
            // Cantilevered canopy roof
            p.add(Shape::convex_polygon(
                vec![pt(0.12, 0.44), pt(0.50, 0.35), pt(0.88, 0.44), pt(0.88, 0.49), pt(0.12, 0.49)],
                roof_slate,
                Stroke::NONE,
            ));
            // Tiny station clock
            p.circle_filled(pt(0.50, 0.54), w * 0.045, Color32::WHITE);
        }
        Some("turntable-trainhall") => {
            // Curved fan roundhouse roof arc
            p.add(Shape::convex_polygon(
                vec![pt(0.14, 0.46), pt(0.50, 0.24), pt(0.86, 0.46), pt(0.82, 0.54), pt(0.18, 0.54)],
                roof_slate,
                Stroke::NONE,
            ));
            // Brick curved wall with 3 radial locomotive stalls
            p.rect_filled(r(0.16, 0.50, 0.84, 0.85), 1.5, brick);
            for fx in [0.22_f32, 0.44, 0.66] {
                p.rect_filled(r(fx, 0.60, fx + 0.13, 0.85), 1.0, Color32::from_rgb(30, 41, 59));
            }
        }
        Some("skyscraper") => {
            // Tall tapered antenna spire + red aviation beacon
            p.line_segment([pt(0.50, 0.08), pt(0.50, 0.20)], Stroke::new(1.2, steel));
            p.circle_filled(pt(0.50, 0.08), 1.4, Color32::from_rgb(239, 68, 68));
            // Crown setback + mid setback + tall lower shaft
            p.rect_filled(r(0.38, 0.19, 0.62, 0.30), 0.8, steel_dark);
            p.rect_filled(r(0.32, 0.29, 0.68, 0.48), 0.8, roof_slate);
            p.rect_filled(r(0.25, 0.47, 0.75, 0.85), 1.0, roof_slate);
            // Illuminated glass bands
            for fy in [0.22_f32, 0.34, 0.41, 0.52, 0.60, 0.68, 0.76] {
                let inset = if fy < 0.29 { 0.41 } else if fy < 0.47 { 0.36 } else { 0.30 };
                p.rect_filled(r(inset, fy, 1.0 - inset, fy + 0.045), 0.5, glass);
            }
        }
        Some("industry-building") => {
            // Main factory hall
            p.rect_filled(r(0.12, 0.48, 0.68, 0.85), 1.0, plaster);
            // 3-tooth sawtooth roof (Sheddach)
            for i in 0..3 {
                let x0 = 0.12 + i as f32 * 0.186;
                let x1 = x0 + 0.186;
                p.add(Shape::convex_polygon(
                    vec![pt(x0, 0.48), pt(x0 + 0.04, 0.34), pt(x1, 0.48)],
                    roof_slate,
                    Stroke::NONE,
                ));
            }
            // Factory windows
            for fx in [0.18_f32, 0.36, 0.52] {
                p.rect_filled(r(fx, 0.58, fx + 0.10, 0.70), 0.5, glass);
            }
            // Cylindrical steel silo on right
            p.rect_filled(r(0.72, 0.28, 0.88, 0.85), 2.5, steel);
            p.line_segment([pt(0.72, 0.44), pt(0.88, 0.44)], Stroke::new(0.8, steel_dark));
            p.line_segment([pt(0.72, 0.64), pt(0.88, 0.64)], Stroke::new(0.8, steel_dark));
        }
        _ => {
            // Custom .glb / .gltf isometric 3D cube badge
            let top_col = Color32::from_rgb(129, 140, 248);
            let left_col = Color32::from_rgb(99, 102, 241);
            let right_col = Color32::from_rgb(67, 56, 202);
            let top = vec![pt(0.50, 0.18), pt(0.78, 0.34), pt(0.50, 0.50), pt(0.22, 0.34)];
            let left = vec![pt(0.22, 0.34), pt(0.50, 0.50), pt(0.50, 0.82), pt(0.22, 0.66)];
            let right = vec![pt(0.78, 0.34), pt(0.50, 0.50), pt(0.50, 0.82), pt(0.78, 0.66)];
            p.add(Shape::convex_polygon(top, top_col, Stroke::NONE));
            p.add(Shape::convex_polygon(left, left_col, Stroke::NONE));
            p.add(Shape::convex_polygon(right, right_col, Stroke::NONE));
            p.line_segment([pt(0.50, 0.50), pt(0.50, 0.82)], Stroke::new(0.9, Color32::from_rgba_unmultiplied(255, 255, 255, 110)));
            p.line_segment([pt(0.22, 0.34), pt(0.50, 0.50)], Stroke::new(0.9, Color32::from_rgba_unmultiplied(255, 255, 255, 110)));
            p.line_segment([pt(0.78, 0.34), pt(0.50, 0.50)], Stroke::new(0.9, Color32::from_rgba_unmultiplied(255, 255, 255, 110)));
        }
    }
}
