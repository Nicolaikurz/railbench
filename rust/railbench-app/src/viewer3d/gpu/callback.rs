use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

static WGPU_RENDERER_ACTIVE: AtomicBool = AtomicBool::new(true);

pub fn set_wgpu_renderer_active(active: bool) {
    WGPU_RENDERER_ACTIVE.store(active, Ordering::Relaxed);
}

pub fn is_wgpu_renderer_active() -> bool {
    WGPU_RENDERER_ACTIVE.load(Ordering::Relaxed)
}

pub(in crate::viewer3d) fn paint_glow_fallback_notice(
    painter: &egui::Painter,
    rect: Rect,
    clear_color: [f64; 3],
    is_de: bool,
) {
    let to_u8 = |v: f64| -> u8 { (v.clamp(0.0, 1.0) * 255.0).round() as u8 };
    let bg = Color32::from_rgb(
        to_u8(clear_color[0]),
        to_u8(clear_color[1]),
        to_u8(clear_color[2]),
    );
    painter.rect_filled(rect, 0.0, bg);
    let msg = if is_de {
        "OpenGL (glow) Fallback aktiv — 3D-Hardware-Ansicht benötigt einen wgpu/Metal/Vulkan GPU-Adapter"
    } else {
        "OpenGL (glow) fallback active — 3D hardware view requires a wgpu/Metal/Vulkan GPU adapter"
    };
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        msg,
        egui::FontId::proportional(13.0),
        Color32::from_rgb(226, 232, 240),
    );
}

pub(in crate::viewer3d) const VEHICLE_SHADOW_MIN_INTERVAL_MS: u64 = 120;

pub(in crate::viewer3d) type ShadowKey = (
    Option<u64>,
    Option<u64>,
    Option<u64>,
    Option<u64>,
    i32,
    u8,
);

/// Decides whether the 2048x2048 directional shadow depth map needs re-rendering.
/// Static layout/env changes update immediately, while vehicle-only motion is throttled
/// (~8 Hz) and continuous day/night playback updates at ~2 Hz so cab/3D FPS stay high.
pub(in crate::viewer3d) fn should_render_shadow_map(
    prev_key: Option<ShadowKey>,
    new_key: ShadowKey,
    day_night_active: bool,
    elapsed_since_last: Option<std::time::Duration>,
) -> bool {
    let Some(prev) = prev_key else {
        return true;
    };
    let static_changed = (prev.0, prev.1, prev.2, prev.5) != (new_key.0, new_key.1, new_key.2, new_key.5);
    if static_changed {
        return true;
    }
    if prev.4 != new_key.4 {
        if !day_night_active {
            return true;
        }
        return elapsed_since_last
            .is_none_or(|d| d >= std::time::Duration::from_millis(500));
    }
    if prev.3 != new_key.3 {
        return elapsed_since_last.is_none_or(|d| {
            d >= std::time::Duration::from_millis(VEHICLE_SHADOW_MIN_INTERVAL_MS)
        });
    }
    false
}

pub(in crate::viewer3d) struct Viewport3DCallback {
    pub(in crate::viewer3d) uniforms: Uniforms3D,
    pub(in crate::viewer3d) bundle: Option<Scene3DBundle>,
    pub(in crate::viewer3d) vehicles_mesh: Option<(u64, Arc<SceneMesh3D>)>,
    pub(in crate::viewer3d) time_of_day: f32,
    pub(in crate::viewer3d) env_mode: Viewer3DEnv,
    pub(in crate::viewer3d) viewport_px: [u32; 2],
    pub(in crate::viewer3d) clear_color: [f64; 3],
    pub(in crate::viewer3d) is_cab_view: bool,
    pub(in crate::viewer3d) shadows_enabled: bool,
    pub(in crate::viewer3d) day_night_active: bool,
}

impl egui_wgpu::CallbackTrait for Viewport3DCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let state = callback_resources
            .entry::<Gpu3DState>()
            .or_insert_with(|| Gpu3DState::new(device, wgpu::TextureFormat::Bgra8Unorm, WINDOW_MSAA_SAMPLES));

        state.ensure_offscreen(device, self.viewport_px[0], self.viewport_px[1], self.is_cab_view);
        queue.write_buffer(&state.uniform_buf, 0, bytemuck::bytes_of(&self.uniforms));

        if let Some(bundle) = &self.bundle {
            state.slot_env.sync(device, queue, bundle.env.as_ref(), "railbench_3d_env", None);
            state.slot_boards.sync(device, queue, bundle.boards.as_ref(), "railbench_3d_boards", None);
            state.slot_terrain.sync(device, queue, bundle.terrain.as_ref(), "railbench_3d_terrain", None);
            state.slot_tracks.sync(
                device,
                queue,
                bundle.tracks.as_ref(),
                "railbench_3d_tracks",
                Some((&state.tex_bgl, &state.tex_sampler, &mut state.texture_cache)),
            );
        }
        state.slot_vehicles.sync(
            device,
            queue,
            self.vehicles_mesh.as_ref(),
            "railbench_3d_vehicles",
            None,
        );
        state.celestial_slot.update(device, queue, self.time_of_day, self.env_mode);

        // Render directional sun depth shadow map (2048x2048), throttled for dynamic vehicles & day/night playback
        let sun_bucket = (self.time_of_day.rem_euclid(24.0) * 60.0).round() as i32;
        let geo_sigs = (
            self.bundle.as_ref().and_then(|b| b.boards.as_ref().map(|(s, _)| *s)),
            self.bundle.as_ref().and_then(|b| b.terrain.as_ref().map(|(s, _)| *s)),
            self.bundle.as_ref().and_then(|b| b.tracks.as_ref().map(|(s, _)| *s)),
            self.vehicles_mesh.as_ref().map(|(ver, _)| *ver),
        );
        let new_shadow_key = (geo_sigs.0, geo_sigs.1, geo_sigs.2, geo_sigs.3, sun_bucket, self.env_mode as u8);
        let mut shadow_rendered = false;
        if self.shadows_enabled {
            let elapsed = state.last_shadow_time.map(|t| t.elapsed());
            let need_shadow = should_render_shadow_map(
                state.last_shadow_key,
                new_shadow_key,
                self.day_night_active,
                elapsed,
            );
            if need_shadow {
                let mut spass = egui_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("railbench_3d_shadow_pass"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &state.shadow_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                spass.set_pipeline(&state.shadow_pipeline);
                spass.set_bind_group(0, &state.shadow_bg, &[]);
                state.slot_boards.draw(&mut spass, &state.identity_instance_buf);
                state.slot_terrain.draw(&mut spass, &state.identity_instance_buf);
                state.slot_tracks.draw(&mut spass, &state.identity_instance_buf);
                state.slot_vehicles.draw(&mut spass, &state.identity_instance_buf);
                if !state.slot_tracks.textured_draws.is_empty() {
                    spass.set_pipeline(&state.shadow_textured_pipeline);
                    spass.set_bind_group(0, &state.shadow_bg, &[]);
                    state.slot_tracks.draw_textured_shadow(&mut spass);
                }
                drop(spass);
                state.last_shadow_key = Some(new_shadow_key);
                state.last_shadow_time = Some(std::time::Instant::now());
                shadow_rendered = true;
            }
        }

        // Skip redundant 4x MSAA 3D redraws when camera, scene slots, vehicles, shadows, and sky are unchanged
        // (e.g. hovering UI controls, menus, or sitting idle in 3D mode) — paint() blits cached color_view directly.
        let render_key = {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            let mut h = DefaultHasher::new();
            bytemuck::bytes_of(&self.uniforms).hash(&mut h);
            self.viewport_px.hash(&mut h);
            (self.env_mode as u8).hash(&mut h);
            self.shadows_enabled.hash(&mut h);
            for c in self.clear_color {
                c.to_bits().hash(&mut h);
            }
            state.slot_env.sig.hash(&mut h);
            state.slot_boards.sig.hash(&mut h);
            state.slot_terrain.sig.hash(&mut h);
            state.slot_tracks.sig.hash(&mut h);
            state.slot_vehicles.sig.hash(&mut h);
            state.celestial_slot.key.hash(&mut h);
            state.last_shadow_key.hash(&mut h);
            h.finish()
        };

        // Render the 3D scene into our 4x MSAA Color + Depth32Float buffer and resolve into color_view
        let offscreen_ref = if self.is_cab_view { &state.offscreen_cab } else { &state.offscreen };
        let skip_render = !shadow_rendered
            && offscreen_ref
                .as_ref()
                .is_some_and(|t| t.last_render_key == Some(render_key));
        if !skip_render {
        if let Some(ref target) = *offscreen_ref {
            let mut rpass = egui_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("railbench_3d_offscreen_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.msaa_view,
                    resolve_target: Some(&target.color_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: self.clear_color[0],
                            g: self.clear_color[1],
                            b: self.clear_color[2],
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            rpass.set_pipeline(&state.sky_pipeline);
            rpass.set_bind_group(0, &state.shadow_bg, &[]);
            rpass.draw(0..3, 0..1);

            rpass.set_pipeline(&state.scene_pipeline);
            rpass.set_bind_group(0, &state.scene_bg, &[]);
            if self.uniforms.cam_pos[1] >= -700.0 || self.env_mode == Viewer3DEnv::Minimal {
                state.slot_env.draw(&mut rpass, &state.identity_instance_buf);
            }
            state.slot_boards.draw(&mut rpass, &state.identity_instance_buf);
            state.slot_terrain.draw(&mut rpass, &state.identity_instance_buf);
            state.slot_tracks.draw(&mut rpass, &state.identity_instance_buf);
            state.slot_vehicles.draw(&mut rpass, &state.identity_instance_buf);
            state.celestial_slot.draw(&mut rpass, &state.identity_instance_buf);

            if !state.slot_tracks.textured_draws.is_empty() {
                rpass.set_pipeline(&state.textured_pipeline);
                rpass.set_bind_group(0, &state.scene_bg, &[]);
                state.slot_tracks.draw_textured(&mut rpass, &state.texture_cache);
            }

            let draw_env_glass = self.uniforms.cam_pos[1] >= -700.0 || self.env_mode == Viewer3DEnv::Minimal;
            if state.slot_tracks.glass_index_count > 0 || (draw_env_glass && state.slot_env.glass_index_count > 0) {
                rpass.set_pipeline(&state.glass_pipeline);
                rpass.set_bind_group(0, &state.scene_bg, &[]);
                state.slot_tracks.draw_glass(&mut rpass, &state.identity_instance_buf);
                if draw_env_glass {
                    state.slot_env.draw_glass(&mut rpass, &state.identity_instance_buf);
                }
            }
        }
        let offscreen_mut = if self.is_cab_view { &mut state.offscreen_cab } else { &mut state.offscreen };
        if let Some(ref mut target) = *offscreen_mut {
            target.last_render_key = Some(render_key);
        }
        }

        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(state) = callback_resources.get::<Gpu3DState>() {
            let offscreen_ref = if self.is_cab_view { &state.offscreen_cab } else { &state.offscreen };
            if let Some(ref target) = *offscreen_ref {
                render_pass.set_pipeline(&state.blit_pipeline);
                render_pass.set_bind_group(0, &target.blit_bg, &[]);
                render_pass.draw(0..3, 0..1);
            }
        }
    }
}

pub fn init_wgpu_3d_resources(cc: &eframe::CreationContext<'_>, surface_msaa_samples: u32) {
    let has_wgpu = cc.wgpu_render_state.is_some();
    set_wgpu_renderer_active(has_wgpu);
    if let Some(render_state) = &cc.wgpu_render_state {
        let mut res = render_state.renderer.write();
        let state = Gpu3DState::new(
            &render_state.device,
            render_state.target_format,
            surface_msaa_samples,
        );
        res.callback_resources.insert(state);
    }
}

pub fn release_wgpu_3d_resources(render_state: Option<&egui_wgpu::RenderState>) {
    if let Some(rs) = render_state {
        let mut res = rs.renderer.write();
        if let Some(state) = res.callback_resources.get_mut::<Gpu3DState>() {
            state.release_buffers_and_offscreen();
        }
    }
}

