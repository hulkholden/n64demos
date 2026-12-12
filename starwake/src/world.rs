//! Perspective scenery. Work in turns and seconds from the audio clock.
use crate::{
    cos,
    rdp::{pt, List, Point},
    sin,
};

// Diamond-shaped basalt spires on the causeway, approaching in pairs. A
// narrower band of hot gold moves up each one on the downbeat.
fn spires(list: &mut List, t: f32, beat: f32) {
    let phase = t * 0.5;
    for i in (0..5).rev() {
        let depth = 1. + i as f32 - (phase - phase as i32 as f32);
        let scale = 1. / (depth + 0.26);
        for s in [-1., 1.] {
            let x = 160. + (127. * s + 36. * sin(t * 0.125)) * scale;
            if !(-45.0..365.).contains(&x) {
                continue;
            }
            let centre = pt(x, 141. - 38. * scale);
            let width = 21. * scale;
            let top = centre.offset(0., -103. * scale);
            let base = centre.offset(0., 63. * scale);
            let l = centre.offset(-width, 0.);
            let r = centre.offset(width, 0.);
            list.colour(0x241044ff);
            list.tri(l, r, top);
            list.colour(0x8c2660ff);
            list.tri(centre, if s < 0. { r } else { l }, top);
            list.colour(0x510d4aff);
            list.tri(l, r, base);
            list.colour(0xffbb62ff);
            list.tri(l, r, centre.offset(0., (6. + beat * 13.) * scale));
            list.tri(l, r, centre.offset(0., -5. * scale));
        }
    }
}

fn gates(list: &mut List, t: f32, beat: f32) {
    // Project three nested, counter-rotating apertures. Leave a gap at
    // every corner so that the direction of travel reads during the roll.
    for i in (0..3).rev() {
        let phase = t * 0.5;
        let d = i as f32 + 1. - (phase - phase as i32 as f32);
        let r = 109. / (d + 0.06);
        if r > 286. {
            continue;
        }
        let spin = if (phase as i32 + i) & 1 == 0 {
            0.031
        } else {
            -0.031
        };
        let centre = pt(
            160. + sin(t * 0.1875) * 0.11 * r,
            120. + cos(t * 0.1875) * 0.11 * r,
        );
        for j in 0..8 {
            let angle = j as f32 * 0.125 + spin * t;
            let v = |a: f32, scale: f32| centre.offset(r * scale * cos(a), r * scale * sin(a));
            let a = v(angle, 1.);
            let b = v(angle + 0.118, 1.);
            let k = 0.966 - beat * 0.027;
            let c = v(angle + 0.118, k);
            let e = v(angle, k);
            list.colour(if j & 1 == 0 { 0x3efbf8ff } else { 0xecafffff });
            list.quad(a, b, c, e);
            list.colour(if j & 1 == 0 { 0x1544b6ff } else { 0x893aafff });
            list.tri(c, e, v(angle + 0.066, 0.86));
            list.colour(0xffe49aff);
            list.tri(a, v(angle + 0.012, k), v(angle, 0.84));
        }
    }
}

fn shoal(list: &mut List, t: f32) {
    for i in 0..6 {
        let n = i as f32;
        let phase = t * 0.46 - n * 0.165;
        let s = 0.54 + 0.11 * n;
        let p = pt(
            48. + 50. * n + 33. * sin(t / 16. + 0.09 * n),
            50. + 14. * sin(phase * 0.5) + 7. * n,
        );
        let bend = s * 9. * sin(phase);
        let nose = p.offset(-3. * s, -5. * s);
        let spine = p.offset(4. * s, 4. * s);
        let tip = p.offset(14. * s, 11. * s + 3. * sin(phase - 0.3));
        for side in [-1., 1.] {
            let joint = p.offset(side * 8. * s, -1. * s - side * 3. * s + bend * 0.32);
            let end = p.offset(2. * s + side * 15. * s, 3. * s - side * 6. * s + bend);
            let aft = p.offset(side * 6. * s, 3. * s - side * 2. * s + bend * 0.26);
            list.colour(if side < 0. { 0x312975ff } else { 0x5447a8ff });
            list.quad(nose, joint, aft, spine);
            list.colour(0x332257ff);
            list.tri(joint, end, aft);
        }
        list.colour(0x392772ff);
        list.tri(p.offset(-1., 0.), p.offset(2., 0.), tip);
        list.colour(0xffdaaaff);
        list.tri(nose, p.offset(-1.5, 0.), p.offset(1.5, 0.));
    }
}

pub fn scenery(list: &mut List, act: u32, t: f32, beat: f32) {
    match act {
        1 => spires(list, t, beat),
        2 => gates(list, t, beat),
        3 => shoal(list, t),
        _ => {}
    }
}

pub fn motes(list: &mut List, act: u32, t: f32, beat: f32, marks: [Point; 3]) {
    for (i, p) in marks.iter().enumerate() {
        let radius = if i == 2 {
            12. + beat * 10.
        } else {
            13. + 6. * beat
        };
        list.light(*p, radius as i32, 0x99fffeff);
    }
    let speed = if act == 2 { 0.5 } else { 0.125 };
    for i in 0..42 {
        let n = i as f32;
        let f = t * speed + n * 0.385;
        let z = 1. - (f - f as i32 as f32);
        let r = 37. / (z + 0.035);
        let angle = n * 0.61803 + sin(t / 16.) * 0.053;
        let p = pt(160. + 1.62 * r * cos(angle), 124. + r * sin(angle));
        let size = (1. + r * 0.061 + beat * 1.75) as i32;
        let col = if i % 3 == 0 { 0x7ffcff00 } else { 0xffefba00 };
        list.light(p, size, col | ((1. - z * z) * 253.) as u32);
    }
}
