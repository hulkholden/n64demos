//! Four-act real-time 60 FPS 3D demoscene ("SOLARIS 64") synchronized to the live soundtrack.
//! Act 0: Starforge Monolith (crystal artifact, gyro rings, synthwave sun, neon grid)
//! Act 1: Hyperborean Temple (marble/gold colonnade, caustic wave water, orbiting light, aurora)
//! Act 2: Plasma Torus Knot (morphing iridescent parametric torus-knot & hexagonal warp tunnel)
//! Act 3: Cybernetic Horizon (procedural neon megacity flythrough & banking 3D starfighter)

use crate::gfx3d::{
    LightRig, draw_2d_gradient_disc, draw_sky_gradient, draw_text, make_clip_vert,
    submit_clip_quad, submit_clip_triangle,
};
use crate::hw;
use crate::math::{Mat4, TAU, Vec3, clampf, cosf, lerpf, sinf, smoothstep, wrapf};
use crate::rdp::{
    COMBINE_SHADE, COMBINE_TEX_PRIM, COMBINE_TEX_SHADE, MODE_FILL, MODE_HUD_TEX, MODE_OPA_NOZ,
    MODE_OPA_Z, MODE_XLU_NOZ, MODE_XLU_Z, RdpList, ScreenVert, fill_color_rgba16,
};
use crate::synth::AudioTelemetry;
use crate::textures::{
    TEX_CITY_WINDOW_PHYS, TEX_FONT_IA8_PHYS, TEX_NEON_GRID_PHYS, TEX_TECH_STRIPE_PHYS,
    TEX_TEMPLE_STONE_PHYS, TEX_WATER_CAUSTIC_PHYS,
};

/// Render the full 3D frame + HUD into `rdp` for the given frame counter and live audio telemetry.
pub fn render_frame(rdp: &mut RdpList, fb_phys: u32, frame: u32, audio: &AudioTelemetry) {
    let time = (frame as f32) * (1.0 / 60.0);
    let act = audio.act & 3;
    // Local time inside the 16-second (8-bar) act
    let bar_in_act = (audio.bar & 7) as f32;
    let act_t = bar_in_act * 2.0 + ((audio.step as f32) + audio.beat_phase * 4.0) * 0.125;

    let clear_col = match act {
        0 => fill_color_rgba16(8, 4, 24),
        1 => fill_color_rgba16(6, 16, 32),
        2 => fill_color_rgba16(10, 4, 28),
        _ => fill_color_rgba16(10, 6, 22),
    };
    rdp.begin_frame(fb_phys, clear_col);

    match act {
        0 => render_act0_starforge(rdp, time, act_t, audio),
        1 => render_act1_temple(rdp, time, act_t, audio),
        2 => render_act2_plasma_torus(rdp, time, act_t, audio),
        _ => render_act3_cyber_city(rdp, time, act_t, audio),
    }

    // Subtle beat-synchronized transition flash at Act entry
    if act_t < 0.45 && frame > 10 {
        let fade = 1.0 - (act_t / 0.45);
        let alpha = (fade * fade * 175.0).clamp(0.0, 200.0);
        rdp.sync_pipe();
        rdp.set_other_modes(MODE_XLU_NOZ);
        rdp.set_combine(COMBINE_SHADE);
        draw_fullscreen_tint(rdp, [220.0, 240.0, 255.0], alpha);
    }

    render_hud(rdp, act, act_t, audio);

    rdp.sync_pipe();
    rdp.sync_full();
}

// ============================================================================
// ACT 0: STARFORGE MONOLITH
// ============================================================================
fn render_act0_starforge(rdp: &mut RdpList, time: f32, act_t: f32, audio: &AudioTelemetry) {
    // 1. Cosmic gradient sky + retro synthwave horizon sun + twinkling stars
    rdp.set_other_modes(MODE_OPA_NOZ);
    rdp.set_combine(COMBINE_SHADE);

    let pulse = audio.kick;
    draw_sky_gradient(
        rdp,
        [8.0, 6.0, 34.0],
        [108.0 + pulse * 35.0, 26.0 + pulse * 14.0, 96.0 + pulse * 25.0],
        [14.0, 8.0, 38.0],
        126.0,
    );

    // Synthwave horizon sun with glowing aura
    let sun_cx = 160.0 + sinf(time * 0.35) * 14.0;
    let sun_cy = 104.0;
    let sun_r = 40.0 + pulse * 3.5;

    rdp.sync_pipe();
    rdp.set_other_modes(MODE_XLU_NOZ);
    draw_2d_gradient_disc(rdp, sun_cx, sun_cy, sun_r * 1.45, [255.0, 90.0, 175.0], [180.0, 35.0, 140.0], 55.0, 14);

    rdp.sync_pipe();
    rdp.set_other_modes(MODE_OPA_NOZ);
    draw_2d_gradient_disc(rdp, sun_cx, sun_cy, sun_r, [255.0, 232.0, 96.0], [255.0, 48.0, 132.0], 255.0, 16);

    // Classic synthwave horizontal cutout bands across lower half of sun
    let cutout_col = [52.0 + pulse * 16.0, 16.0, 66.0];
    for i in 0..4usize {
        let y0 = sun_cy + 8.0 + (i as f32) * 8.5;
        let h = 1.6 + (i as f32) * 0.9;
        draw_2d_rect_shade(rdp, sun_cx - sun_r - 2.0, y0, sun_cx + sun_r + 2.0, y0 + h, cutout_col, 255.0);
    }

    // Parallax twinkling stars in upper sky
    for i in 0..22usize {
        let fi = i as f32;
        let sx = ((i * 73 + 19) % 304) as f32 + 8.0 + sinf(time * 0.15 + fi) * 3.0;
        let sy = ((i * 37 + 11) % 88) as f32 + 20.0;
        let tw = 0.5 + 0.5 * sinf(time * (2.5 + (i & 3) as f32) + fi * 1.7);
        let br = 120.0 + tw * 135.0;
        let sz = 0.9 + tw * 0.9;
        draw_2d_diamond(rdp, sx, sy, sz, [br, br * 0.95, 255.0]);
    }

    // 2. Camera & Perspective
    let cam_orbit = time * 0.38;
    let cam_dist = 9.0 - smoothstep(0.0, 3.0, act_t) * 1.0;
    let cam_pos = Vec3::new(sinf(cam_orbit) * cam_dist, 2.75 + sinf(time * 0.7) * 0.3, cosf(cam_orbit) * cam_dist);
    let target = Vec3::new(0.0, 1.15, 0.0);
    let view = Mat4::look_at(cam_pos, target, Vec3::new(0.0, 1.0, 0.0));
    let proj = Mat4::perspective(0.92, 320.0 / 240.0, 0.3, 90.0);
    let vp = proj.mul(&view);

    let rig = LightRig {
        key_dir: Vec3::new(0.45, 0.72, 0.52).normalize(),
        key_col: [1.15, 0.95, 0.85],
        fill_dir: Vec3::new(-0.6, 0.2, -0.75).normalize(),
        fill_col: [0.35, 0.75, 1.15],
        ambient: [0.18, 0.14, 0.28],
        point_pos: Vec3::new(sinf(time * 2.1) * 3.2, 1.8, cosf(time * 2.1) * 3.2),
        point_col: [1.0, 0.25, 0.85],
        point_strength: 5.0 + pulse * 5.0,
        fog_col: [0.36, 0.10, 0.34],
        fog_near: 10.0,
        fog_inv_range: 1.0 / 22.0,
        cam_pos,
    };

    // 3. Perspective-textured scrolling synthwave neon grid floor
    rdp.load_rgba16_texture(TEX_NEON_GRID_PHYS, 32, 32, 5, 5, 0, 0);
    rdp.set_other_modes(MODE_OPA_Z);
    rdp.set_combine(COMBINE_TEX_SHADE);

    let grid_scroll = wrapf(time * 3.2, 3.6);
    let floor_y = -1.35;
    let cells_x = 5i32;
    let cells_z = 5i32;
    let cell_sz = 3.6f32;

    for iz in -cells_z..cells_z {
        for ix in -cells_x..cells_x {
            let x0 = (ix as f32) * cell_sz;
            let x1 = x0 + cell_sz;
            let z0 = (iz as f32) * cell_sz + grid_scroll;
            let z1 = z0 + cell_sz;

            // Compute distance-faded shade color at each corner
            let corner_col = |x: f32, z: f32| -> [f32; 3] {
                let d = crate::math::sqrtf(x * x + z * z);
                let f = clampf((d - 6.0) * (1.0 / 16.0), 0.0, 1.0);
                let glow = 0.85 + pulse * 0.25;
                let r = lerpf(0.85 * glow, 0.30, f);
                let g = lerpf(0.95 * glow, 0.08, f);
                let b = lerpf(1.00 * glow, 0.32, f);
                [clampf(r * 255.0, 0.0, 255.0), clampf(g * 255.0, 0.0, 255.0), clampf(b * 255.0, 0.0, 255.0)]
            };

            let v0 = make_clip_vert(&vp, Vec3::new(x0, floor_y, z0), 0.0, 0.0, corner_col(x0, z0), 255.0);
            let v1 = make_clip_vert(&vp, Vec3::new(x0, floor_y, z1), 0.0, 32.0, corner_col(x0, z1), 255.0);
            let v2 = make_clip_vert(&vp, Vec3::new(x1, floor_y, z1), 32.0, 32.0, corner_col(x1, z1), 255.0);
            let v3 = make_clip_vert(&vp, Vec3::new(x1, floor_y, z0), 32.0, 0.0, corner_col(x1, z0), 255.0);
            submit_clip_quad(rdp, v0, v1, v2, v3, true, true, 0, true);
        }
    }

    // 4. Centerpiece: Faceted Crystal Octahedron + 3 Gyroscopic Rings + Orbiting Shards
    rdp.sync_pipe();
    rdp.set_combine(COMBINE_SHADE);

    let center = Vec3::new(0.0, 1.35 + sinf(time * 2.0) * 0.22, 0.0);
    let core_scale = 1.05 + pulse * 0.22;
    let core_rot = Mat4::translate(center.x, center.y, center.z)
        .mul(&Mat4::rot_y(time * 1.15))
        .mul(&Mat4::rot_x(sinf(time * 0.8) * 0.35))
        .mul(&Mat4::scale(core_scale, core_scale * 1.45, core_scale));

    draw_crystal_octahedron(rdp, &vp, &core_rot, &rig, [0.35 + pulse * 0.4, 0.92, 1.0], 1.4);

    // Three counter-rotating gyroscopic 3D prism rings!
    let ring1_m = Mat4::translate(center.x, center.y, center.z)
        .mul(&Mat4::rot_y(time * 0.9))
        .mul(&Mat4::rot_x(time * 1.35));
    draw_gyro_ring(rdp, &vp, &ring1_m, &rig, 2.05, 0.16, 12, [1.0, 0.78, 0.26]);

    let ring2_m = Mat4::translate(center.x, center.y, center.z)
        .mul(&Mat4::rot_z(time * -1.1))
        .mul(&Mat4::rot_x(0.85 + time * 0.75));
    draw_gyro_ring(rdp, &vp, &ring2_m, &rig, 2.65, 0.14, 12, [0.22, 0.92, 1.0]);

    let ring3_m = Mat4::translate(center.x, center.y, center.z)
        .mul(&Mat4::rot_x(-0.65 + time * -0.6))
        .mul(&Mat4::rot_y(time * -1.25));
    draw_gyro_ring(rdp, &vp, &ring3_m, &rig, 3.25 + pulse * 0.12, 0.12, 12, [1.0, 0.30, 0.82]);

    // 6 Orbiting glowing diamond shards
    for i in 0..6usize {
        let ang = time * 1.4 + (i as f32) * (TAU / 6.0);
        let r = 4.1 + sinf(time * 2.0 + i as f32) * 0.35;
        let pos = Vec3::new(cosf(ang) * r, center.y + sinf(ang * 2.0) * 0.9, sinf(ang) * r);
        let sm = Mat4::translate(pos.x, pos.y, pos.z)
            .mul(&Mat4::rot_y(time * 3.0 + i as f32))
            .mul(&Mat4::scale(0.28, 0.55, 0.28));
        let col = if (i & 1) == 0 { [1.0, 0.85, 0.35] } else { [0.35, 1.0, 0.95] };
        draw_crystal_octahedron(rdp, &vp, &sm, &rig, col, 1.2);
    }
}

// ============================================================================
// ACT 1: HYPERBOREAN TEMPLE
// ============================================================================
fn render_act1_temple(rdp: &mut RdpList, time: f32, act_t: f32, audio: &AudioTelemetry) {
    // 1. Aurora twilight sky + glowing moon
    rdp.set_other_modes(MODE_OPA_NOZ);
    rdp.set_combine(COMBINE_SHADE);

    let pulse = audio.kick;
    draw_sky_gradient(
        rdp,
        [6.0, 18.0, 44.0],
        [24.0 + pulse * 14.0, 96.0 + audio.lead * 24.0, 128.0],
        [10.0, 26.0, 52.0],
        118.0,
    );

    // Moon with soft halo
    rdp.sync_pipe();
    rdp.set_other_modes(MODE_XLU_NOZ);
    draw_2d_gradient_disc(rdp, 160.0, 68.0, 34.0 + pulse * 2.5, [110.0, 235.0, 255.0], [45.0, 130.0, 195.0], 70.0, 14);
    rdp.sync_pipe();
    rdp.set_other_modes(MODE_OPA_NOZ);
    draw_2d_gradient_disc(rdp, 160.0, 68.0, 20.0, [245.0, 252.0, 255.0], [160.0, 225.0, 245.0], 255.0, 14);

    // Camera swooping gracefully down the flooded temple colonnade
    let cam_x = sinf(act_t * 0.55) * 1.85;
    let cam_y = 2.45 + sinf(act_t * 0.85) * 0.45;
    let cam_pos = Vec3::new(cam_x, cam_y, 7.5);
    let target = Vec3::new(sinf(act_t * 0.4) * 0.6, 1.5, -10.0);
    let view = Mat4::look_at(cam_pos, target, Vec3::new(0.0, 1.0, 0.0));
    let proj = Mat4::perspective(0.95, 320.0 / 240.0, 0.3, 85.0);
    let vp = proj.mul(&view);

    // Orbiting dynamic energy orb light source
    let orb_pos = Vec3::new(sinf(time * 1.9) * 3.0, 2.3 + cosf(time * 2.4) * 0.7, -3.5 + cosf(time * 1.3) * 3.5);
    let rig = LightRig {
        key_dir: Vec3::new(0.35, 0.85, 0.4).normalize(),
        key_col: [0.95, 0.90, 0.82],
        fill_dir: Vec3::new(-0.5, 0.25, 0.8).normalize(),
        fill_col: [0.22, 0.78, 0.95],
        ambient: [0.16, 0.22, 0.32],
        point_pos: orb_pos,
        point_col: [1.0, 0.72, 0.22],
        point_strength: 16.0 + pulse * 10.0,
        fog_col: [0.10, 0.36, 0.48],
        fog_near: 11.0,
        fog_inv_range: 1.0 / 26.0,
        cam_pos,
    };

    // 2. Temple Marble & Gold Colonnade Pillars (wrapping endlessly forward in Z)
    rdp.load_rgba16_texture(TEX_TEMPLE_STONE_PHYS, 32, 32, 5, 5, 0, 0);
    rdp.set_other_modes(MODE_OPA_Z);
    rdp.set_combine(COMBINE_TEX_SHADE);

    let scroll = wrapf(time * 4.5, 6.0);
    for i in 0..5usize {
        let z = -22.0 + (i as f32) * 6.0 + scroll;
        if z > 6.5 {
            continue;
        }
        for side in [-1.0f32, 1.0f32] {
            let px = side * 4.6;
            draw_textured_box(
                rdp,
                &vp,
                &rig,
                Vec3::new(px, 2.3, z),
                Vec3::new(0.75, 3.2, 0.75),
                [1.0, 0.98, 0.94],
                32.0,
                96.0,
                0,
            );
            // Golden capital atop pillar
            draw_textured_box(
                rdp,
                &vp,
                &rig,
                Vec3::new(px, 5.75, z),
                Vec3::new(1.05, 0.35, 1.05),
                [1.1, 0.92, 0.55],
                32.0,
                16.0,
                0,
            );
        }
    }

    // 3. Undulating 3D Crystal Water Plane with scrolling caustic texture
    rdp.load_rgba16_texture(TEX_WATER_CAUSTIC_PHYS, 32, 32, 5, 5, 0, 0);
    let w_scroll_v = wrapf(time * 18.0, 32.0);
    let w_scroll_u = sinf(time * 0.7) * 6.0;
    let water_z_steps = 5usize;
    let water_x_steps = 5usize;
    let mut wy = [[0.0f32; 6]; 6];
    for iz in 0..=water_z_steps {
        for ix in 0..=water_x_steps {
            let x = -11.0 + (ix as f32) * 4.4;
            let z = 6.0 - (iz as f32) * 5.8;
            wy[iz][ix] = -0.85 + sinf(x * 0.65 + time * 2.6) * 0.22 + cosf(z * 0.45 - time * 3.1) * 0.22;
        }
    }
    for iz in 0..water_z_steps {
        for ix in 0..water_x_steps {
            let x0 = -11.0 + (ix as f32) * 4.4;
            let x1 = x0 + 4.4;
            let z0 = 6.0 - (iz as f32) * 5.8;
            let z1 = z0 - 5.8;

            let p0 = Vec3::new(x0, wy[iz][ix], z0);
            let p1 = Vec3::new(x1, wy[iz][ix + 1], z0);
            let p2 = Vec3::new(x1, wy[iz + 1][ix + 1], z1);
            let p3 = Vec3::new(x0, wy[iz + 1][ix], z1);
            let n = p1.sub(p0).cross(p2.sub(p0)).normalize();

            let c0 = rig.shade(p0, n, [0.45, 0.92, 1.0], 0.9);
            let c1 = rig.shade(p1, n, [0.45, 0.92, 1.0], 0.9);
            let c2 = rig.shade(p2, n, [0.45, 0.92, 1.0], 0.9);
            let c3 = rig.shade(p3, n, [0.45, 0.92, 1.0], 0.9);

            let u0 = w_scroll_u;
            let u1 = w_scroll_u + 32.0;
            let v0_t = w_scroll_v;
            let v1_t = w_scroll_v + 32.0;

            let v0 = make_clip_vert(&vp, p0, u0, v0_t, c0, 255.0);
            let v1 = make_clip_vert(&vp, p1, u1, v0_t, c1, 255.0);
            let v2 = make_clip_vert(&vp, p2, u1, v1_t, c2, 255.0);
            let v3 = make_clip_vert(&vp, p3, u0, v1_t, c3, 255.0);
            submit_clip_quad(rdp, v0, v1, v2, v3, true, true, 0, false);
        }
    }

    // 4. Floating Golden Temple Relic + Glowing Orbiting Light Orb
    rdp.sync_pipe();
    rdp.set_combine(COMBINE_SHADE);

    let relic_m = Mat4::translate(0.0, 2.5 + sinf(time * 1.8) * 0.35, -7.5)
        .mul(&Mat4::rot_y(time * 0.85))
        .mul(&Mat4::scale(1.3 + pulse * 0.2, 1.9 + pulse * 0.25, 1.3 + pulse * 0.2));
    draw_crystal_octahedron(rdp, &vp, &relic_m, &rig, [1.0, 0.82, 0.30], 1.5);

    let orb_m = Mat4::translate(orb_pos.x, orb_pos.y, orb_pos.z)
        .mul(&Mat4::rot_y(time * 4.0))
        .mul(&Mat4::scale(0.36 + pulse * 0.12, 0.36 + pulse * 0.12, 0.36 + pulse * 0.12));
    draw_crystal_octahedron(rdp, &vp, &orb_m, &rig, [1.6, 1.3, 0.6], 0.5);

    // 5. Sweeping Translucent Aurora Ribbons overhead (Hardware RDP Alpha Blend!)
    rdp.sync_pipe();
    rdp.set_other_modes(MODE_XLU_Z);
    for r_idx in 0..2usize {
        let base_x = if r_idx == 0 { -2.2 } else { 2.2 };
        let col_a = if r_idx == 0 { [50.0, 255.0, 210.0] } else { [150.0, 110.0, 255.0] };
        let col_b = if r_idx == 0 { [80.0, 175.0, 255.0] } else { [255.0, 90.0, 200.0] };
        let segs = 10usize;
        for s in 0..segs {
            let t0 = s as f32 * 0.35;
            let t1 = (s + 1) as f32 * 0.35;
            let z0 = -1.0 - (s as f32) * 2.2;
            let z1 = z0 - 2.2;
            let x0 = base_x + sinf(time * 1.4 + t0) * 1.8;
            let x1 = base_x + sinf(time * 1.4 + t1) * 1.8;
            let y0 = 4.6 + cosf(time * 1.1 + t0) * 0.65;
            let y1 = 4.6 + cosf(time * 1.1 + t1) * 0.65;

            let v0 = make_clip_vert(&vp, Vec3::new(x0, y0, z0), 0.0, 0.0, col_a, 105.0);
            let v1 = make_clip_vert(&vp, Vec3::new(x1, y1, z1), 0.0, 0.0, col_a, 105.0);
            let v2 = make_clip_vert(&vp, Vec3::new(x1, y1 + 1.4, z1), 0.0, 0.0, col_b, 20.0);
            let v3 = make_clip_vert(&vp, Vec3::new(x0, y0 + 1.4, z0), 0.0, 0.0, col_b, 20.0);
            submit_clip_quad(rdp, v0, v1, v2, v3, false, true, 0, false);
        }
    }
}

// ============================================================================
// ACT 2: PLASMA TORUS KNOT & WARP TUNNEL
// ============================================================================
fn render_act2_plasma_torus(rdp: &mut RdpList, time: f32, act_t: f32, audio: &AudioTelemetry) {
    let pulse = audio.kick;

    // 1. Deep hyper-space gradient backdrop
    rdp.set_other_modes(MODE_OPA_NOZ);
    rdp.set_combine(COMBINE_SHADE);
    draw_sky_gradient(
        rdp,
        [14.0, 4.0, 38.0],
        [46.0 + pulse * 30.0, 12.0 + audio.snare * 22.0, 82.0 + pulse * 24.0],
        [10.0, 6.0, 34.0],
        120.0,
    );

    let cam_pos = Vec3::new(sinf(time * 0.6) * 0.85, cosf(time * 0.45) * 0.65, 6.2);
    let view = Mat4::look_at(cam_pos, Vec3::new(0.0, 0.0, -4.0), Vec3::new(sinf(time * 0.5) * 0.2, 1.0, 0.0));
    let proj = Mat4::perspective(1.0, 320.0 / 240.0, 0.3, 70.0);
    let vp = proj.mul(&view);

    let rig = LightRig {
        key_dir: Vec3::new(0.6, 0.7, 0.5).normalize(),
        key_col: [1.15, 1.05, 1.0],
        fill_dir: Vec3::new(-0.7, -0.4, 0.5).normalize(),
        fill_col: [0.35, 0.85, 1.2],
        ambient: [0.20, 0.14, 0.30],
        point_pos: Vec3::new(cosf(time * 2.5) * 3.5, sinf(time * 2.0) * 2.5, 2.5),
        point_col: [1.0, 0.30, 0.90],
        point_strength: 10.0 + pulse * 8.0,
        fog_col: [0.16, 0.05, 0.30],
        fog_near: 12.0,
        fog_inv_range: 1.0 / 24.0,
        cam_pos,
    };

    // 2. Hero Centerpiece: Morphing Parametric 3D Torus / Star-Knot (textured + iridescent Gouraud!)
    rdp.load_rgba16_texture(TEX_TECH_STRIPE_PHYS, 32, 32, 5, 5, 0, 0);
    rdp.set_other_modes(MODE_OPA_Z);
    rdp.set_combine(COMBINE_TEX_SHADE);

    let model = Mat4::rot_y(time * 0.95)
        .mul(&Mat4::rot_x(time * 0.72))
        .mul(&Mat4::rot_z(sinf(time * 0.5) * 0.45));

    // Smooth morph factor cycling between sleek torus, 3-lobe star-knot, and fluted hyper-torus
    let morph = 0.5 - 0.5 * cosf(act_t * 0.55);
    let major_r = 1.85 + pulse * 0.14;
    let minor_r_base = 0.62 + audio.bass * 0.08;

    const NU: usize = 18;
    const NV: usize = 10;
    let mut pos_grid = [[Vec3::default(); NV]; NU];
    let mut norm_grid = [[Vec3::default(); NV]; NU];
    let mut col_grid = [[[0.0f32; 3]; NV]; NU];

    for iu in 0..NU {
        let u = (iu as f32) * (TAU / NU as f32);
        let cu = cosf(u);
        let su = sinf(u);
        // Subtle 3D trefoil wobble on major ring as morph increases
        let wobble_r = major_r + morph * 0.32 * cosf(3.0 * u + time * 1.6);
        let wobble_z = morph * 0.45 * sinf(3.0 * u + time * 1.6);

        for iv in 0..NV {
            let v = (iv as f32) * (TAU / NV as f32);
            let cv = cosf(v);
            let sv = sinf(v);
            // Fluted star cross-section modulation
            let r_tube = minor_r_base * (1.0 + morph * 0.34 * cosf(3.0 * v + 2.0 * u));

            let local_p = Vec3::new(
                (wobble_r + r_tube * cv) * cu,
                (wobble_r + r_tube * cv) * su,
                r_tube * sv + wobble_z,
            );
            let local_n = Vec3::new(cv * cu, cv * su, sv).normalize();

            let wp = model.transform_vec3(local_p);
            let wn = model.transform_dir(local_n).normalize();
            pos_grid[iu][iv] = wp;
            norm_grid[iu][iv] = wn;

            // Iridescent plasma rainbow albedo shifting smoothly across surface & time!
            let hue = u * 1.0 + v * 0.5 + time * 1.4;
            let albedo = [
                0.65 + 0.35 * sinf(hue),
                0.60 + 0.40 * sinf(hue + 2.09),
                0.70 + 0.30 * sinf(hue + 4.18),
            ];
            col_grid[iu][iv] = rig.shade(wp, wn, albedo, 1.35);
        }
    }

    for iu in 0..NU {
        let iu1 = (iu + 1) % NU;
        let u0 = (iu as f32) * 8.0;
        let u1 = u0 + 8.0;
        for iv in 0..NV {
            let iv1 = (iv + 1) % NV;
            let v0_t = (iv as f32) * 8.0;
            let v1_t = v0_t + 8.0;

            let a = make_clip_vert(&vp, pos_grid[iu][iv], u0, v0_t, col_grid[iu][iv], 255.0);
            let b = make_clip_vert(&vp, pos_grid[iu1][iv], u1, v0_t, col_grid[iu1][iv], 255.0);
            let c = make_clip_vert(&vp, pos_grid[iu1][iv1], u1, v1_t, col_grid[iu1][iv1], 255.0);
            let d = make_clip_vert(&vp, pos_grid[iu][iv1], u0, v1_t, col_grid[iu][iv1], 255.0);
            submit_clip_quad(rdp, a, b, c, d, true, true, 0, true);
        }
    }

    // 3. Flying 3D Hexagonal Warp Tunnel Rings rushing past camera (Translucent!)
    rdp.sync_pipe();
    rdp.set_other_modes(MODE_XLU_Z);
    rdp.set_combine(COMBINE_SHADE);

    let ring_spacing = 4.2f32;
    let z_scroll = wrapf(time * 9.5, ring_spacing);
    for r_i in 0..7usize {
        let z = -23.0 + (r_i as f32) * ring_spacing + z_scroll;
        if z > 5.0 {
            continue;
        }
        let twist = time * 0.8 + z * 0.12;
        let rad = 5.4 + sinf(z * 0.3 + time * 2.0) * 0.4 + pulse * 0.25;
        let rad_in = rad - 0.65;
        let depth_fade = clampf((z + 25.0) * (1.0 / 22.0), 0.18, 1.0);
        let col = if (r_i & 1) == 0 {
            [60.0 * depth_fade, 240.0 * depth_fade, 255.0 * depth_fade]
        } else {
            [255.0 * depth_fade, 75.0 * depth_fade, 220.0 * depth_fade]
        };
        let alpha = (145.0 + pulse * 65.0) * depth_fade;

        const SIDES: usize = 6;
        for s in 0..SIDES {
            let a0 = twist + (s as f32) * (TAU / SIDES as f32);
            let a1 = twist + ((s + 1) as f32) * (TAU / SIDES as f32);
            let (c0, s0) = (cosf(a0), sinf(a0));
            let (c1, s1) = (cosf(a1), sinf(a1));

            let p0 = Vec3::new(c0 * rad_in, s0 * rad_in, z);
            let p1 = Vec3::new(c1 * rad_in, s1 * rad_in, z);
            let p2 = Vec3::new(c1 * rad, s1 * rad, z - 0.45);
            let p3 = Vec3::new(c0 * rad, s0 * rad, z - 0.45);

            let v0 = make_clip_vert(&vp, p0, 0.0, 0.0, col, alpha);
            let v1 = make_clip_vert(&vp, p1, 0.0, 0.0, col, alpha);
            let v2 = make_clip_vert(&vp, p2, 0.0, 0.0, col, alpha * 0.35);
            let v3 = make_clip_vert(&vp, p3, 0.0, 0.0, col, alpha * 0.35);
            submit_clip_quad(rdp, v0, v1, v2, v3, false, true, 0, false);
        }
    }
}

// ============================================================================
// ACT 3: CYBERNETIC HORIZON (Megacity Flythrough + 3D Banking Starfighter)
// ============================================================================
fn render_act3_cyber_city(rdp: &mut RdpList, time: f32, act_t: f32, audio: &AudioTelemetry) {
    let pulse = audio.kick;

    // 1. Cyber-crimson sunset night skyline + moon + stars
    rdp.set_other_modes(MODE_OPA_NOZ);
    rdp.set_combine(COMBINE_SHADE);
    draw_sky_gradient(
        rdp,
        [10.0, 8.0, 32.0],
        [135.0 + pulse * 30.0, 32.0 + audio.snare * 18.0, 86.0],
        [18.0, 10.0, 36.0],
        122.0,
    );

    // Distant glowing cyber moon
    draw_2d_gradient_disc(rdp, 160.0, 96.0, 26.0 + pulse * 2.0, [255.0, 195.0, 120.0], [255.0, 55.0, 130.0], 255.0, 14);

    for i in 0..16usize {
        let sx = ((i * 89 + 13) % 304) as f32 + 8.0;
        let sy = ((i * 29 + 7) % 72) as f32 + 20.0;
        let tw = 0.55 + 0.45 * sinf(time * 3.0 + i as f32 * 2.1);
        draw_2d_diamond(rdp, sx, sy, 1.1, [200.0 * tw, 225.0 * tw, 255.0]);
    }

    // Dynamic banking flythrough camera following our 3D Starfighter!
    let sway = sinf(act_t * 0.75) * 1.3;
    let roll = -cosf(act_t * 0.75) * 0.12;
    let cam_pos = Vec3::new(sway * 0.65, 4.35 + sinf(act_t * 1.1) * 0.3, 8.2);
    let target = Vec3::new(sway * 1.15, 2.1, -10.0);
    let up = Vec3::new(sinf(roll), cosf(roll), 0.0);
    let view = Mat4::look_at(cam_pos, target, up);
    let proj = Mat4::perspective(0.96, 320.0 / 240.0, 0.3, 95.0);
    let vp = proj.mul(&view);

    let rig = LightRig {
        key_dir: Vec3::new(0.4, 0.8, 0.45).normalize(),
        key_col: [1.05, 0.85, 0.90],
        fill_dir: Vec3::new(-0.5, 0.3, 0.8).normalize(),
        fill_col: [0.25, 0.85, 1.15],
        ambient: [0.22, 0.16, 0.30],
        point_pos: Vec3::new(sway * 1.4, 2.4, 0.8),
        point_col: [0.25, 0.95, 1.0],
        point_strength: 12.0 + pulse * 8.0,
        fog_col: [0.44, 0.12, 0.32],
        fog_near: 16.0,
        fog_inv_range: 1.0 / 28.0,
        cam_pos,
    };

    // 2. Rushing Neon Canyon Highway Floor (TEX_NEON_GRID)
    rdp.load_rgba16_texture(TEX_NEON_GRID_PHYS, 32, 32, 5, 5, 0, 0);
    rdp.set_other_modes(MODE_OPA_Z);
    rdp.set_combine(COMBINE_TEX_SHADE);

    let hwy_scroll = wrapf(time * 14.0, 6.0);
    for iz in 0..6usize {
        let z0 = 8.0 - (iz as f32) * 6.0 + hwy_scroll;
        let z1 = z0 - 6.0;
        let f0 = clampf((8.0 - z0) * (1.0 / 34.0), 0.0, 1.0);
        let f1 = clampf((8.0 - z1) * (1.0 / 34.0), 0.0, 1.0);
        let c0 = [lerpf(210.0, 110.0, f0), lerpf(235.0, 35.0, f0), lerpf(255.0, 95.0, f0)];
        let c1 = [lerpf(210.0, 110.0, f1), lerpf(235.0, 35.0, f1), lerpf(255.0, 95.0, f1)];
        let v0 = make_clip_vert(&vp, Vec3::new(-4.5, 0.0, z0), 0.0, 0.0, c0, 255.0);
        let v1 = make_clip_vert(&vp, Vec3::new(4.5, 0.0, z0), 64.0, 0.0, c0, 255.0);
        let v2 = make_clip_vert(&vp, Vec3::new(4.5, 0.0, z1), 64.0, 32.0, c1, 255.0);
        let v3 = make_clip_vert(&vp, Vec3::new(-4.5, 0.0, z1), 0.0, 32.0, c1, 255.0);
        submit_clip_quad(rdp, v0, v1, v2, v3, true, true, 0, false);
    }

    // 3. Procedural 3D Cyberpunk Megacity Skyscrapers (TEX_CITY_WINDOW)
    rdp.load_rgba16_texture(TEX_CITY_WINDOW_PHYS, 32, 32, 5, 5, 0, 0);
    let bldg_spacing = 5.5f32;
    let total_span = bldg_spacing * 7.0;
    let city_travel = time * 14.0;

    for row in 0..7usize {
        let raw_z = wrapf((row as f32) * bldg_spacing + city_travel, total_span);
        let z = -30.5 + raw_z;
        if z > 7.5 {
            continue;
        }
        // Stable deterministic building index as buildings cycle past
        let cycle = ((city_travel + (row as f32) * bldg_spacing) / total_span) as usize;
        for s_idx in 0..2usize {
            let side = if s_idx == 0 { -1.0f32 } else { 1.0f32 };
            let seed = (row * 17 + cycle * 31 + s_idx * 13) & 31;
            let h = 4.2 + ((seed % 7) as f32) * 1.45 + (if (seed & 3) == 0 { pulse * 0.4 } else { 0.0 });
            let w = 1.65 + ((seed % 3) as f32) * 0.35;
            let x = side * (6.2 + ((seed >> 2) % 3) as f32 * 0.65);

            // Only emit visible canyon-facing wall + front wall + roof!
            draw_skyscraper(rdp, &vp, &rig, x, z, w, h, side, 0);
        }
    }

    // 4. Hero 3D Twin-Wing Starfighter flying gracefully ahead of the camera!
    rdp.sync_pipe();
    rdp.set_combine(COMBINE_SHADE);

    let ship_pos = Vec3::new(sway * 1.25, 2.55 + sinf(act_t * 2.1) * 0.25, 2.2);
    let ship_bank = -cosf(act_t * 0.75) * 0.38;
    let ship_pitch = -0.10 + cosf(act_t * 2.1) * 0.10;
    let ship_m = Mat4::translate(ship_pos.x, ship_pos.y, ship_pos.z)
        .mul(&Mat4::rot_z(ship_bank))
        .mul(&Mat4::rot_x(ship_pitch));
    draw_starfighter(rdp, &vp, &ship_m, &rig, pulse);

    // 5. Translucent Engine Exhaust Plumes + Sweeping City Searchlights
    rdp.sync_pipe();
    rdp.set_other_modes(MODE_XLU_Z);
    draw_starfighter_plume(rdp, &vp, &ship_m, pulse);

    // 2 sweeping translucent searchlight beams in the distant skyline
    for b in 0..2usize {
        let bx = if b == 0 { -9.0 } else { 9.0 };
        let tilt = sinf(time * (0.9 + b as f32 * 0.4) + b as f32 * 2.0) * 6.5;
        let col = if b == 0 { [80.0, 235.0, 255.0] } else { [255.0, 90.0, 210.0] };
        let v0 = make_clip_vert(&vp, Vec3::new(bx - 0.5, 0.0, -24.0), 0.0, 0.0, col, 95.0);
        let v1 = make_clip_vert(&vp, Vec3::new(bx + 0.5, 0.0, -24.0), 0.0, 0.0, col, 95.0);
        let v2 = make_clip_vert(&vp, Vec3::new(bx + tilt + 2.4, 22.0, -24.0), 0.0, 0.0, col, 0.0);
        let v3 = make_clip_vert(&vp, Vec3::new(bx + tilt - 2.4, 22.0, -24.0), 0.0, 0.0, col, 0.0);
        submit_clip_quad(rdp, v0, v1, v2, v3, false, true, 0, false);
    }
}

// ============================================================================
// 3D PROCEDURAL GEOMETRY HELPERS
// ============================================================================

/// Draw a faceted 3D double-pyramid crystal octahedron (16 triangles with sharp facet specular).
fn draw_crystal_octahedron(
    rdp: &mut RdpList,
    vp: &Mat4,
    model: &Mat4,
    rig: &LightRig,
    albedo: [f32; 3],
    spec: f32,
) {
    let top = model.transform_vec3(Vec3::new(0.0, 1.0, 0.0));
    let bot = model.transform_vec3(Vec3::new(0.0, -1.0, 0.0));
    let eq = [
        model.transform_vec3(Vec3::new(1.0, 0.0, 0.0)),
        model.transform_vec3(Vec3::new(0.0, 0.0, -1.0)),
        model.transform_vec3(Vec3::new(-1.0, 0.0, 0.0)),
        model.transform_vec3(Vec3::new(0.0, 0.0, 1.0)),
    ];

    for i in 0..4usize {
        let j = (i + 1) & 3;
        // Upper facet (CCW outward: eq[i], eq[j], top)
        let n_up = eq[j].sub(eq[i]).cross(top.sub(eq[i])).normalize();
        let c0 = rig.shade(eq[i], n_up, albedo, spec);
        let c1 = rig.shade(eq[j], n_up, albedo, spec);
        let ct = rig.shade(top, n_up, [albedo[0] * 1.2, albedo[1] * 1.2, albedo[2] * 1.2], spec);
        submit_clip_triangle(
            rdp,
            make_clip_vert(vp, eq[i], 0.0, 0.0, c0, 255.0),
            make_clip_vert(vp, eq[j], 0.0, 0.0, c1, 255.0),
            make_clip_vert(vp, top, 0.0, 0.0, ct, 255.0),
            false, true, 0, true,
        );

        // Lower facet (CCW outward: eq[j], eq[i], bot)
        let n_dn = eq[i].sub(eq[j]).cross(bot.sub(eq[j])).normalize();
        let d0 = rig.shade(eq[j], n_dn, albedo, spec);
        let d1 = rig.shade(eq[i], n_dn, albedo, spec);
        let db = rig.shade(bot, n_dn, [albedo[0] * 0.75, albedo[1] * 0.75, albedo[2] * 0.9], spec);
        submit_clip_triangle(
            rdp,
            make_clip_vert(vp, eq[j], 0.0, 0.0, d0, 255.0),
            make_clip_vert(vp, eq[i], 0.0, 0.0, d1, 255.0),
            make_clip_vert(vp, bot, 0.0, 0.0, db, 255.0),
            false, true, 0, true,
        );
    }
}

/// Draw a sleek 3D metallic gyroscopic ring (square-section torus, `segs` segments).
fn draw_gyro_ring(
    rdp: &mut RdpList,
    vp: &Mat4,
    model: &Mat4,
    rig: &LightRig,
    radius: f32,
    half_thick: f32,
    segs: usize,
    albedo: [f32; 3],
) {
    let step = TAU / (segs as f32);
    let r_out = radius + half_thick;
    let r_in = radius - half_thick;

    for i in 0..segs {
        let a0 = (i as f32) * step;
        let a1 = ((i + 1) as f32) * step;
        let (c0, s0) = (cosf(a0), sinf(a0));
        let (c1, s1) = (cosf(a1), sinf(a1));

        let ot0 = model.transform_vec3(Vec3::new(c0 * r_out, half_thick, s0 * r_out));
        let ot1 = model.transform_vec3(Vec3::new(c1 * r_out, half_thick, s1 * r_out));
        let ob0 = model.transform_vec3(Vec3::new(c0 * r_out, -half_thick, s0 * r_out));
        let ob1 = model.transform_vec3(Vec3::new(c1 * r_out, -half_thick, s1 * r_out));
        let it0 = model.transform_vec3(Vec3::new(c0 * r_in, half_thick, s0 * r_in));
        let it1 = model.transform_vec3(Vec3::new(c1 * r_in, half_thick, s1 * r_in));

        // Outer rim quad
        let n_out = model.transform_dir(Vec3::new((c0 + c1) * 0.5, 0.0, (s0 + s1) * 0.5)).normalize();
        let co0 = rig.shade(ot0, n_out, albedo, 1.1);
        let co1 = rig.shade(ot1, n_out, albedo, 1.1);
        submit_clip_quad(
            rdp,
            make_clip_vert(vp, ot0, 0.0, 0.0, co0, 255.0),
            make_clip_vert(vp, ob0, 0.0, 0.0, co0, 255.0),
            make_clip_vert(vp, ob1, 0.0, 0.0, co1, 255.0),
            make_clip_vert(vp, ot1, 0.0, 0.0, co1, 255.0),
            false, true, 0, false,
        );

        // Top face quad
        let n_top = model.transform_dir(Vec3::new(0.0, 1.0, 0.0)).normalize();
        let ct0 = rig.shade(ot0, n_top, [albedo[0] * 1.1, albedo[1] * 1.1, albedo[2] * 1.1], 1.1);
        let ct1 = rig.shade(ot1, n_top, [albedo[0] * 1.1, albedo[1] * 1.1, albedo[2] * 1.1], 1.1);
        submit_clip_quad(
            rdp,
            make_clip_vert(vp, it0, 0.0, 0.0, ct0, 255.0),
            make_clip_vert(vp, ot0, 0.0, 0.0, ct0, 255.0),
            make_clip_vert(vp, ot1, 0.0, 0.0, ct1, 255.0),
            make_clip_vert(vp, it1, 0.0, 0.0, ct1, 255.0),
            false, true, 0, false,
        );
    }
}

/// Draw an axis-aligned textured box (used for temple pillars & capitals).
fn draw_textured_box(
    rdp: &mut RdpList,
    vp: &Mat4,
    rig: &LightRig,
    center: Vec3,
    half: Vec3,
    albedo: [f32; 3],
    u_max: f32,
    v_max: f32,
    tile: u32,
) {
    let x0 = center.x - half.x;
    let x1 = center.x + half.x;
    let y0 = center.y - half.y;
    let y1 = center.y + half.y;
    let z0 = center.z - half.z;
    let z1 = center.z + half.z;

    let emit_face = |rdp: &mut RdpList, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3| {
        let c0 = rig.shade(p0, n, albedo, 0.4);
        let c1 = rig.shade(p1, n, albedo, 0.4);
        let c2 = rig.shade(p2, n, albedo, 0.4);
        let c3 = rig.shade(p3, n, albedo, 0.4);
        submit_clip_quad(
            rdp,
            make_clip_vert(vp, p0, 0.0, v_max, c0, 255.0),
            make_clip_vert(vp, p1, u_max, v_max, c1, 255.0),
            make_clip_vert(vp, p2, u_max, 0.0, c2, 255.0),
            make_clip_vert(vp, p3, 0.0, 0.0, c3, 255.0),
            true, true, tile, true,
        );
    };

    // Front (+Z)
    emit_face(rdp, Vec3::new(x0, y0, z1), Vec3::new(x1, y0, z1), Vec3::new(x1, y1, z1), Vec3::new(x0, y1, z1), Vec3::new(0.0, 0.0, 1.0));
    // Inner canyon side facing X=0
    if center.x > 0.0 {
        emit_face(rdp, Vec3::new(x0, y0, z0), Vec3::new(x0, y0, z1), Vec3::new(x0, y1, z1), Vec3::new(x0, y1, z0), Vec3::new(-1.0, 0.0, 0.0));
    } else {
        emit_face(rdp, Vec3::new(x1, y0, z1), Vec3::new(x1, y0, z0), Vec3::new(x1, y1, z0), Vec3::new(x1, y1, z1), Vec3::new(1.0, 0.0, 0.0));
    }
    // Top (+Y)
    emit_face(rdp, Vec3::new(x0, y1, z1), Vec3::new(x1, y1, z1), Vec3::new(x1, y1, z0), Vec3::new(x0, y1, z0), Vec3::new(0.0, 1.0, 0.0));
}

/// Draw a cyberpunk skyscraper with lit window texture + glowing neon roof rim.
fn draw_skyscraper(
    rdp: &mut RdpList,
    vp: &Mat4,
    rig: &LightRig,
    cx: f32,
    cz: f32,
    hw: f32,
    height: f32,
    side: f32,
    tile: u32,
) {
    let x0 = cx - hw;
    let x1 = cx + hw;
    let z0 = cz - hw;
    let z1 = cz + hw;
    let v_tile = height * 8.0;
    let albedo = [1.0, 0.96, 1.05];

    let emit_wall = |rdp: &mut RdpList, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3| {
        let c0 = rig.shade(p0, n, albedo, 0.15);
        let c1 = rig.shade(p1, n, albedo, 0.15);
        let c2 = rig.shade(p2, n, albedo, 0.15);
        let c3 = rig.shade(p3, n, albedo, 0.15);
        submit_clip_quad(
            rdp,
            make_clip_vert(vp, p0, 0.0, v_tile, c0, 255.0),
            make_clip_vert(vp, p1, 32.0, v_tile, c1, 255.0),
            make_clip_vert(vp, p2, 32.0, 0.0, c2, 255.0),
            make_clip_vert(vp, p3, 0.0, 0.0, c3, 255.0),
            true, true, tile, true,
        );
    };

    // Front wall (+Z facing camera)
    emit_wall(rdp, Vec3::new(x0, 0.0, z1), Vec3::new(x1, 0.0, z1), Vec3::new(x1, height, z1), Vec3::new(x0, height, z1), Vec3::new(0.0, 0.0, 1.0));
    // Canyon-facing inner wall
    if side > 0.0 {
        emit_wall(rdp, Vec3::new(x0, 0.0, z0), Vec3::new(x0, 0.0, z1), Vec3::new(x0, height, z1), Vec3::new(x0, height, z0), Vec3::new(-1.0, 0.0, 0.0));
    } else {
        emit_wall(rdp, Vec3::new(x1, 0.0, z1), Vec3::new(x1, 0.0, z0), Vec3::new(x1, height, z0), Vec3::new(x1, height, z1), Vec3::new(1.0, 0.0, 0.0));
    }
    // Roof cap
    let rc = rig.shade(Vec3::new(cx, height, cz), Vec3::new(0.0, 1.0, 0.0), [0.35, 0.55, 0.85], 0.5);
    submit_clip_quad(
        rdp,
        make_clip_vert(vp, Vec3::new(x0, height, z1), 0.0, 0.0, rc, 255.0),
        make_clip_vert(vp, Vec3::new(x1, height, z1), 16.0, 0.0, rc, 255.0),
        make_clip_vert(vp, Vec3::new(x1, height, z0), 16.0, 16.0, rc, 255.0),
        make_clip_vert(vp, Vec3::new(x0, height, z0), 0.0, 16.0, rc, 255.0),
        true, true, tile, true,
    );
}

/// Draw a sleek 3D Arwing-inspired twin-wing cyber starfighter with volumetric wedged wings.
fn draw_starfighter(rdp: &mut RdpList, vp: &Mat4, model: &Mat4, rig: &LightRig, pulse: f32) {
    let pt = |x: f32, y: f32, z: f32| model.transform_vec3(Vec3::new(x, y, z));

    let nose = pt(0.0, 0.0, -2.05);
    let top_mid = pt(0.0, 0.34, -0.15);
    let tail_top = pt(0.0, 0.20, 0.90);
    let tail_bot = pt(0.0, -0.20, 0.85);
    let left_body_t = pt(-0.42, 0.10, 0.62);
    let right_body_t = pt(0.42, 0.10, 0.62);
    let left_body_b = pt(-0.42, -0.12, 0.62);
    let right_body_b = pt(0.42, -0.12, 0.62);
    let left_wing_lead = pt(-0.34, 0.02, -0.55);
    let right_wing_lead = pt(0.34, 0.02, -0.55);
    let left_wing_tip = pt(-1.95, -0.10, 0.95);
    let right_wing_tip = pt(1.95, -0.10, 0.95);
    let left_fin_tip = pt(-0.62, 0.72, 0.92);
    let right_fin_tip = pt(0.62, 0.72, 0.92);
    let canopy_front = pt(0.0, 0.20, -0.88);
    let canopy_top = pt(0.0, 0.46, -0.05);
    let canopy_l = pt(-0.22, 0.18, 0.22);
    let canopy_r = pt(0.22, 0.18, 0.22);

    let hull = [0.90, 0.94, 1.0];
    let wing_col = [0.18, 0.78, 1.0];
    let wing_rear = [0.12, 0.48, 0.85];
    let trim_col = [1.0, 0.26, 0.68];
    let canopy_col = [0.35, 1.15, 1.0 + pulse * 0.3];

    let tri = |rdp: &mut RdpList, a: Vec3, b: Vec3, c: Vec3, col: [f32; 3], spec: f32| {
        let n = b.sub(a).cross(c.sub(a)).normalize();
        let ca = rig.shade(a, n, col, spec);
        let cb = rig.shade(b, n, col, spec);
        let cc = rig.shade(c, n, col, spec);
        submit_clip_triangle(
            rdp,
            make_clip_vert(vp, a, 0.0, 0.0, ca, 255.0),
            make_clip_vert(vp, b, 0.0, 0.0, cb, 255.0),
            make_clip_vert(vp, c, 0.0, 0.0, cc, 255.0),
            false, true, 0, false,
        );
    };

    // Fuselage top, sides, and rear engine bulkhead
    tri(rdp, nose, left_body_t, top_mid, hull, 1.2);
    tri(rdp, nose, top_mid, right_body_t, hull, 1.2);
    tri(rdp, top_mid, left_body_t, tail_top, hull, 1.0);
    tri(rdp, top_mid, tail_top, right_body_t, hull, 1.0);
    tri(rdp, nose, left_body_b, left_body_t, [0.6, 0.68, 0.85], 0.8);
    tri(rdp, nose, right_body_t, right_body_b, [0.6, 0.68, 0.85], 0.8);
    tri(rdp, left_body_t, left_body_b, tail_bot, [0.32, 0.36, 0.52], 0.5);
    tri(rdp, left_body_t, tail_bot, tail_top, [0.38, 0.42, 0.58], 0.5);
    tri(rdp, right_body_t, tail_top, tail_bot, [0.38, 0.42, 0.58], 0.5);
    tri(rdp, right_body_t, tail_bot, right_body_b, [0.32, 0.36, 0.52], 0.5);

    // Volumetric wedged delta wings (top face + solid trailing bulkhead!)
    tri(rdp, left_wing_lead, left_wing_tip, left_body_t, wing_col, 1.3);
    tri(rdp, left_body_t, left_wing_tip, left_body_b, wing_rear, 0.8);
    tri(rdp, right_wing_lead, right_body_t, right_wing_tip, wing_col, 1.3);
    tri(rdp, right_body_t, right_body_b, right_wing_tip, wing_rear, 0.8);

    // Twin angled vertical tail stabilizers (hot magenta accent!)
    tri(rdp, pt(-0.34, 0.08, 0.05), left_fin_tip, left_body_t, trim_col, 1.2);
    tri(rdp, pt(0.34, 0.08, 0.05), right_body_t, right_fin_tip, trim_col, 1.2);

    // Glowing cyan cockpit canopy
    tri(rdp, canopy_front, canopy_l, canopy_top, canopy_col, 1.8);
    tri(rdp, canopy_front, canopy_top, canopy_r, canopy_col, 1.8);
    tri(rdp, canopy_top, canopy_l, canopy_r, canopy_col, 1.8);
}

/// Draw pulsing translucent twin plasma thruster plumes behind the starfighter.
fn draw_starfighter_plume(rdp: &mut RdpList, vp: &Mat4, model: &Mat4, pulse: f32) {
    let pt = |x: f32, y: f32, z: f32| model.transform_vec3(Vec3::new(x, y, z));
    let len = 1.65 + pulse * 1.15;
    let core = [255.0, 235.0, 120.0];
    let tail = [60.0, 215.0, 255.0];

    for side in [-0.22f32, 0.22f32] {
        let tip = pt(side, -0.02, 0.88 + len);
        let r = 0.16 + pulse * 0.07;
        let a = pt(side - r, 0.0, 0.86);
        let b = pt(side + r, 0.0, 0.86);
        let c = pt(side, r, 0.86);
        let d = pt(side, -r, 0.86);

        submit_clip_triangle(
            rdp,
            make_clip_vert(vp, a, 0.0, 0.0, core, 230.0),
            make_clip_vert(vp, b, 0.0, 0.0, core, 230.0),
            make_clip_vert(vp, tip, 0.0, 0.0, tail, 18.0),
            false, true, 0, false,
        );
        submit_clip_triangle(
            rdp,
            make_clip_vert(vp, c, 0.0, 0.0, core, 230.0),
            make_clip_vert(vp, d, 0.0, 0.0, core, 230.0),
            make_clip_vert(vp, tip, 0.0, 0.0, tail, 18.0),
            false, true, 0, false,
        );
    }
}

// ============================================================================
// 2D OVERLAY & DEMOSCENE HUD
// ============================================================================

fn draw_2d_rect_shade(rdp: &mut RdpList, x0: f32, y0: f32, x1: f32, y1: f32, col: [f32; 3], alpha: f32) {
    let sv = |x: f32, y: f32| ScreenVert {
        x, y, z: 0.0, inv_w: 1.0, u: 0.0, v: 0.0, r: col[0], g: col[1], b: col[2], a: alpha,
    };
    let a = sv(x0, y0);
    let b = sv(x1, y0);
    let c = sv(x1, y1);
    let d = sv(x0, y1);
    rdp.draw_triangle(&a, &b, &c, false, false, 0);
    rdp.draw_triangle(&a, &c, &d, false, false, 0);
}

fn draw_fullscreen_tint(rdp: &mut RdpList, col: [f32; 3], alpha: f32) {
    draw_2d_rect_shade(rdp, 0.0, 0.0, hw::SCREEN_W as f32, hw::SCREEN_H as f32, col, alpha);
}

fn draw_2d_diamond(rdp: &mut RdpList, cx: f32, cy: f32, r: f32, col: [f32; 3]) {
    let sv = |x: f32, y: f32| ScreenVert {
        x, y, z: 0.0, inv_w: 1.0, u: 0.0, v: 0.0, r: col[0], g: col[1], b: col[2], a: 255.0,
    };
    let t = sv(cx, cy - r);
    let b = sv(cx, cy + r);
    let l = sv(cx - r, cy);
    let ri = sv(cx + r, cy);
    rdp.draw_triangle(&t, &ri, &b, false, false, 0);
    rdp.draw_triangle(&t, &b, &l, false, false, 0);
}

/// Sleek cinema letterbox framing, live 8-band beat-reactive equalizer, and crisp bitmap HUD text.
fn render_hud(rdp: &mut RdpList, act: u32, act_t: f32, audio: &AudioTelemetry) {
    // 1. Cinema letterbox bars & beat-reactive neon accent rule (fast FillRectangle!)
    rdp.sync_pipe();
    rdp.set_other_modes(MODE_FILL);
    rdp.set_fill_color(fill_color_rgba16(6, 5, 16));
    rdp.fill_rect(0, 0, 319, 17);
    rdp.fill_rect(0, 222, 319, 239);

    // Thin pulsing accent divider lines
    let glow = (130.0 + audio.kick * 125.0) as u8;
    let line_col = match act {
        0 => fill_color_rgba16(glow, 80, 220),
        1 => fill_color_rgba16(60, glow, 235),
        2 => fill_color_rgba16(240, 75, glow),
        _ => fill_color_rgba16(255, glow, 90),
    };
    rdp.set_fill_color(line_col);
    rdp.fill_rect(0, 18, 319, 18);
    rdp.fill_rect(0, 221, 319, 221);

    // 2. Live 8-band audio equalizer in bottom-right letterbox
    for i in 0..8usize {
        let level = (audio.eq[i] * 13.0) as u32;
        let h = level.clamp(1, 13);
        let bx0 = 246 + (i as u32) * 8;
        let bx1 = bx0 + 5;
        let by1 = 236;
        let by0 = by1 - h;
        let col = if i < 2 {
            fill_color_rgba16(255, 70, 175) // Kick / Bass: hot magenta
        } else if i < 5 {
            fill_color_rgba16(65, 235, 255) // Pad / Snare / Arp: electric cyan
        } else {
            fill_color_rgba16(255, 215, 75) // Lead / Hat: solar gold
        };
        rdp.set_fill_color(col);
        rdp.fill_rect(bx0, by0, bx1, by1);
    }

    // 3. Crisp Bitmap Text via hardware RDP TextureRectangle (128x32 IA8 atlas in TMEM)
    rdp.load_ia8_texture(TEX_FONT_IA8_PHYS, 128, 32, 0, 1);
    rdp.set_other_modes(MODE_HUD_TEX);
    rdp.set_combine(COMBINE_TEX_PRIM);

    let title_alpha = (smoothstep(0.0, 1.0, act_t) * 255.0) as u8;
    let act_name: &[u8] = match act {
        0 => b"I: STARFORGE MONOLITH",
        1 => b"II: HYPERBOREAN TEMPLE",
        2 => b"III: PLASMA TORUS KNOT",
        _ => b"IV: CYBERNETIC HORIZON",
    };

    // Top-left brand title
    draw_text(rdp, 1, 10, 5, b"SOLARIS 64", 1, 255, 225, 110, 255);
    // Top-right current act title (fades in smoothly on each act)
    let act_x = 310 - (act_name.len() as u32) * 7;
    draw_text(rdp, 1, act_x, 5, act_name, 1, 120, 235, 255, title_alpha);
    // Bottom-left hardware demo tagline
    draw_text(rdp, 1, 10, 227, b"N64 HARDWARE RDP + AI 60FPS", 1, 175, 185, 220, 220);
}
