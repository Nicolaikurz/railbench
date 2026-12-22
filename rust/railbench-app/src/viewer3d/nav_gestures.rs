//! Scroll-wheel, trackpad and pinch navigation for the 3D viewport.
//!
//! Mouse wheels zoom on every platform. On macOS, trackpads and the Magic Mouse report precise
//! `Point` deltas, which pan, orbit (Option) or zoom (Ctrl/Cmd). Pinch gestures zoom, as does
//! Ctrl/Cmd+wheel (how Windows reports a touchpad pinch).

use super::*;

/// A pause this long (seconds) ends a scroll gesture; the next event starts a new one.
const GESTURE_IDLE_SECS: f64 = 0.15;

#[derive(Clone, Copy, PartialEq, Debug)]
enum ScrollAction {
    Ignore,
    Pan,
    Orbit,
    Zoom,
}

/// The scroll in progress. It keeps its action until a pause, so releasing a modifier during
/// momentum or egui's smoothing does not turn it into something else. Pressing one does.
#[derive(Clone, Copy)]
struct ScrollGesture {
    action: ScrollAction,
    precise: bool,
    hovered: bool,
    modifiers: egui::Modifiers,
    last_event_time: f64,
}

impl ScrollGesture {
    /// Whether a scroll event at `time` belongs to this gesture rather than starting a new one.
    fn continues(&self, precise: bool, m: egui::Modifiers, hovered: bool, time: f64) -> bool {
        let old = self.modifiers;
        let pressed = (m.alt && !old.alt)
            || (m.shift && !old.shift)
            || (m.ctrl && !old.ctrl)
            || (m.mac_cmd && !old.mac_cmd);
        // Wheel notches have no momentum, so turning the wheel while entering the view works.
        let wheel_entered = !precise && hovered && !self.hovered;
        self.precise == precise
            && !pressed
            && !wheel_entered
            && time - self.last_event_time < GESTURE_IDLE_SECS
    }
}

fn action_for(precise: bool, m: egui::Modifiers, sculpt_mode: bool, hovered: bool) -> ScrollAction {
    let brush_modifier = m.shift || m.ctrl || m.command || m.mac_cmd;
    if !hovered || (sculpt_mode && brush_modifier) {
        ScrollAction::Ignore
    } else if !precise {
        ScrollAction::Zoom
    } else if m.shift {
        ScrollAction::Ignore
    } else if m.ctrl || m.mac_cmd {
        ScrollAction::Zoom
    } else if m.alt {
        ScrollAction::Orbit
    } else {
        ScrollAction::Pan
    }
}

/// Applies this frame's scroll and pinch input to `camera`. Call it every frame, hovered or not,
/// so that scrolls started over another panel are recognized.
pub(super) fn apply_scroll_and_pinch(
    ctx: &egui::Context,
    camera: &mut Camera3D,
    sculpt_mode: bool,
    hovered: bool,
) {
    // Only macOS pairs precise scrolling with pinch; elsewhere (Wayland) scrolling keeps zooming.
    apply_with(ctx, camera, sculpt_mode, hovered, cfg!(target_os = "macos"));
}

fn apply_with(
    ctx: &egui::Context,
    camera: &mut Camera3D,
    sculpt_mode: bool,
    hovered: bool,
    trackpad_navigation: bool,
) {
    let id = egui::Id::new("viewer3d_scroll_gesture");
    let mut gesture = ctx.data(|d| d.get_temp::<ScrollGesture>(id));
    let mut precise_delta = egui::Vec2::ZERO;
    let mut pinch = 1.0_f32;

    let (wheel_y, wheel_zoom) = ctx.input(|i| {
        for event in &i.events {
            match event {
                egui::Event::MouseWheel { unit, delta, modifiers } => {
                    let precise = trackpad_navigation && *unit == egui::MouseWheelUnit::Point;
                    let action = match gesture {
                        Some(g) if g.continues(precise, *modifiers, hovered, i.time) => g.action,
                        _ => action_for(precise, *modifiers, sculpt_mode, hovered),
                    };
                    gesture = Some(ScrollGesture {
                        action,
                        precise,
                        hovered,
                        modifiers: *modifiers,
                        last_event_time: i.time,
                    });
                    if precise {
                        precise_delta += *delta;
                    }
                }
                egui::Event::Zoom(factor) => pinch *= *factor,
                _ => {}
            }
        }
        // egui's own zoom factor covers Ctrl/Cmd+wheel, but also pinches (handled above) and
        // touchscreens, where the first finger already drags the view.
        let zoom = if i.multi_touch().is_some() { 1.0 } else { i.zoom_delta() / pinch };
        (i.smooth_scroll_delta.y, zoom)
    });
    if let Some(g) = gesture {
        ctx.data_mut(|d| d.insert_temp(id, g));
    }
    if !hovered {
        return;
    }

    match gesture {
        Some(ScrollGesture { action, precise: true, .. }) => match action {
            ScrollAction::Ignore => {}
            ScrollAction::Pan => camera.pan_by_screen_delta(precise_delta),
            ScrollAction::Orbit => camera.orbit_by_screen_delta(precise_delta),
            ScrollAction::Zoom => zoom_in(camera, (precise_delta.y / 200.0).exp()),
        },
        Some(ScrollGesture { action: ScrollAction::Zoom, precise: false, .. }) => {
            if wheel_y.abs() > 0.01 {
                camera.zoom_by_distance_factor((1.0 - wheel_y * 0.0018).clamp(0.75, 1.35));
            }
            zoom_in(camera, wheel_zoom);
        }
        _ => {}
    }
    zoom_in(camera, pinch);
}

fn zoom_in(camera: &mut Camera3D, magnification: f32) {
    if magnification.is_finite() && magnification > 0.0 && magnification != 1.0 {
        camera.zoom_by_distance_factor(1.0 / magnification);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{vec2, Event, Modifiers, MouseWheelUnit, Vec2};
    use MouseWheelUnit::{Line, Point};

    /// Drives the viewport one 60 Hz frame at a time.
    struct Sim {
        ctx: egui::Context,
        camera: Camera3D,
        time: f64,
        sculpt: bool,
        hovered: bool,
        mac: bool,
    }

    impl Sim {
        fn new() -> Self {
            Self {
                ctx: egui::Context::default(),
                camera: Camera3D::default(),
                time: 1.0,
                sculpt: false,
                hovered: true,
                mac: true,
            }
        }

        fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
            self.time += 1.0 / 60.0;
            let input =
                egui::RawInput { events, modifiers, time: Some(self.time), ..Default::default() };
            let (camera, sculpt, hovered, mac) =
                (&mut self.camera, self.sculpt, self.hovered, self.mac);
            let _ = self.ctx.run(input, |ctx| apply_with(ctx, camera, sculpt, hovered, mac));
        }

        fn scroll(&mut self, unit: MouseWheelUnit, delta: Vec2, modifiers: Modifiers) {
            self.frame(vec![Event::MouseWheel { unit, delta, modifiers }], modifiers);
        }

        fn idle(&mut self, frames: usize) {
            for _ in 0..frames {
                self.frame(vec![], Modifiers::NONE);
            }
        }

        /// (target moved, orbited, zoomed) relative to the default camera.
        fn changes(&self) -> (bool, bool, bool) {
            let (c, d) = (&self.camera, Camera3D::default());
            (
                c.target != d.target,
                (c.yaw, c.pitch) != (d.yaw, d.pitch),
                c.distance != d.distance,
            )
        }
    }

    const PAN: (bool, bool, bool) = (true, false, false);
    const ORBIT: (bool, bool, bool) = (false, true, false);
    const ZOOM: (bool, bool, bool) = (false, false, true);
    const NOTHING: (bool, bool, bool) = (false, false, false);

    #[test]
    fn mouse_wheel_and_ctrl_wheel_zoom_in_on_every_platform() {
        for mac in [true, false] {
            for m in [Modifiers::NONE, Modifiers::CTRL] {
                let mut s = Sim { mac, ..Sim::new() };
                s.scroll(Line, vec2(0.0, 1.0), m);
                s.idle(20);
                assert_eq!(s.changes(), ZOOM);
                assert!(s.camera.distance < Camera3D::default().distance);
            }
        }
    }

    #[test]
    fn trackpad_pan_makes_the_scene_follow_the_fingers() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0));
        let start = Camera3D::default();
        let before = start.world_to_screen(rect, start.target).unwrap();
        for delta in [vec2(40.0, 0.0), vec2(0.0, 40.0)] {
            let mut s = Sim::new();
            s.scroll(Point, delta, Modifiers::NONE);
            s.idle(20);
            assert_eq!(s.changes(), PAN);
            let moved = s.camera.world_to_screen(rect, start.target).unwrap() - before;
            assert!(moved.dot(delta) > 0.0, "{delta:?} moved the scene by {moved:?}");
            assert!(moved.normalized().dot(delta.normalized()) > 0.95);
        }
    }

    #[test]
    fn option_trackpad_scroll_orbits_even_after_key_release() {
        let mut s = Sim::new();
        s.scroll(Point, vec2(40.0, 10.0), Modifiers::ALT);
        let yaw = s.camera.yaw;
        // Momentum events after the key was released still belong to the orbit.
        for _ in 0..30 {
            s.scroll(Point, vec2(3.0, 1.0), Modifiers::NONE);
        }
        assert_eq!(s.changes(), ORBIT);
        assert!(s.camera.yaw < yaw);
        // After a pause, a plain scroll is a new gesture.
        s.idle(20);
        s.scroll(Point, vec2(5.0, 0.0), Modifiers::NONE);
        assert!(s.changes().0);
    }

    #[test]
    fn ctrl_or_cmd_trackpad_scroll_zooms_and_shift_is_left_alone() {
        for (m, expected) in
            [(Modifiers::MAC_CMD, ZOOM), (Modifiers::CTRL, ZOOM), (Modifiers::SHIFT, NOTHING)]
        {
            let mut s = Sim::new();
            s.scroll(Point, vec2(0.0, 40.0), m);
            s.scroll(Point, vec2(0.0, 3.0), Modifiers::NONE);
            s.idle(20);
            assert_eq!(s.changes(), expected);
        }
    }

    #[test]
    fn pinch_zooms_and_respects_distance_limits() {
        let pinch = |factor: f32, sculpt: bool| {
            let mut s = Sim { sculpt, ..Sim::new() };
            s.frame(vec![Event::Zoom(factor)], Modifiers::NONE);
            s.camera.distance
        };
        assert!((pinch(1.25, true) - Camera3D::default().distance / 1.25).abs() < 0.1);
        assert_eq!(pinch(1e6, false), 60.0);
        assert_eq!(pinch(1e-6, false), 25000.0);
    }

    #[test]
    fn brush_modifiers_never_move_camera_even_after_key_release() {
        for m in [Modifiers::SHIFT, Modifiers::CTRL, Modifiers::MAC_CMD] {
            for (unit, y) in [(Point, 40.0), (Line, 1.0)] {
                let mut s = Sim { sculpt: true, ..Sim::new() };
                s.scroll(unit, vec2(0.0, y), m);
                s.idle(20);
                assert_eq!(s.changes(), NOTHING, "{m:?} {unit:?}");
            }
        }
    }

    #[test]
    fn pressing_a_modifier_mid_scroll_takes_effect() {
        let mut s = Sim::new();
        s.scroll(Point, vec2(10.0, 0.0), Modifiers::NONE);
        let target = s.camera.target;
        s.scroll(Point, vec2(10.0, 0.0), Modifiers::ALT);
        assert_eq!(s.camera.target, target);
        assert_ne!(s.camera.yaw, Camera3D::default().yaw);

        for (unit, y) in [(Point, 10.0), (Line, 1.0)] {
            let mut s = Sim { sculpt: true, ..Sim::new() };
            s.scroll(unit, vec2(0.0, y), Modifiers::NONE);
            let (target, distance) = (s.camera.target, s.camera.distance);
            for _ in 0..10 {
                s.scroll(unit, vec2(0.0, y), Modifiers::CTRL);
            }
            assert_eq!((s.camera.target, s.camera.distance), (target, distance));
        }
    }

    #[test]
    fn wheel_notch_and_following_pinch_zoom_by_the_expected_amount() {
        let mut s = Sim::new();
        s.scroll(Line, vec2(0.0, 1.0), Modifiers::NONE);
        s.idle(30);
        let ratio = s.camera.distance / Camera3D::default().distance;
        assert!((0.925..0.935).contains(&ratio), "one notch scaled distance by {ratio}");
        let before = s.camera.distance;
        s.frame(vec![Event::Zoom(1.25)], Modifiers::NONE);
        assert!((s.camera.distance - before / 1.25).abs() < 0.1);
    }

    #[test]
    fn scroll_started_over_another_panel() {
        // Trackpad momentum carried into the view is ignored.
        let mut s = Sim { hovered: false, ..Sim::new() };
        s.scroll(Point, vec2(0.0, 40.0), Modifiers::NONE);
        s.hovered = true;
        s.scroll(Point, vec2(0.0, 40.0), Modifiers::NONE);
        s.idle(20);
        assert_eq!(s.changes(), NOTHING);

        // Wheel notches zoom as soon as the pointer is over the view.
        let mut s = Sim { hovered: false, ..Sim::new() };
        s.scroll(Line, vec2(0.0, 1.0), Modifiers::NONE);
        assert_eq!(s.changes(), NOTHING);
        s.hovered = true;
        s.scroll(Line, vec2(0.0, 1.0), Modifiers::NONE);
        assert_eq!(s.changes(), ZOOM);
    }

    #[test]
    fn precise_scroll_keeps_zooming_outside_macos() {
        let mut s = Sim { mac: false, ..Sim::new() };
        s.scroll(Point, vec2(5.0, 40.0), Modifiers::NONE);
        s.idle(20);
        assert_eq!(s.changes(), ZOOM);
    }
}
