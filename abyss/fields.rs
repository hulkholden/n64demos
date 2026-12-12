//! Build the logarithmic coordinate table and scalar fields sampled by the ROM.
use std::f64::consts::TAU;
use std::fs::File;
use std::io::{BufWriter, Write};

fn file(name: &str) -> BufWriter<File> {
    BufWriter::new(File::create(format!("target/{name}.bin")).unwrap())
}

fn tables() {
    let mut map = file("map");
    for y in 0..240 {
        for x in 0..320 {
            let u = x as f64 - 159.5;
            let v = 119.5 - y as f64;
            let depth = (200.0 / u.hypot(v)).log2() * 128.0;
            let angle = v.atan2(u).rem_euclid(TAU) / TAU;
            let packed = ((depth.round().min(1023.) as u32) << 16) | (angle * 32768.0) as u32;
            map.write_all(&packed.to_be_bytes()).unwrap();
        }
    }
    let mut circle = file("circle");
    for i in 0..512 {
        let (s, c) = (TAU * i as f64 / 1024.0).sin_cos();
        for f in [c, s] {
            circle.write_all(&f.to_be_bytes()).unwrap();
        }
    }
}

// Newton's method for z³ = 1. The residual falls quadratically near each
// root, so interpolate in log-log space and offset each basin by 120°.
fn newton(mut a: f64, mut b: f64) -> f64 {
    for i in 0..128 {
        let r = a * a + b * b;
        let k = 1. / (3. * r * r);
        (a, b) = (
            2. / 3. * a + (a * a - b * b) * k,
            2. / 3. * b - (2. * a * b) * k,
        );
        let dx = a * (a * a - 3. * b * b) - 1.;
        let dy = b * (3. * a * a - b * b);
        let err = dx * dx + dy * dy;
        if err < 1e-5 {
            let n = i as f64 - (-err.max(1e-20).log2() / 16.).log2();
            let hue = if a > 0. {
                0.
            } else if b > 0. {
                2.1
            } else {
                4.2
            };
            return 110. + 85. * (n * 1.35 + hue).cos() + 45. * (n * 3. + hue).sin();
        }
    }
    0.
}

fn shade(scene: usize, x: f64, y: f64, pixel: f64) -> f64 {
    let (mut a, mut b, cx, cy) = match scene {
        0 => (0., 0., x - 0.743643887037151, y + 0.13182590420533),
        1 => (
            x - 0.49452008674849657,
            y - 0.19315849177873873,
            -0.70176,
            -0.3842,
        ),
        _ => return newton(x, y),
    };
    let (mut dx, mut dy) = (1., 0.);
    let mut stripe = 0.;
    let mut trap: f64 = 1.;
    for i in 1..=224 {
        let re = a * a - b * b;
        let im = 2. * a * b;

        // Derivative with respect to the sample point. In the parameter
        // plane c moves with the sample, while in the Julia plane it's fixed.
        (dx, dy) = (
            2. * (a * dx - b * dy) + if scene == 1 { 0. } else { 1. },
            2. * (b * dx + a * dy),
        );
        (a, b) = (re + cx, im + cy);
        let r2 = a * a + b * b;
        trap = trap.min(r2);
        let prev = stripe;
        stripe = 0.70 * stripe + 0.30 * (2. * a * b / (r2 + 1e-16));
        if r2 > 256. {
            let f = (r2.log2() / 8.).log2();
            let count = i as f64 - f;
            // The argument of z / z' gives a surface normal. Use the
            // distance estimate to darken details smaller than a texel.
            let nx = a * dx + b * dy;
            let ny = b * dx - a * dy;
            let light = (0.6 * ny - 0.8 * nx) / (nx * nx + ny * ny + 1e-32).sqrt();
            let wave = (count.sqrt() * 4. + 1.6 * (stripe + (prev - stripe) * f)).sin();
            let d = r2.ln() * (r2 / (dx * dx + dy * dy)).sqrt() / pixel;
            let edge = (d * 0.4).min(1.);
            let metal = 40. * light;
            return (12. + edge * (102. + 80. * wave + metal)).clamp(1., 255.);
        }
    }
    3. + 42. * trap.sqrt().min(1.)
}

fn main() {
    tables();
    let mut fields = file("fields");
    // Four samples per texel. Every 128 rows halve the radius.
    for (scene, radius) in [3.45, 2.8, 2.4].iter().enumerate() {
        for j in 0..2944 {
            let mut row = [0u8; 1024];
            for (i, sample) in row.iter_mut().enumerate() {
                let mut sum = 0.;
                for da in [-0.25, 0.25] {
                    let (s, c) = ((i as f64 + da) * TAU / 1024.).sin_cos();
                    for dr in [-0.25, 0.25] {
                        let r = radius * (-(j as f64 + dr) / 128.).exp2();
                        sum += shade(scene, r * c, r * s, r * 0.0058);
                    }
                }
                *sample = (sum * 0.25).round() as u8;
            }
            fields.write_all(&row).unwrap();
        }
    }
}
