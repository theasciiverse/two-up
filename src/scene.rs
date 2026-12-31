//! Draws the places, the people and the pennies.
//!
//! Lengths are in hundredths of the picture's height, x from its middle,
//! y down from its top while the view rests on the ring.

use std::f32::consts::TAU;

use crate::game::{Side, Throw};
use crate::paint::{Canvas, Rgb, blend, times};

pub const PLACES: usize = 4;
const HORIZON: f32 = 50.0;
/// Middle of the ring on the ground, and its half width and height.
const RING: [f32; 4] = [0.0, 81.0, 62.0, 13.0];
/// Where the pennies lie on the kip.
pub const KIP: [f32; 2] = [10.5, 60.0];

struct Look {
    sky: [Rgb; 2],
    ground: [Rgb; 2],
    lamp: Rgb,
    /// How much of the light is the lamps' and not the sky's.
    night: f32,
    disc: Rgb,
}

const LOOKS: [Look; PLACES] = [
    // The diggings at dusk.
    Look {
        sky: [[24.0, 20.0, 58.0], [238.0, 122.0, 62.0]],
        ground: [[96.0, 62.0, 40.0], [150.0, 100.0, 60.0]],
        lamp: [255.0, 190.0, 100.0],
        night: 0.75,
        disc: [255.0, 232.0, 190.0],
    },
    // Behind the lines, at night.
    Look {
        sky: [[8.0, 12.0, 30.0], [58.0, 72.0, 100.0]],
        ground: [[62.0, 58.0, 52.0], [104.0, 92.0, 74.0]],
        lamp: [255.0, 184.0, 96.0],
        night: 1.0,
        disc: [226.0, 232.0, 240.0],
    },
    // The bush ring, in the heat of the day.
    Look {
        sky: [[34.0, 104.0, 190.0], [176.0, 214.0, 228.0]],
        ground: [[168.0, 78.0, 40.0], [212.0, 116.0, 62.0]],
        lamp: [255.0, 240.0, 210.0],
        night: 0.0,
        disc: [255.0, 250.0, 214.0],
    },
    // The yard, late in the afternoon.
    Look {
        sky: [[72.0, 96.0, 160.0], [250.0, 190.0, 130.0]],
        ground: [[122.0, 104.0, 88.0], [178.0, 150.0, 122.0]],
        lamp: [255.0, 216.0, 150.0],
        night: 0.35,
        disc: [255.0, 240.0, 200.0],
    },
];

/// One penny in the air or on the ground.
#[derive(Clone, Copy)]
pub struct Penny {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// 1 shows the heads side in full, -1 tails, 0 the edge.
    pub face: f32,
    pub turn: f32,
}

pub struct Scene {
    pub place: usize,
    /// Seconds since the start, for what moves by itself.
    pub time: f32,
    /// How far the view has risen.
    pub up: f32,
    pub spinner: usize,
    /// 0 with the kip held still to 1 with the arm flung up.
    pub arm: f32,
    pub cheer: f32,
    pub pennies: Vec<Penny>,
    /// Shows the ground from close by, with these pennies.
    pub close: bool,
    /// For terminals without color: keeps the ground and the sky dark, so
    /// that people and pennies stand out.
    pub plain: bool,
}

/// From the scene's lengths to pixels.
#[derive(Clone, Copy)]
struct Map {
    mid: f32,
    scale: f32,
    up: f32,
}

impl Map {
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [self.mid + x * self.scale, (y + self.up) * self.scale]
    }
}

fn noise(a: i32, b: i32) -> f32 {
    let mut n = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    ((n ^ (n >> 15)) & 0xffff) as f32 / 65_535.0
}

/// Smooth noise.
fn cloud(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let n = |dx: i32, dy: i32| noise(ix as i32 + dx, iy as i32 + dy);
    let top = n(0, 0) + (n(1, 0) - n(0, 0)) * fx;
    let low = n(0, 1) + (n(1, 1) - n(0, 1)) * fx;
    top + (low - top) * fy
}

struct Pen<'a> {
    canvas: &'a mut Canvas,
    map: Map,
}

impl Pen<'_> {
    /// A thick line with round ends, lit from the side `sun` and above.
    fn limb(&mut self, a: [f32; 2], b: [f32; 2], r: [f32; 2], color: Rgb, sun: f32) {
        let s = self.map.scale;
        let ([ax, ay], [bx, by]) = (self.map.at(a[0], a[1]), self.map.at(b[0], b[1]));
        let (ra, rb) = ((r[0] * s).max(0.45), (r[1] * s).max(0.45));
        let most = ra.max(rb) + 1.0;
        let (dx, dy) = (bx - ax, by - ay);
        let length = (dx * dx + dy * dy).max(1e-3);
        let x = [ax.min(bx) - most, ax.max(bx) + most];
        let y = [ay.min(by) - most, ay.max(by) + most];
        self.canvas.each(x, y, |px, py| {
            let t = (((px - ax) * dx + (py - ay) * dy) / length).clamp(0.0, 1.0);
            let (nx, ny) = (px - ax - dx * t, py - ay - dy * t);
            let radius = ra + (rb - ra) * t;
            let far = (nx * nx + ny * ny).sqrt();
            let part = (radius - far + 0.5).clamp(0.0, 1.0);
            let light = 0.82 + 0.5 * (nx * sun - ny * 0.5) / radius;
            (part > 0.0).then(|| (times(color, light.clamp(0.4, 1.3)), part))
        });
    }

    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, color: Rgb, strength: f32) {
        let s = self.map.scale;
        let [cx, cy] = self.map.at(x, y);
        let (rx, ry) = ((rx * s).max(0.5), (ry * s).max(0.5));
        self.canvas.each(
            [cx - rx - 1.0, cx + rx + 1.0],
            [cy - ry - 1.0, cy + ry + 1.0],
            |px, py| {
                let far = (((px - cx) / rx).powi(2) + ((py - cy) / ry).powi(2)).sqrt();
                let part = ((1.0 - far) * rx.min(ry) + 0.5).clamp(0.0, 1.0) * strength;
                (part > 0.0).then_some((color, part))
            },
        );
    }

    fn glow(&mut self, x: f32, y: f32, r: f32, color: Rgb, strength: f32) {
        let r = r * self.map.scale;
        let [cx, cy] = self.map.at(x, y);
        self.canvas
            .each([cx - r, cx + r], [cy - r, cy + r], |px, py| {
                let far = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() / r;
                (far < 1.0).then(|| (color, (1.0 - far).powi(2) * strength))
            });
    }

    fn slab(&mut self, x: [f32; 2], y: [f32; 2], color: Rgb) {
        let ([ax, ay], [bx, by]) = (self.map.at(x[0], y[0]), self.map.at(x[1], y[1]));
        self.canvas.each([ax, bx], [ay, by], |px, py| {
            let part = |v: f32, a: f32, b: f32| (v - a + 0.5).min(b - v + 0.5).clamp(0.0, 1.0);
            Some((color, part(px, ax, bx) * part(py, ay, by)))
        });
    }

    /// A gable or a tent: a triangle on the ground.
    fn peak(&mut self, x: f32, half: f32, top: f32, foot: f32, color: Rgb) {
        let ([cx, ty], [ex, fy]) = (self.map.at(x, top), self.map.at(x + half, foot));
        let half = ex - cx;
        self.canvas
            .each([cx - half, cx + half], [ty, fy], |px, py| {
                let wide = half * ((py - ty) / (fy - ty)).clamp(0.0, 1.0);
                let part = (wide - (px - cx).abs() + 0.5).clamp(0.0, 1.0);
                let side = if px < cx { 1.1 } else { 0.8 };
                (part > 0.0 && py <= fy).then_some((times(color, side), part))
            });
    }
}

impl Scene {
    pub fn draw(&self, canvas: &mut Canvas) {
        let scale = canvas.h as f32 / 100.0;
        let map = Map {
            mid: canvas.w as f32 / 2.0,
            scale,
            up: self.up,
        };
        if self.close {
            self.ground_close(canvas, map);
        } else {
            self.world(canvas, map);
        }
    }

    fn world(&self, canvas: &mut Canvas, map: Map) {
        let look = &LOOKS[self.place];
        self.sky(canvas, map, look);
        let mut pen = Pen { canvas, map };
        self.far(&mut pen, look);
        self.ground(&mut pen, look);
        self.people(&mut pen, look);
        for penny in &self.pennies {
            self.penny(pen.canvas, map, *penny, look);
        }
    }

    fn sky(&self, canvas: &mut Canvas, map: Map, look: &Look) {
        let cloudy = [0.5, 0.75, 0.12, 0.45][self.place];
        for y in 0..canvas.h {
            let wy = y as f32 / map.scale - self.up;
            if wy > HORIZON + 2.0 {
                break;
            }
            // From far above down to the horizon, the glow only near it.
            let low = ((wy + 90.0) / (HORIZON + 90.0)).clamp(0.0, 1.0).powf(2.6);
            let base = blend(look.sky[0], look.sky[1], low);
            for x in 0..canvas.w {
                let wx = (x as f32 - map.mid) / map.scale;
                let mut color = base;
                let puff = cloud(wx / 34.0 + self.time * 0.012, wy / 9.0);
                let puff = puff * 0.65 + cloud(wx / 13.0 + self.time * 0.02, wy / 4.5) * 0.35;
                let part = ((puff - 0.52) * 2.6).clamp(0.0, 1.0) * cloudy;
                let lit = blend(look.sky[1], look.lamp, 0.35);
                color = blend(color, times(lit, 0.5 + low * 0.5), part);
                canvas.px[y * canvas.w + x] = times(color, if self.plain { 0.3 } else { 1.0 });
            }
        }
        if look.night > 0.5 {
            for i in 0..190 {
                let (x, y) = (noise(i, 1) * 400.0 - 200.0, noise(i, 2) * 165.0 - 125.0);
                let blink = 0.65 + 0.35 * (self.time * (1.0 + noise(i, 3) * 2.0) + i as f32).sin();
                let [px, py] = map.at(x, y);
                let part =
                    blink * (0.25 + 0.75 * noise(i, 4)) * (1.0 - (y + 20.0) / 65.0).clamp(0.0, 1.0);
                canvas.mix(px as i32, py as i32, [235.0, 235.0, 250.0], part);
            }
        }
        // The moon or the sun, up where the pennies go.
        let mut pen = Pen { canvas, map };
        let (x, y) = (-34.0, -52.0);
        pen.glow(x, y, 42.0, look.disc, 0.4);
        pen.oval(x, y, 9.0, 9.0, look.disc, 1.0);
        if look.night > 0.5 {
            for (dx, dy, r) in [(-3.0, -2.0, 2.4), (2.5, 1.5, 3.0), (-1.0, 4.5, 1.6)] {
                pen.oval(x + dx, y + dy, r, r * 0.9, times(look.disc, 0.86), 1.0);
            }
        }
    }

    /// What stands behind the ring.
    fn far(&self, pen: &mut Pen, look: &Look) {
        let dark = blend(times(look.sky[1], 0.35), look.ground[0], 0.35);
        let half = pen.map.mid / pen.map.scale;
        // Hills along the horizon.
        for x in -(half as i32) - 1..=half as i32 + 1 {
            let (fx, rough) = (x as f32, [7.0, 3.0, 2.5, 1.0][self.place]);
            let top = HORIZON - rough * cloud(fx / 26.0 + 9.0, 3.0) * 1.6;
            pen.slab(
                [fx - 0.6, fx + 0.6],
                [top, HORIZON + 1.0],
                blend(dark, look.sky[1], 0.25),
            );
        }
        let gum = |pen: &mut Pen, x: f32, high: f32| {
            let trunk = blend(dark, [190.0, 170.0, 150.0], 0.25);
            let leaf = blend(dark, [70.0, 96.0, 62.0], 0.45);
            let top = HORIZON - high;
            pen.limb([x, HORIZON + 3.0], [x + 1.5, top], [1.3, 0.6], trunk, -0.4);
            pen.limb(
                [x + 0.8, HORIZON - high * 0.5],
                [x + 8.0, top + 2.0],
                [0.7, 0.4],
                trunk,
                -0.4,
            );
            for i in 0..9 {
                let n = |k| noise(i + x as i32, k) - 0.5;
                pen.oval(
                    x + 3.0 + n(1) * 20.0,
                    top + n(2) * 11.0,
                    5.0,
                    2.6,
                    times(leaf, 0.9 + n(3) * 0.5),
                    0.95,
                );
            }
        };
        match self.place {
            0 => {
                gum(pen, -88.0, 32.0);
                gum(pen, 72.0, 26.0);
                for (x, w) in [
                    (-60.0, 13.0),
                    (-34.0, 9.0),
                    (36.0, 11.0),
                    (100.0, 14.0),
                    (-122.0, 12.0),
                ] {
                    let canvas = blend([206.0, 176.0, 130.0], dark, 0.35);
                    pen.glow(x, HORIZON - 1.0, w * 1.5, look.lamp, 0.35);
                    pen.peak(x, w, HORIZON - w * 1.05, HORIZON + 3.0, canvas);
                    pen.peak(x, w * 0.25, HORIZON - w * 0.45, HORIZON + 3.0, look.lamp);
                }
            }
            1 => {
                // A broken wall and a tower, and tents of the rest camp.
                let stone = blend(dark, [96.0, 98.0, 110.0], 0.4);
                for x in 0..30 {
                    let fx = x as f32 - 104.0;
                    let top = HORIZON - 5.0 - 22.0 * noise(x / 3, 11) * (1.0 - x as f32 / 40.0);
                    pen.slab([fx * 1.0, fx + 1.2], [top, HORIZON + 2.0], stone);
                }
                pen.slab([66.0, 78.0], [HORIZON - 31.0, HORIZON + 2.0], stone);
                pen.peak(69.0, 4.0, HORIZON - 40.0, HORIZON - 30.0, stone);
                pen.slab(
                    [70.5, 73.0],
                    [HORIZON - 24.0, HORIZON - 17.0],
                    times(dark, 0.4),
                );
                for x in [-58.0, -40.0, 40.0, 98.0, 118.0] {
                    pen.peak(
                        x,
                        9.0,
                        HORIZON - 11.0,
                        HORIZON + 3.0,
                        blend(dark, [128.0, 124.0, 100.0], 0.55),
                    );
                    pen.peak(x, 2.0, HORIZON - 5.0, HORIZON + 3.0, look.lamp);
                }
            }
            2 => {
                // The open shed of corrugated iron.
                gum(pen, -96.0, 30.0);
                gum(pen, 104.0, 24.0);
                for x in 0..100 {
                    let fx = x as f32 * 1.2 - 60.0;
                    let iron = if x % 3 == 0 { 0.66 } else { 0.9 };
                    let top = HORIZON - 25.0 + fx.abs() * 0.12;
                    pen.slab(
                        [fx, fx + 1.3],
                        [top, top + 7.0],
                        times([188.0, 180.0, 172.0], iron),
                    );
                    pen.slab(
                        [fx, fx + 1.3],
                        [HORIZON - 7.0, HORIZON + 3.0],
                        times([166.0, 128.0, 104.0], iron),
                    );
                }
                for x in [-59.0, -30.0, 30.0, 59.0] {
                    pen.limb(
                        [x, HORIZON - 18.0],
                        [x, HORIZON + 4.0],
                        [0.9, 0.9],
                        [120.0, 84.0, 60.0],
                        -0.5,
                    );
                }
            }
            _ => {
                // A brick building with a veranda, and flags on a string.
                let brick = [150.0, 78.0, 60.0];
                pen.slab(
                    [-half - 1.0, half + 1.0],
                    [HORIZON - 34.0, HORIZON + 3.0],
                    brick,
                );
                for i in 0..9 {
                    let y = HORIZON - 34.0 + i as f32 * 4.0;
                    pen.slab([-half - 1.0, half + 1.0], [y, y + 0.7], times(brick, 0.82));
                }
                for i in -4..=4 {
                    let x = i as f32 * 27.0;
                    pen.slab(
                        [x - 6.0, x + 6.0],
                        [HORIZON - 28.0, HORIZON - 6.0],
                        [238.0, 226.0, 200.0],
                    );
                    pen.slab(
                        [x - 5.0, x + 5.0],
                        [HORIZON - 27.0, HORIZON - 7.0],
                        blend(look.lamp, brick, 0.15),
                    );
                    pen.slab(
                        [x - 0.4, x + 0.4],
                        [HORIZON - 27.0, HORIZON - 7.0],
                        [238.0, 226.0, 200.0],
                    );
                }
                pen.slab(
                    [-half - 1.0, half + 1.0],
                    [HORIZON - 36.0, HORIZON - 33.0],
                    [70.0, 84.0, 74.0],
                );
                for i in 0..44 {
                    let x = i as f32 * 6.0 - 130.0;
                    let y =
                        22.0 + 6.0 * ((x / 32.0).sin()).abs() + (self.time * 2.0 + x).sin() * 0.3;
                    let flag = [
                        [214.0, 64.0, 56.0],
                        [246.0, 238.0, 220.0],
                        [60.0, 100.0, 170.0],
                        [240.0, 190.0, 70.0],
                    ];
                    pen.limb([x, y], [x, y + 3.0], [1.5, 0.3], flag[i % 4], 0.0);
                }
            }
        }
    }

    fn ground(&self, pen: &mut Pen, look: &Look) {
        let map = pen.map;
        let from = ((HORIZON + self.up) * map.scale).max(0.0);
        let width = pen.canvas.w as f32;
        let bottom = pen.canvas.h as f32;
        if from >= bottom {
            return;
        }
        pen.canvas.each([0.0, width], [from, bottom], |px, py| {
            let (x, y) = ((px - map.mid) / map.scale, py / map.scale - map.up);
            let near = ((y - HORIZON) / (100.0 - HORIZON)).max(0.0);
            let grain = cloud(x / (2.0 + near * 5.0) + 50.0, y / (0.7 + near * 1.6)) - 0.5;
            let mut color = blend(look.ground[0], look.ground[1], near.sqrt());
            let ring = ((x - RING[0]) / RING[2]).powi(2) + ((y - RING[1]) / RING[3]).powi(2);
            if ring < 1.0 {
                // Swept and trodden smooth.
                color = blend(color, times(look.ground[1], 1.18), 0.7);
            }
            color = times(color, 1.0 + grain * if ring < 1.0 { 0.1 } else { 0.3 });
            let line = (ring.sqrt() - 1.0).abs() * RING[3];
            color = blend(color, [240.0, 226.0, 196.0], (0.9 - line).clamp(0.0, 0.75));
            // Pools of light from the two lamps, over the ring.
            let pool = |lx: f32| (-((x - lx) / 46.0).powi(2) - ((y - 78.0) / 19.0).powi(2)).exp();
            let lamp = (pool(-44.0) + pool(44.0)).min(1.2);
            let light = blend(
                [1.0; 3],
                times(
                    blend(look.lamp, [255.0; 3], 0.35),
                    (0.34 + lamp * 0.95) / 255.0,
                ),
                look.night,
            );
            let quiet = if self.plain && ring > 1.1 { 0.2 } else { 1.0 };
            Some((std::array::from_fn(|i| color[i] * light[i] * quiet), 1.0))
        });
    }

    fn people(&self, pen: &mut Pen, look: &Look) {
        let half = pen.map.mid / pen.map.scale;
        let dim = 1.0 - look.night * 0.35;
        // Behind the ring, then around its sides, then the spinner, then the
        // backs of those nearest to us.
        let mut order = Vec::new();
        for i in 0..26 {
            let part = i as f32 / 25.0 * 2.0 - 1.0;
            let x = part * 82.0 + (noise(i, 21) - 0.5) * 4.0;
            let y = 71.0 + part.powi(2) * 6.0 + if i % 2 == 0 { 0.0 } else { -2.6 };
            order.push((i, x, y));
        }
        order.sort_by(|a, b| a.2.total_cmp(&b.2));
        for (i, x, y) in order {
            if x.abs() < half + 5.0 {
                self.person(pen, i, [x, y], 25.0 + noise(i, 22) * 4.0, dim, false);
            }
        }
        if look.night > 0.2 {
            for x in [-72.0, 72.0] {
                pen.limb([x, 80.0], [x, 46.0], [0.7, 0.7], [80.0, 60.0, 44.0], -0.3);
                let flicker = 1.0 + 0.06 * (self.time * 9.0 + x).sin();
                pen.glow(
                    x,
                    45.0,
                    19.0 * flicker,
                    look.lamp,
                    0.7 * look.night.max(0.4),
                );
                pen.oval(x, 45.0, 1.7, 2.3, [255.0, 246.0, 214.0], 1.0);
            }
        }
        self.spinner(pen, dim);
        let front = blend([26.0, 20.0, 22.0], look.ground[0], 0.18);
        for i in 0..14 {
            let x = (i as f32 - 6.5) * 21.0 + (noise(i, 31) - 0.5) * 8.0;
            if x.abs() < 38.0 || x.abs() > half + 12.0 {
                continue;
            }
            let bob = self.cheer * 3.0 * (self.time * 9.0 + i as f32 * 2.1).sin().max(0.0);
            let y = 95.0 + noise(i, 32) * 4.0 - bob;
            pen.limb([x, y + 10.0], [x, y + 16.0], [8.5, 10.0], front, 0.3);
            pen.oval(x, y, 4.0, 5.0, times(front, 1.15), 1.0);
            self.hat(pen, i + 40, [x, y - 3.0], 4.4, times(front, 1.35));
            if self.cheer > 0.1 && i % 3 != 1 {
                let up = self.cheer * 13.0;
                pen.limb(
                    [x + 7.0, y + 8.0],
                    [x + 9.0, y + 6.0 - up],
                    [2.0, 1.4],
                    front,
                    0.3,
                );
            }
        }
    }

    fn hat(&self, pen: &mut Pen, i: i32, at: [f32; 2], r: f32, color: Rgb) {
        let [x, y] = at;
        let kind = match self.place {
            1 => 0,
            3 => noise(i, 41) as i32 + (noise(i, 42) * 4.0) as i32,
            _ => (noise(i, 42) * 3.0) as i32,
        };
        match kind {
            // Broad brim.
            0 | 1 => {
                pen.limb(
                    [x, y - r * 0.55],
                    [x, y - r * 0.1],
                    [r * 0.62, r * 0.78],
                    color,
                    0.4,
                );
                pen.oval(x, y + r * 0.2, r * 1.65, r * 0.28, times(color, 0.85), 1.0);
            }
            // Cap.
            2 => {
                pen.limb(
                    [x - r * 0.3, y],
                    [x + r * 0.3, y],
                    [r * 0.7, r * 0.7],
                    color,
                    0.4,
                );
                pen.limb(
                    [x, y + r * 0.4],
                    [x + r * 1.2, y + r * 0.4],
                    [r * 0.2, r * 0.15],
                    times(color, 0.8),
                    0.0,
                );
            }
            // Hair.
            _ => pen.oval(x, y + r * 0.15, r * 0.95, r * 0.85, [84.0, 56.0, 38.0], 1.0),
        }
    }

    fn colors(&self, i: i32) -> [Rgb; 3] {
        const CLOTH: [[Rgb; 4]; PLACES] = [
            [
                [150.0, 60.0, 50.0],
                [92.0, 104.0, 130.0],
                [170.0, 146.0, 108.0],
                [104.0, 84.0, 62.0],
            ],
            [
                [124.0, 118.0, 82.0],
                [116.0, 110.0, 76.0],
                [130.0, 122.0, 88.0],
                [110.0, 106.0, 74.0],
            ],
            [
                [214.0, 206.0, 186.0],
                [92.0, 124.0, 160.0],
                [196.0, 150.0, 74.0],
                [120.0, 140.0, 104.0],
            ],
            [
                [62.0, 110.0, 150.0],
                [206.0, 90.0, 74.0],
                [232.0, 216.0, 184.0],
                [92.0, 134.0, 100.0],
            ],
        ];
        const SKIN: [Rgb; 4] = [
            [226.0, 172.0, 134.0],
            [198.0, 142.0, 104.0],
            [150.0, 100.0, 70.0],
            [236.0, 188.0, 154.0],
        ];
        let pick = |k: i32| (noise(i, k) * 3.99) as usize;
        let hat = if self.place == 1 {
            [138.0, 126.0, 88.0]
        } else {
            [
                [112.0, 82.0, 56.0],
                [70.0, 60.0, 56.0],
                [160.0, 132.0, 94.0],
                [92.0, 74.0, 60.0],
            ][pick(53)]
        };
        [CLOTH[self.place][pick(51)], SKIN[pick(52)], hat]
    }

    /// Somebody standing with their feet at `at`.
    fn person(
        &self,
        pen: &mut Pen,
        i: i32,
        at: [f32; 2],
        high: f32,
        light: f32,
        still: bool,
    ) -> [f32; 2] {
        let [x, foot] = at;
        let [cloth, skin, hat] = self.colors(i).map(|c| times(c, light));
        let sun = if x > 0.0 { -0.5 } else { 0.5 };
        let sway = if still {
            0.0
        } else {
            (self.time * (0.6 + noise(i, 23) * 0.7) + i as f32).sin() * 0.4
        };
        let jump = if still {
            0.0
        } else {
            self.cheer * 2.6 * (self.time * 10.0 + i as f32 * 1.7).sin().max(0.0)
        };
        let y = foot - jump;
        let u = high / 30.0;
        let legs = times([78.0, 70.0, 66.0], light);
        pen.oval(x, foot, 5.0 * u, 1.2 * u, [20.0, 14.0, 12.0], 0.4);
        for side in [-1.6, 1.6] {
            pen.limb(
                [x + side * u, y - 13.0 * u],
                [x + side * 1.3 * u, y - 0.8],
                [1.7 * u, 1.2 * u],
                legs,
                sun,
            );
        }
        let neck = [x + sway, y - 22.5 * u];
        pen.limb(
            [x, y - 13.0 * u],
            [neck[0], neck[1] + 1.5 * u],
            [2.7 * u, 3.4 * u],
            cloth,
            sun,
        );
        if !still {
            let glad = self.cheer > 0.1 && i % 3 != 0;
            for side in [-1.0, 1.0] {
                let shoulder = [neck[0] + side * 3.2 * u, neck[1] + 2.0 * u];
                let hand = if glad {
                    [
                        shoulder[0] + side * 2.5 * u,
                        shoulder[1] - 10.0 * u * self.cheer,
                    ]
                } else {
                    [shoulder[0] + side * 1.0 * u, shoulder[1] + 9.0 * u]
                };
                pen.limb(shoulder, hand, [1.3 * u, 1.0 * u], times(cloth, 0.92), sun);
                pen.oval(hand[0], hand[1], 1.1 * u, 1.1 * u, skin, 1.0);
            }
        }
        let head = [neck[0], neck[1] - 3.0 * u];
        pen.limb(
            head,
            [head[0], head[1] + 1.2 * u],
            [2.4 * u, 2.0 * u],
            skin,
            sun,
        );
        self.hat(pen, i, [head[0], head[1] - 2.7 * u], 2.5 * u, hat);
        neck
    }

    fn spinner(&self, pen: &mut Pen, dim: f32) {
        let who = 60 + self.spinner as i32 * 3;
        let u = 36.0 / 30.0;
        let neck = self.person(pen, who, [0.0, 87.0], 36.0, dim.max(0.85), true);
        let [cloth, skin, _] = self.colors(who);
        let hand = [KIP[0] - 3.5, KIP[1] + 2.0 - self.arm * 15.0];
        pen.limb(
            [neck[0] - 3.4 * u, neck[1] + 2.0],
            [-6.0, 74.0],
            [1.6, 1.2],
            times(cloth, 0.8),
            0.4,
        );
        let elbow = [6.5, 69.0 - self.arm * 9.0];
        pen.limb(
            [neck[0] + 3.2 * u, neck[1] + 2.0],
            elbow,
            [1.7, 1.4],
            cloth,
            0.4,
        );
        pen.limb(elbow, hand, [1.4, 1.1], cloth, 0.4);
        pen.oval(hand[0], hand[1], 1.5, 1.5, skin, 1.0);
        // The kip.
        let tip = [hand[0] + 7.5, hand[1] - 1.5 - self.arm * 3.0];
        pen.limb(hand, tip, [0.8, 1.2], [214.0, 170.0, 110.0], 0.2);
    }

    fn penny(&self, canvas: &mut Canvas, map: Map, penny: Penny, look: &Look) {
        let r = (penny.size * map.scale).max(1.1);
        let [cx, cy] = map.at(penny.x, penny.y);
        let tilt = penny.face.abs().max(0.12);
        let thick = r * 0.16 * (1.0 - tilt * 0.75);
        let warm = blend([255.0; 3], look.lamp, 0.3).map(|v| v / 255.0);
        let glint = (penny.turn * 1.7).sin().max(0.0).powi(6) * 0.35;
        canvas.each(
            [cx - r - 1.0, cx + r + 1.0],
            [cy - r - 1.0, cy + r + thick + 1.0],
            |px, py| {
                let u = (px - cx) / r;
                let cover = |v: f32| {
                    ((1.0 - (u * u + v * v).sqrt()) * r * tilt.max(0.3) + 0.5).clamp(0.0, 1.0)
                };
                let v = (py - cy) / (r * tilt);
                let front = cover(v);
                if front > 0.01 {
                    let color = face(u, v, penny, glint);
                    return Some((std::array::from_fn(|i| color[i] * warm[i]), front));
                }
                let edge = cover((py - cy - thick) / (r * tilt));
                (edge > 0.01).then_some(([112.0, 66.0, 34.0], edge))
            },
        );
    }

    /// The dirt from above, where the pennies come down.
    fn ground_close(&self, canvas: &mut Canvas, map: Map) {
        let look = &LOOKS[self.place];
        let (w, h) = (canvas.w as f32, canvas.h as f32);
        canvas.each([0.0, w], [0.0, h], |px, py| {
            let (x, y) = ((px - map.mid) / map.scale, py / map.scale);
            let mut color = times(look.ground[1], 0.95);
            let grain = cloud(x / 7.0 + 80.0, y / 5.0) * 0.6 + cloud(x / 1.9, y / 1.4) * 0.4 - 0.5;
            color = times(color, 1.0 + grain * 0.34);
            // The line of the ring, a long way off, and the light of the lamp.
            let line = ((x / 150.0).powi(2) + ((y - 92.0) / 86.0).powi(2)).sqrt();
            color = blend(
                color,
                [240.0, 226.0, 196.0],
                (1.3 - (line - 1.0).abs() * 86.0).clamp(0.0, 0.7),
            );
            let far = (x / 105.0).powi(2) + ((y - 55.0) / 62.0).powi(2);
            let light = 0.3 + 0.95 * (-far).exp();
            let light = light * if self.plain { 0.22 } else { 1.0 };
            let tint = blend([255.0; 3], look.lamp, look.night).map(|v| v / 255.0 * light);
            Some((std::array::from_fn(|i| color[i] * tint[i]), 1.0))
        });
        for penny in &self.pennies {
            // The shadow draws near as the penny comes down.
            let high = (REST_Y - penny.y).max(0.0);
            let mut pen = Pen {
                canvas: &mut *canvas,
                map,
            };
            let wide = penny.size * (1.0 + high * 0.004);
            let strength = 0.6 / (1.0 + high * 0.04);
            pen.oval(
                penny.x + 3.0 + high * 0.2,
                REST_Y + 4.0,
                wide,
                wide * 0.82,
                [16.0, 10.0, 8.0],
                strength,
            );
        }
        for penny in &self.pennies {
            self.penny(canvas, map, *penny, look);
        }
    }
}

/// Color of a penny at `u`, `v` from its middle, both from -1 to 1.
fn face(u: f32, v: f32, penny: Penny, glint: f32) -> Rgb {
    let (sin, cos) = (penny.turn * 0.35).sin_cos();
    let (x, y) = (u * cos + v * sin, v * cos - u * sin);
    let far = (u * u + v * v).sqrt();
    let heads = penny.face > 0.0;
    let light = 0.94 - 0.2 * u * 0.7 - 0.28 * v + glint;
    let copper: Rgb = if heads {
        [236.0, 158.0, 88.0]
    } else {
        [104.0, 64.0, 42.0]
    };
    let mut color = times(copper, light);
    if far > 0.87 {
        color = times(color, 1.22);
    } else if far > 0.8 {
        color = times(color, 0.72);
    } else if heads {
        // A head in profile, looking left.
        let inside = |cx: f32, cy: f32, rx: f32, ry: f32| {
            ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) < 1.0
        };
        let skull = inside(0.05, -0.16, 0.37, 0.4);
        let jaw = inside(-0.1, 0.1, 0.24, 0.24);
        let neck = (0.05..0.62).contains(&y)
            && x > -0.1 - (y - 0.3).max(0.0) * 0.8
            && x < 0.27 + (y - 0.3).max(0.0) * 0.5;
        let nose = y > -0.2 && y < 0.05 && x < -0.2 && x > -0.33 - (y + 0.2) * 0.55;
        if skull || jaw || neck || nose {
            color = times([142.0, 74.0, 34.0], light + 0.05);
            let ribbon = (y + 0.3 - x * 0.15).abs() < 0.05 && x > -0.3;
            if ribbon {
                color = times(copper, light * 0.95);
            }
        }
    } else if (x.abs() < 0.15 || y.abs() < 0.15) && far < 0.78 {
        // The cross of white paint.
        color = times([250.0, 246.0, 234.0], (light + 0.08).min(1.02));
    }
    color
}

pub const REST_Y: f32 = 55.0;
/// Seconds from the kip to the top and down again, and from the first knock
/// on the ground to the last penny lying still.
pub const FLIGHT: f32 = 2.5;
pub const LANDING: f32 = 2.3;

/// The pennies `t` seconds after leaving the kip, and how far the view rises.
/// `power` below one is a throw too low.
pub fn flight(t: f32, power: f32) -> (Vec<Penny>, f32) {
    let part = (t / FLIGHT).clamp(0.0, 1.0);
    let top = 135.0 * power;
    let high = |delay: f32| {
        let p = (part - delay).clamp(0.0, 1.0);
        4.0 * p * (1.0 - p) * top
    };
    let pennies = (0..2)
        .map(|i| {
            let k = i as f32;
            Penny {
                x: KIP[0] - 1.5 + k * 3.5 + part * (k * 2.0 - 1.0) * 13.0,
                y: KIP[1] - high(k * 0.03),
                size: 2.9,
                // Tails up on the kip.
                face: -((t * (15.0 + k * 2.3)).cos()),
                turn: t * (6.0 + k * 2.0) + k,
            }
        })
        .collect();
    // The view follows smoothly and never quite as far.
    let up = (high(0.02) - 34.0).max(0.0);
    (pennies, up * up / (up + 22.0))
}

/// The pennies `t` seconds after coming into the close view. The second one
/// takes its time.
pub fn landing(t: f32, throw: Throw, seed: u32) -> Vec<Penny> {
    [throw.0, throw.1]
        .iter()
        .enumerate()
        .map(|(i, side)| {
            let k = i as f32;
            let still = [1.35, LANDING][i];
            let t = (t - k * 0.12).max(0.0);
            // One fall, then smaller and smaller hops.
            let mut left = t;
            let (mut high, mut fall, mut reach) = (0.0, 0.32, 95.0);
            if left < fall {
                high = reach * (1.0 - (left / fall).powi(2));
            } else {
                left -= fall;
                (fall, reach) = (0.44, 26.0);
                while fall > 0.08 {
                    if left < fall {
                        let p = left / fall;
                        high = 4.0 * p * (1.0 - p) * reach;
                        break;
                    }
                    left -= fall;
                    (fall, reach) = (fall * 0.6, reach * 0.34);
                }
            }
            let rest = if *side == Side::Heads { 1.0 } else { -1.0 };
            let to_go = (1.0 - t / still).max(0.0);
            // Whole half turns to go, so that it ends on its side; at last a
            // wobble that keeps the side out of sight for as long as it can.
            let turns = to_go * to_go * [5.0, 6.0][i];
            let face = if to_go > 0.0 {
                (turns * TAU).cos() * rest
            } else {
                rest
            };
            let wide = 25.0 + noise(seed as i32, i as i32) * 6.0;
            Penny {
                x: (k * 2.0 - 1.0) * wide * (1.0 - 0.35 * to_go),
                y: REST_Y - high,
                size: 21.0,
                face: face * 0.86,
                turn: noise(seed as i32, 7 + i as i32) * 3.0 - 1.5 + to_go * 7.0 * (1.0 - 2.0 * k),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pennies_come_to_lie_as_thrown() {
        for throw in [
            Throw(Side::Heads, Side::Tails),
            Throw(Side::Tails, Side::Heads),
        ] {
            for seed in 0..20 {
                let lying = landing(LANDING + 0.2, throw, seed);
                assert_eq!(lying[0].face > 0.0, throw.0 == Side::Heads);
                assert_eq!(lying[1].face > 0.0, throw.1 == Side::Heads);
                assert!(
                    lying
                        .iter()
                        .all(|penny| penny.face.abs() > 0.8 && penny.y == REST_Y)
                );
            }
        }
    }

    #[test]
    fn a_throw_stays_in_view() {
        for i in 0..=100 {
            let (pennies, up) = flight(FLIGHT * i as f32 / 100.0, 1.0);
            for penny in pennies {
                assert!(
                    (1.0..99.0).contains(&(penny.y + up)),
                    "{} at {i}",
                    penny.y + up
                );
            }
        }
    }
}
