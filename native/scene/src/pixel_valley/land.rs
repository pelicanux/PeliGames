//! What stays in its place: mountains, hills, the farm and the ground under it.
use super::{
    Canvas, chance,
    light::{Light, mix},
    sprites::{FENCE, GLASS, HOUSE, OAK, ORES, PINE, PUMPKIN, Sprite, TURNIP, WHEAT},
};

/// Height of the meadow and of the cut of the ground, in shares of the drawing.
const MEADOW: f32 = 0.68;
const SOIL: f32 = 0.86;
const WINDOW_LIGHT: u32 = 0xffd36b;

#[derive(Clone, Copy)]
enum Cell {
    Sky,
    Color(u32),
    /// A window, with a light inside at night.
    Glass(u32),
}

pub struct Land {
    columns: i32,
    cells: Vec<Cell>,
    /// Where the smoke leaves the chimney.
    pub chimney: (i32, i32),
    /// The line where the grass ends and the ground is cut.
    pub soil: i32,
}

impl Land {
    pub fn new(columns: usize, rows: usize) -> Self {
        let mut land = Self {
            columns: columns as i32,
            cells: vec![Cell::Sky; columns * rows],
            chimney: (0, 0),
            soil: (rows as f32 * SOIL) as i32,
        };
        let rows = rows as i32;
        let share = |part: f32| (rows as f32 * part) as i32;
        land.mountains(share(0.5), share(0.2));
        land.hills(share(0.6), share(0.1), 11, [0x86bd8c, 0x72ab80]);
        land.trees(&PINE, share(0.645), 26, 21);
        land.hills(share(0.655), share(0.045), 12, [0x79b765, 0x66a65b]);
        land.meadow(share(MEADOW), rows);
        land.farm(share(MEADOW));
        land.ground(rows);
        land
    }

    pub fn draw(&self, canvas: &mut Canvas, light: &Light) {
        for (cell, drawn) in self.cells.iter().zip(&mut canvas.cells) {
            match cell {
                Cell::Sky => {}
                Cell::Color(color) => *drawn = light.over(*color),
                Cell::Glass(color) => *drawn = mix(light.over(*color), WINDOW_LIGHT, light.night),
            }
        }
    }

    fn set(&mut self, x: i32, y: i32, cell: Cell) {
        if (0..self.columns).contains(&x) && y >= 0 {
            if let Some(place) = self.cells.get_mut((y * self.columns + x) as usize) {
                *place = cell;
            }
        }
    }

    fn color(&mut self, x: i32, y: i32, color: u32) {
        self.set(x, y, Cell::Color(color));
    }

    /// `x` is the left side and `floor` the first line under the drawing.
    fn stamp(&mut self, sprite: &Sprite, x: i32, floor: i32) {
        for (dx, dy, mark, color) in sprite.cells() {
            let cell = if mark == GLASS && std::ptr::eq(sprite.rows, HOUSE.rows) {
                Cell::Glass(color)
            } else {
                Cell::Color(color)
            };
            self.set(x + dx, floor - sprite.height() + dy, cell);
        }
    }

    /// Peaks that overlap, with the sun on their left side and snow on the tallest.
    fn mountains(&mut self, base: i32, height: i32) {
        const SPACING: i32 = 34;
        // The far ones first, in a paler blue.
        for (salt, tall, [lit, dark]) in
            [(31, 1., [0xa9bfd9, 0x94adcc]), (32, 0.72, [0x8fa9c9, 0x7390b4])]
        {
            for slot in -1..=self.columns / SPACING + 1 {
                let top = height as f32 * tall * (0.55 + 0.45 * chance(slot, 0, salt));
                let peak = slot * SPACING + (chance(slot, 1, salt) * SPACING as f32) as i32;
                self.mountain(peak, base - top as i32, base + height, [lit, dark], salt);
            }
        }
    }

    fn mountain(&mut self, peak: i32, top: i32, bottom: i32, [lit, dark]: [u32; 2], salt: u32) {
        for y in top..bottom {
            let down = y - top;
            let half = down + (chance(peak, y / 2, salt) * 3.) as i32;
            // The edge between the light and the shade goes down in a zigzag.
            let edge =
                peak + (ridge(y as f32 / 5., salt.wrapping_add(peak as u32)) * 7.) as i32 - 3;
            let snow = 9 + (chance(peak, 0, 33) * 5.) as i32;
            for x in peak - half..=peak + half {
                let sunny = x < edge.min(peak + half);
                let snowy = down < snow - (chance(x / 2, peak, 34) * 5.) as i32;
                let color = match (snowy, sunny) {
                    (true, true) => 0xf4f7fb,
                    (true, false) => 0xc9d6e8,
                    (false, true) => lit,
                    (false, false) => dark,
                };
                self.color(x, y, color);
            }
        }
    }

    fn hills(&mut self, base: i32, height: i32, salt: u32, [light, dark]: [u32; 2]) {
        let bottom = self.cells.len() as i32 / self.columns.max(1);
        for x in 0..self.columns {
            let top = base - (ridge(x as f32 / 38., salt) * height as f32) as i32;
            for y in top..bottom {
                let tuft = chance(x / 3, y / 2, salt) > 0.8;
                self.color(x, y, if y < top + 2 || tuft { light } else { dark });
            }
        }
    }

    fn trees(&mut self, sprite: &Sprite, floor: i32, spacing: i32, salt: u32) {
        for slot in 0..=self.columns / spacing {
            if chance(slot, 0, salt) > 0.25 {
                let x = slot * spacing + (chance(slot, 1, salt) * spacing as f32) as i32;
                let depth = (chance(slot, 2, salt) * 5.) as i32;
                self.stamp(sprite, x - sprite.width() / 2, floor + depth);
            }
        }
    }

    fn meadow(&mut self, top: i32, rows: i32) {
        for y in top..rows {
            for x in 0..self.columns {
                let color = match chance(x / 2, y, 41) {
                    tuft if tuft > 0.93 => 0x9ad35e,
                    tuft if tuft > 0.84 => 0x82c354,
                    tuft if tuft < 0.1 => 0x5fa548,
                    _ => 0x70b44e,
                };
                self.color(x, y, color);
                if y > top + 4 && chance(x, y, 42) > 0.994 {
                    let petals = [0xf6e27a, 0xf4f1ea, 0xee8fb0, 0xa9b8f5];
                    self.color(x, y, petals[(chance(x, y, 43) * 3.99) as usize]);
                }
            }
        }
    }

    /// The house to the right, the crops beside it and trees around them.
    fn farm(&mut self, top: i32) {
        let at = |share: f32| (self.columns as f32 * share) as i32;
        let (house, crops, end) = (at(0.7), at(0.3), at(0.62));
        let trees = [at(0.03), at(0.2), at(0.9)];
        let depth = self.soil - top;
        for x in trees {
            self.stamp(&OAK, x, top + depth / 3);
        }
        let floor = top + depth / 2;
        self.stamp(&HOUSE, house, floor);
        self.chimney = (house + 32, floor - HOUSE.height());
        for x in house + 18..house + 25 {
            for y in floor..self.soil {
                let stone = chance(x / 2, y / 2, 44) > 0.4;
                self.color(x + (y - floor) / 4, y, if stone { 0xcdb48a } else { 0xb4966c });
            }
        }
        let fences = (end - crops) / FENCE.width();
        for post in 0..=fences {
            self.stamp(&FENCE, crops + post * FENCE.width(), top + 6);
        }
        let rows = [&WHEAT, &PUMPKIN, &TURNIP];
        for (row, crop) in rows.into_iter().enumerate() {
            let line = top + 13 + row as i32 * 9;
            if line + 2 >= self.soil {
                break;
            }
            for x in crops..crops + fences * FENCE.width() {
                for y in line - 2..line + 2 {
                    let wet = chance(x / 3, y, 45) > 0.6;
                    self.color(x, y, if wet { 0x74472b } else { 0x8a5733 });
                }
            }
            for plant in 0..(end - crops - 4) / 12 {
                if chance(plant, row as i32, 46) > 0.12 {
                    self.stamp(crop, crops + 3 + plant * 12, line);
                }
            }
        }
    }

    /// The cut of the ground: grass, soil, stones and what is hidden in them.
    fn ground(&mut self, rows: i32) {
        let stone = self.soil + (rows - self.soil) / 2;
        for x in 0..self.columns {
            let roots = 2 + (chance(x / 2, 0, 51) * 4.) as i32;
            let rock = stone + (ridge(x as f32 / 17., 52) * 7.) as i32 - 3;
            for y in self.soil..rows {
                let grain = chance(x / 2, y / 2, 53);
                let color = if y < self.soil + 2 {
                    0x8fd05a
                } else if y < self.soil + roots {
                    0x56963f
                } else if y < rock {
                    match grain {
                        grain if grain > 0.88 => 0xa8703f,
                        grain if grain < 0.14 => 0x6b4226,
                        _ => 0x875531,
                    }
                } else {
                    match grain {
                        grain if grain > 0.85 => 0x85858f,
                        grain if grain < 0.2 => 0x55555f,
                        _ => 0x6b6b76,
                    }
                };
                self.color(x, y, color);
            }
        }
        for slot in 0..self.columns / 22 {
            let ore = ORES[(chance(slot, 1, 54) * 4.99) as usize];
            let x = slot * 22 + (chance(slot, 2, 54) * 14.) as i32;
            let deep = (rows - self.soil - 11).max(1) as f32;
            let y = self.soil + 7 + (chance(slot, 3, 54) * deep) as i32;
            for (dx, dy) in [
                (1, 0),
                (2, 0),
                (0, 1),
                (1, 1),
                (2, 1),
                (3, 1),
                (5, 1),
                (1, 2),
                (2, 2),
                (5, 2),
                (6, 2),
                (4, 3),
            ] {
                self.color(x + dx, y + dy, ore[usize::from((dx + dy) % 3 == 0)]);
            }
        }
    }
}

/// A smooth line from 0 to 1 along `x`.
fn ridge(x: f32, salt: u32) -> f32 {
    let place = x.floor();
    let step = x - place;
    let step = step * step * (3. - 2. * step);
    let (from, to) = (chance(place as i32, 0, salt), chance(place as i32 + 1, 0, salt));
    from + (to - from) * step
}
