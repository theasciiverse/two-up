//! The picture: square pixels, two by four in every cell, drawn smooth and
//! sent to the terminal as blocks of two colors. Only changed cells are sent.
//! The way of choosing the blocks comes from our Second Reality.

use std::fmt::Write as _;

pub type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colours {
    True,
    Palette,
    /// Characters only.
    None,
}

pub fn blend(a: Rgb, b: Rgb, part: f32) -> Rgb {
    let part = part.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
}

pub fn times(a: Rgb, by: f32) -> Rgb {
    a.map(|v| v * by)
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Rgb>,
}

impl Canvas {
    pub fn new(cols: usize, rows: usize) -> Self {
        let (w, h) = (cols * 2, rows * 4);
        Self {
            w,
            h,
            px: vec![[0.0; 3]; w * h],
        }
    }

    pub fn mix(&mut self, x: i32, y: i32, color: Rgb, part: f32) {
        if part > 0.0 && x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let at = y as usize * self.w + x as usize;
            self.px[at] = blend(self.px[at], color, part);
        }
    }

    /// Calls `color` for the pixels of a box; it says color and coverage.
    pub fn each(
        &mut self,
        x: [f32; 2],
        y: [f32; 2],
        color: impl Fn(f32, f32) -> Option<(Rgb, f32)>,
    ) {
        let from = |v: f32| v.floor().max(0.0) as i32;
        for py in from(y[0])..=(y[1].ceil().min(self.h as f32) as i32) {
            for px in from(x[0])..=(x[1].ceil().min(self.w as f32) as i32) {
                if let Some((rgb, part)) = color(px as f32 + 0.5, py as f32 + 0.5) {
                    self.mix(px, py, rgb, part);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    glyph: char,
    fg: [u8; 3],
    bg: [u8; 3],
    bold: bool,
}

const BLANK: Cell = Cell {
    glyph: ' ',
    fg: [0; 3],
    bg: [0; 3],
    bold: false,
};

pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    pub colours: Colours,
}

const BLOCKS: [char; 8] = [' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛'];
const TONES: [char; 12] = [' ', '.', '\'', ':', '-', '=', '+', '*', 'o', '#', '%', '@'];

impl Grid {
    pub fn new(cols: usize, rows: usize, colours: Colours) -> Self {
        Self {
            cols,
            rows,
            cells: vec![BLANK; cols * rows],
            colours,
        }
    }

    /// Puts the canvas on the grid, from line `top` down.
    pub fn picture(&mut self, canvas: &Canvas, top: usize) {
        for row in 0..(canvas.h / 4).min(self.rows - top.min(self.rows)) {
            for col in 0..self.cols {
                let quad: [Rgb; 4] = std::array::from_fn(|i| {
                    let at = (row * 4 + i / 2 * 2) * canvas.w + col * 2 + i % 2;
                    let (a, b) = (canvas.px[at], canvas.px[at + canvas.w]);
                    std::array::from_fn(|k| ((a[k] + b[k]) / 2.0).clamp(0.0, 255.0))
                });
                let cell = match self.colours {
                    Colours::None => tone(&quad),
                    _ => fit(&quad),
                };
                self.cells[(top + row) * self.cols + col] = cell;
            }
        }
    }

    pub fn fill(&mut self, row: usize, rows: usize, bg: [u8; 3]) {
        for cell in self
            .cells
            .iter_mut()
            .skip(row * self.cols)
            .take(rows * self.cols)
        {
            *cell = Cell { bg, ..BLANK };
        }
    }

    /// Text over what is there; without `bg` the cell keeps its own ground.
    pub fn text(
        &mut self,
        col: i32,
        row: i32,
        text: &str,
        fg: [u8; 3],
        bg: Option<[u8; 3]>,
        bold: bool,
    ) {
        if row < 0 || row as usize >= self.rows {
            return;
        }
        for (i, glyph) in text.chars().enumerate() {
            let at = col + i as i32;
            if at >= 0 && (at as usize) < self.cols {
                let cell = &mut self.cells[row as usize * self.cols + at as usize];
                *cell = Cell {
                    glyph,
                    fg,
                    bg: bg.unwrap_or(cell.bg),
                    bold,
                };
            }
        }
    }
}

fn tone(quad: &[Rgb; 4]) -> Cell {
    let sum: f32 = quad
        .iter()
        .map(|c| c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11)
        .sum();
    let level = (sum / 4.0 / 215.0).clamp(0.0, 1.0).powf(0.8);
    let glyph = TONES[(level * (TONES.len() - 1) as f32).round() as usize];
    Cell {
        glyph,
        bold: level > 0.75,
        ..BLANK
    }
}

fn fit(quad: &[Rgb; 4]) -> Cell {
    let mut best = (f32::MAX, BLANK);
    for mask in 0..8usize {
        let (mut sums, mut counts) = ([[0.0f32; 3]; 2], [0.0f32; 2]);
        for (i, color) in quad.iter().enumerate() {
            let on = mask >> i & 1;
            counts[on] += 1.0;
            (0..3).for_each(|k| sums[on][k] += color[k]);
        }
        let mean: [Rgb; 2] = std::array::from_fn(|on| sums[on].map(|v| v / counts[on].max(1.0)));
        let mut error = 0.0;
        for (i, color) in quad.iter().enumerate() {
            let near = mean[mask >> i & 1];
            error += (0..3).map(|k| (color[k] - near[k]).powi(2)).sum::<f32>();
        }
        if error + 1.0 < best.0 {
            // Steps of four cannot be seen and make fewer changes.
            let byte = |c: Rgb| c.map(|v| (v as u8) & !3);
            let cell = Cell {
                glyph: BLOCKS[mask],
                fg: byte(mean[1]),
                bg: byte(mean[0]),
                bold: false,
            };
            best = (error, cell);
        }
    }
    best.1
}

/// Remembers what the terminal shows.
pub struct Painter {
    shown: Vec<Option<Cell>>,
    size: (usize, usize),
    out: String,
}

impl Painter {
    pub fn new() -> Self {
        Self {
            shown: Vec::new(),
            size: (0, 0),
            out: String::new(),
        }
    }

    pub fn encode(&mut self, grid: &Grid) -> &[u8] {
        self.out.clear();
        self.out.push_str("\x1b[?2026h");
        if self.size != (grid.cols, grid.rows) {
            self.size = (grid.cols, grid.rows);
            self.shown = vec![None; grid.cells.len()];
            self.out.push_str("\x1b[0m\x1b[2J");
        }
        let mut pen = None;
        for row in 0..grid.rows {
            let mut at = usize::MAX;
            for col in 0..grid.cols {
                let index = row * grid.cols + col;
                let cell = grid.cells[index];
                if self.shown[index] == Some(cell) {
                    continue;
                }
                self.shown[index] = Some(cell);
                if at != col {
                    let _ = write!(self.out, "\x1b[{};{}H", row + 1, col + 1);
                }
                at = col + 1;
                let now = (cell.fg, cell.bg, cell.bold);
                if pen != Some(now) {
                    pen = Some(now);
                    self.pen(cell, grid.colours);
                }
                self.out.push(cell.glyph);
            }
        }
        self.out.push_str("\x1b[0m\x1b[?2026l");
        self.out.as_bytes()
    }

    fn pen(&mut self, cell: Cell, colours: Colours) {
        let bold = if cell.bold { ";1" } else { "" };
        let ([r, g, b], [x, y, z]) = (cell.fg, cell.bg);
        let _ = match colours {
            Colours::True => write!(self.out, "\x1b[0{bold};38;2;{r};{g};{b};48;2;{x};{y};{z}m"),
            Colours::Palette => {
                write!(
                    self.out,
                    "\x1b[0{bold};38;5;{};48;5;{}m",
                    nearest(cell.fg),
                    nearest(cell.bg)
                )
            }
            // Signs on light ground are shown reversed.
            Colours::None if cell.bg[0] > 180 => write!(self.out, "\x1b[0;7m"),
            Colours::None => write!(self.out, "\x1b[0{bold}m"),
        };
    }
}

/// The closest of the 240 colors that look the same everywhere.
fn nearest(rgb: [u8; 3]) -> u8 {
    const LEVELS: [i32; 6] = [0, 95, 135, 175, 215, 255];
    let rgb = rgb.map(i32::from);
    let step = rgb.map(|v| (0..6).min_by_key(|i| (LEVELS[*i] - v).abs()).unwrap_or(0));
    let far = |other: [i32; 3]| (0..3).map(|i| (rgb[i] - other[i]).pow(2)).sum::<i32>();
    let grey = ((rgb.iter().sum::<i32>() / 3 - 3) / 10).clamp(0, 23);
    if far([8 + grey * 10; 3]) < far(step.map(|i| LEVELS[i])) {
        232 + grey as u8
    } else {
        (16 + 36 * step[0] + 6 * step[1] + step[2]) as u8
    }
}
