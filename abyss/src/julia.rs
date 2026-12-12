//! Compute z -> z² + c in the background, taking advantage of the symmetry
//! under z -> -z. The 512 directions cover half a turn. For the innermost
//! rings the initial perturbation is squared, so keep double precision.
#[repr(align(8))]
struct Directions([u8; 8192]);
static DIR: Directions = Directions(*include_bytes!("../target/circle.bin"));

fn escape(mut x: f64, mut y: f64) -> u8 {
    for i in 0..54 {
        let xx = x * x;
        let yy = y * y;
        if xx + yy > 256. {
            // Linearise the fractional iteration between |z|² = 2^8
            // and 2^16 using the exponent and two high mantissa bits.
            let log = ((xx + yy).to_bits() >> 50) as i32 - ((1023 + 8) << 2);
            return (i * 32 - log) as u8;
        }
        y = 2. * x * y + 0.956286510809142;
        x = xx - yy - 0.101096363845622;
    }
    0
}

pub struct Generator {
    index: usize,
    radius: f64,
}

impl Generator {
    pub fn new() -> Self {
        Self {
            index: 0,
            radius: 2.6,
        }
    }

    pub fn advance(&mut self, samples: usize) {
        let dir = unsafe { &*(DIR.0.as_ptr() as *const [[f64; 2]; 512]) };
        for _ in 0..samples {
            if self.index == 1024 * 1024 {
                break;
            }
            let [x, y] = dir[self.index & 511];
            let shade = escape(self.radius * x, self.radius * y);
            unsafe {
                (0x80300000u32 as i32 as *mut u8)
                    .add(self.index)
                    .write(shade)
            }
            self.index += 1;
            if self.index & 511 == 0 {
                self.radius *= 0.9945994234836332; // 2^(-1/128)
            }
        }
    }
}
