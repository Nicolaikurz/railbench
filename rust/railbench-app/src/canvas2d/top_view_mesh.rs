use super::*;

pub(super) fn shade_top_view_vertex(
    pos: [f32; 3],
    normal: [f32; 3],
    color: [f32; 3],
    mat: [f32; 3],
    min_y: f32,
    max_y: f32,
    alpha: u8,
) -> Color32 {
    let nx = normal[0];
    let ny = normal[1];
    let nz = normal[2];
    let n_len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
    let (nx, ny, nz) = (nx / n_len, ny / n_len, nz / n_len);

    // Same primary sun & fill lighting directions as the 3D viewer (`viewer3d.rs`),
    // evaluated from directly overhead (`view_dir = (0, 1, 0)`).
    let sun_dir = [0.42_f32, 0.78, -0.46];
    let fill_dir = [-0.55_f32, 0.48, 0.68];
    let ndotl = (nx * sun_dir[0] + ny * sun_dir[1] + nz * sun_dir[2]).max(0.0);
    let ndotfill = (nx * fill_dir[0] + ny * fill_dir[1] + nz * fill_dir[2]).max(0.0);

    let hemi = (ny * 0.5 + 0.5).clamp(0.0, 1.0);
    let ambient = 0.34 + 0.22 * hemi;
    let diffuse = ndotl * 0.62 + ndotfill * 0.16;

    // Overhead half-vector between sun_dir and +Y (0, 1, 0)
    let hx = sun_dir[0];
    let hy = sun_dir[1] + 1.0;
    let hz = sun_dir[2];
    let h_len = (hx * hx + hy * hy + hz * hz).sqrt().max(1e-5);
    let ndoth = ((nx * hx + ny * hy + nz * hz) / h_len).max(0.0);
    let roughness = mat[0].clamp(0.08, 1.0);
    let metallic = mat[1].clamp(0.0, 1.0);
    let emissive = mat[2].clamp(0.0, 1.0);
    let spec_pow = (2.0 / (roughness * roughness).max(0.02)).clamp(4.0, 64.0);
    let spec = ndoth.powf(spec_pow) * (0.08 + 0.28 * metallic) * (1.0 - roughness * 0.65);

    // Subtle elevation ambient occlusion so recessed pits & lower plinths sit cleanly beneath coping/bridge/roofs
    let h_ratio = ((pos[1] - min_y) / (max_y - min_y).max(1.0)).clamp(0.0, 1.0);
    let ao = if min_y < -0.5 {
        0.78 + 0.28 * h_ratio
    } else {
        0.86 + 0.18 * h_ratio
    };

    let light = (ambient + diffuse) * ao;
    let r = ((color[0] * (light + emissive * 0.85) + spec).clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = ((color[1] * (light + emissive * 0.85) + spec).clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = ((color[2] * (light + emissive * 0.85) + spec).clamp(0.0, 1.0) * 255.0).round() as u8;

    if alpha == 255 {
        Color32::from_rgb(r, g, b)
    } else {
        Color32::from_rgba_unmultiplied(r, g, b, alpha)
    }
}

pub(super) fn project_3d_mesh_to_top_view_2d(
    verts: &[crate::viewer3d::Vertex3D],
    idxs: &[u32],
    glass_idxs: &[u32],
    min_y: f32,
    max_y: f32,
    translucent_floor: bool,
) -> CachedModelTopMesh2D {
    if idxs.len() < 3 && glass_idxs.len() < 3 {
        return CachedModelTopMesh2D::default();
    }

    // Collect visible triangles (skip faces pointing downward or nearly vertical invisible slivers)
    // and sort back-to-front by elevation (`y`) so coping, bridges, cabins & translucent roofs
    // render cleanly over pits, interior rails, and tracks.
    let mut raw_tris: Vec<(f32, [[f32; 2]; 3], [Color32; 3])> =
        Vec::with_capacity((idxs.len() + glass_idxs.len()) / 3);

    let mut collect = |tri_idxs: &[u32], is_glass: bool| {
        for tri in tri_idxs.chunks_exact(3) {
            let (v0, v1, v2) = (
                &verts[tri[0] as usize],
                &verts[tri[1] as usize],
                &verts[tri[2] as usize],
            );
            let (n0, n1, n2) = (v0.normal_f32(), v1.normal_f32(), v2.normal_f32());
            // Compute geometric face normal Y component in 3D `(X, Y, Z)`
            let ux = v1.pos[0] - v0.pos[0];
            let uz = v1.pos[2] - v0.pos[2];
            let vx = v2.pos[0] - v0.pos[0];
            let vz = v2.pos[2] - v0.pos[2];
            let fn_y = uz * vx - ux * vz;
            let avg_ny = (n0[1] + n1[1] + n2[1]) / 3.0;
            // Cull strictly downward-facing underside triangles
            if fn_y < -1e-4 && avg_ny < -0.05 {
                continue;
            }
            // Check 2D projected area in XZ plane to skip zero-area vertical edge slivers
            let area2_xz = (ux * vz - uz * vx).abs();
            if area2_xz < 0.02 {
                continue;
            }
            let sort_y = (v0.pos[1] + v1.pos[1] + v2.pos[1]) / 3.0
                + v0.pos[1].max(v1.pos[1]).max(v2.pos[1]) * 0.35;
            let pts = [
                [v0.pos[0], v0.pos[2]],
                [v1.pos[0], v1.pos[2]],
                [v2.pos[0], v2.pos[2]],
            ];
            let floor_slab = !is_glass
                && translucent_floor
                && v0.pos[1] <= 4.5
                && v1.pos[1] <= 4.5
                && v2.pos[1] <= 4.5;
            let alpha_of = |v: &crate::viewer3d::Vertex3D| -> u8 {
                if is_glass {
                    v.color[3]
                } else if floor_slab {
                    85
                } else {
                    255
                }
            };
            let cols = [
                shade_top_view_vertex(v0.pos, n0, v0.color_f32(), v0.mat_f32(), min_y, max_y, alpha_of(v0)),
                shade_top_view_vertex(v1.pos, n1, v1.color_f32(), v1.mat_f32(), min_y, max_y, alpha_of(v1)),
                shade_top_view_vertex(v2.pos, n2, v2.color_f32(), v2.mat_f32(), min_y, max_y, alpha_of(v2)),
            ];
            raw_tris.push((sort_y, pts, cols));
        }
    };

    collect(idxs, false);
    collect(glass_idxs, true);

    raw_tris.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let tris = raw_tris.into_iter().map(|(_, pts, cols)| (pts, cols)).collect();
    CachedModelTopMesh2D { tris }
}

pub(crate) fn build_model_top_view_mesh_2d(m: &Model3D) -> CachedModelTopMesh2D {
    let is_mtn = m.builtin_id.as_deref() == Some("mountain");
    let is_ground = m.builtin_id.as_deref() == Some("ground-terrain");
    if is_mtn || is_ground {
        return CachedModelTopMesh2D::default();
    }

    let scale = m.scale.unwrap_or(1.0) as f32;
    let w = (m.width as f32 * scale).max(4.0);
    let h = (m.height as f32 * scale).max(4.0);
    let d = (m.depth as f32 * scale).max(4.0);

    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    let mut glass_idxs = Vec::new();

    if m.builtin_id.is_some() {
        let mut local_m = m.clone();
        local_m.transform.x = 0.0;
        local_m.transform.y = 0.0;
        local_m.transform.rotation = 0.0;
        if local_m.builtin_id.as_deref() == Some("bahnsteig") {
            local_m.builtin_id = Some("platform".into());
        }
        crate::models3d_mesh::push_builtin_model_3d_with_glass(
            &mut verts,
            &mut idxs,
            Some(&mut glass_idxs),
            &local_m,
            0.0,
        );
    } else if m.file_data.is_some() || matches!(m.model_type.as_str(), "glb" | "gltf") {
        if let Some(parsed) = crate::model_tools::decode_custom_model_mesh(m) {
            let sx = (parsed.max[0] - parsed.min[0]).max(1e-4);
            let sy = (parsed.max[1] - parsed.min[1]).max(1e-4);
            let sz = (parsed.max[2] - parsed.min[2]).max(1e-4);
            let cx = (parsed.min[0] + parsed.max[0]) * 0.5;
            let cz = (parsed.min[2] + parsed.max[2]) * 0.5;
            let min_y = parsed.min[1];
            for tri in &parsed.triangles {
                let base = verts.len() as u32;
                for k in 0..3 {
                    let p = tri.positions[k];
                    let lx = ((p[0] - cx) / sx) * w;
                    let ly = ((p[1] - min_y) / sy) * h;
                    let lz = ((p[2] - cz) / sz) * d;
                    verts.push(crate::viewer3d::Vertex3D::new(
                        [lx, ly, lz],
                        tri.normals[k],
                        tri.color,
                        [0.65, 0.1, 0.0],
                    ));
                }
                idxs.extend_from_slice(&[base, base + 1, base + 2]);
            }
        }
    }

    let is_lokhall = matches!(
        m.builtin_id.as_deref(),
        Some("engine-shed") | Some("turntable-trainhall")
    );
    project_3d_mesh_to_top_view_2d(&verts, &idxs, &glass_idxs, 0.0, h, is_lokhall)
}

pub(crate) fn build_special_piece_top_view_mesh_2d(
    piece: &TrackPiece,
    entry: &CatalogEntry,
) -> CachedModelTopMesh2D {
    let mut local_p = piece.clone();
    local_p.transform = Transform {
        x: 0.0,
        y: 0.0,
        rotation: 0.0,
    };
    local_p.elevation = None;
    local_p.has_catenary = None;

    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    match entry.kind.as_str() {
        "turntable" => {
            crate::turntables_3d::push_turntable_3d(&mut verts, &mut idxs, &local_p, Some(entry), 0.0, 0.0);
        }
        "transfer-table" => {
            let empty_layout = Layout {
                name: String::new(),
                scale: String::new(),
                pieces: Vec::new(),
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
            crate::turntables_3d::push_transfer_table_3d(
                &mut verts,
                &mut idxs,
                &local_p,
                Some(entry),
                &empty_layout,
                0.0,
                None,
            );
        }
        _ => return CachedModelTopMesh2D::default(),
    }

    let min_y = verts.iter().map(|v| v.pos[1]).fold(0.0_f32, f32::min);
    let max_y = verts.iter().map(|v| v.pos[1]).fold(1.0_f32, f32::max);
    project_3d_mesh_to_top_view_2d(&verts, &idxs, &[], min_y, max_y, false)
}
