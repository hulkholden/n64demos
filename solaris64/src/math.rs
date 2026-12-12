//! Fast `#![no_std]` 3D linear algebra & trigonometry tuned for N64 VR4300 hardware FPU.

use core::arch::asm;

pub const PI: f32 = 3.14159265;
pub const TAU: f32 = 6.28318530;
pub const FRAC_PI_2: f32 = 1.57079632;

/// Hardware MIPS III `sqrt.s` instruction (supported by both real VR4300 and n64js COP1).
#[inline(always)]
pub fn sqrtf(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let out: f32;
    unsafe {
        asm!(
            "sqrt.s {out}, {inp}",
            inp = in(freg) x,
            out = lateout(freg) out,
            options(pure, nomem, nostack, preserves_flags)
        );
    }
    out
}

#[inline(always)]
pub fn wrapf(x: f32, m: f32) -> f32 {
    let q = (x / m) as i32;
    let r = x - (q as f32) * m;
    if r < 0.0 { r + m } else { r }
}

/// Fast accurate sine using range reduction to [-pi/2, pi/2] + 5th-order polynomial.
#[inline(always)]
pub fn sinf(mut x: f32) -> f32 {
    // Reduce to [-pi, pi]
    const INV_TAU: f32 = 1.0 / TAU;
    let k = (x * INV_TAU + if x >= 0.0 { 0.5 } else { -0.5 }) as i32;
    x -= (k as f32) * TAU;
    // Reflect into [-pi/2, pi/2]
    if x > FRAC_PI_2 {
        x = PI - x;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
    }
    let x2 = x * x;
    x * (1.0 + x2 * (-0.16666667 + x2 * (0.00833333 - x2 * 0.00019841)))
}

#[inline(always)]
pub fn cosf(x: f32) -> f32 {
    sinf(x + FRAC_PI_2)
}

#[inline(always)]
pub fn lerpf(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline(always)]
pub fn clampf(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo { lo } else if x > hi { hi } else { x }
}

#[inline(always)]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = clampf((x - edge0) / (edge1 - edge0), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    #[inline(always)]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline(always)]
    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    #[inline(always)]
    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    #[inline(always)]
    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    #[inline(always)]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline(always)]
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    #[inline(always)]
    pub fn length(self) -> f32 {
        sqrtf(self.dot(self))
    }

    #[inline(always)]
    pub fn normalize(self) -> Self {
        let len = self.length();
        if len > 1e-6 {
            self.scale(1.0 / len)
        } else {
            Self::new(0.0, 1.0, 0.0)
        }
    }
}

#[derive(Clone, Copy)]
pub struct Vec4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vec4 {
    #[inline(always)]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
}

/// Row-major 4x4 matrix (`m[row][col]`), transforming column vectors `M * v`.
#[derive(Clone, Copy)]
pub struct Mat4 {
    pub m: [[f32; 4]; 4],
}

impl Mat4 {
    pub const fn identity() -> Self {
        Self {
            m: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn mul(&self, rhs: &Self) -> Self {
        let mut out = [[0.0f32; 4]; 4];
        for r in 0..4 {
            for c in 0..4 {
                out[r][c] = self.m[r][0] * rhs.m[0][c]
                    + self.m[r][1] * rhs.m[1][c]
                    + self.m[r][2] * rhs.m[2][c]
                    + self.m[r][3] * rhs.m[3][c];
            }
        }
        Self { m: out }
    }

    #[inline(always)]
    pub fn transform_point(&self, p: Vec3) -> Vec4 {
        Vec4::new(
            self.m[0][0] * p.x + self.m[0][1] * p.y + self.m[0][2] * p.z + self.m[0][3],
            self.m[1][0] * p.x + self.m[1][1] * p.y + self.m[1][2] * p.z + self.m[1][3],
            self.m[2][0] * p.x + self.m[2][1] * p.y + self.m[2][2] * p.z + self.m[2][3],
            self.m[3][0] * p.x + self.m[3][1] * p.y + self.m[3][2] * p.z + self.m[3][3],
        )
    }

    #[inline(always)]
    pub fn transform_vec3(&self, p: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0][0] * p.x + self.m[0][1] * p.y + self.m[0][2] * p.z + self.m[0][3],
            self.m[1][0] * p.x + self.m[1][1] * p.y + self.m[1][2] * p.z + self.m[1][3],
            self.m[2][0] * p.x + self.m[2][1] * p.y + self.m[2][2] * p.z + self.m[2][3],
        )
    }

    #[inline(always)]
    pub fn transform_dir(&self, d: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0][0] * d.x + self.m[0][1] * d.y + self.m[0][2] * d.z,
            self.m[1][0] * d.x + self.m[1][1] * d.y + self.m[1][2] * d.z,
            self.m[2][0] * d.x + self.m[2][1] * d.y + self.m[2][2] * d.z,
        )
    }

    pub fn translate(tx: f32, ty: f32, tz: f32) -> Self {
        let mut mat = Self::identity();
        mat.m[0][3] = tx;
        mat.m[1][3] = ty;
        mat.m[2][3] = tz;
        mat
    }

    pub fn scale(sx: f32, sy: f32, sz: f32) -> Self {
        let mut mat = Self::identity();
        mat.m[0][0] = sx;
        mat.m[1][1] = sy;
        mat.m[2][2] = sz;
        mat
    }

    pub fn rot_x(a: f32) -> Self {
        let (s, c) = (sinf(a), cosf(a));
        let mut mat = Self::identity();
        mat.m[1][1] = c;
        mat.m[1][2] = -s;
        mat.m[2][1] = s;
        mat.m[2][2] = c;
        mat
    }

    pub fn rot_y(a: f32) -> Self {
        let (s, c) = (sinf(a), cosf(a));
        let mut mat = Self::identity();
        mat.m[0][0] = c;
        mat.m[0][2] = s;
        mat.m[2][0] = -s;
        mat.m[2][2] = c;
        mat
    }

    pub fn rot_z(a: f32) -> Self {
        let (s, c) = (sinf(a), cosf(a));
        let mut mat = Self::identity();
        mat.m[0][0] = c;
        mat.m[0][1] = -s;
        mat.m[1][0] = s;
        mat.m[1][1] = c;
        mat
    }

    /// Standard right-handed perspective projection mapping Z to [0, 1] (near=0, far=1).
    pub fn perspective(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> Self {
        let half = fov_y_rad * 0.5;
        let f = cosf(half) / sinf(half);
        let inv_nf = 1.0 / (near - far);
        Self {
            m: [
                [f / aspect, 0.0, 0.0, 0.0],
                [0.0, f, 0.0, 0.0],
                [0.0, 0.0, far * inv_nf, (far * near) * inv_nf],
                [0.0, 0.0, -1.0, 0.0],
            ],
        }
    }

    /// Right-handed look-at view matrix (camera looks down -Z).
    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let f = target.sub(eye).normalize();
        let r = f.cross(up).normalize();
        let u = r.cross(f);
        Self {
            m: [
                [r.x, r.y, r.z, -r.dot(eye)],
                [u.x, u.y, u.z, -u.dot(eye)],
                [-f.x, -f.y, -f.z, f.dot(eye)],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }
}
