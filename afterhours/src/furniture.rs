//! Fixed, floor-standing objects. Models are authored in centimetres looking
//! towards -Z. Rotate them a quarter turn for east/west corridor ends.
use super::{Scene, FLAT};
use crate::world::{Cell, ALTERED, OFFICE};

struct Face {
    corners: [[i16; 3]; 4],
    plane: [f32; 4],
    colour: u32,
    texture: u32,
}
struct Model {
    faces: &'static [Face],
    size: (f32, f32),
}

include!("../target/furniture.rs");

fn model(item: u8, altered: bool) -> &'static Model {
    &MODELS[(item - OFFICE) as usize][altered as usize]
}

impl Cell {
    pub fn footprint(self) -> (f32, f32) {
        let (w, d) = model(self.item, self.memory == ALTERED).size;
        if self.facing == 0 {
            (w, d)
        } else {
            (d, w)
        }
    }
}

impl Scene<'_> {
    pub(super) fn furniture(&mut self, cell: Cell, x: f32, z: f32, key: f32) {
        let object = model(cell.item, cell.memory == ALTERED);
        let dx = self.game.x - x;
        let dz = self.game.z - z;
        let side = cell.facing as f32;
        let front = 1. - side.abs();
        let u = (dx * front + dz * side) * 320.;
        let v = (dz * front - dx * side) * 320.;
        let eye = self.eye * 320.;
        let light = 0.2 + key * 0.91;
        for face in object.faces {
            let [a, b, c, d] = face.plane;
            if a * u + b * eye + c * v <= d {
                continue;
            }
            let corners = face.corners.map(|[i, j, k]| {
                let i = i as f32 / 320.;
                let k = k as f32 / 320.;
                (
                    x + i * front - k * side,
                    j as f32 / 320.,
                    z + i * side + k * front,
                )
            });
            let brightness = face
                .corners
                .map(|[_, h, _]| (0.71 + h as f32 * 0.0016).min(1.1) * light);
            self.surface(face.texture, face.colour, corners, brightness);
        }
    }
}
