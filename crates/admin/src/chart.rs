//! Geometry for the dashboard's line chart: one series over play time, scales, ticks, path and
//! milestone marks (the view is in `chart_view`).

use brass_game::format::js_to_fixed;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub x: f64,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Labelled {
    pub x: f64,
    pub label: String,
    pub px: f64,
    pub show: bool,
}

pub const H: f64 = 190.0;
pub const PAD_L: f64 = 44.0;
pub const PAD_R: f64 = 64.0;
pub const PAD_T: f64 = 22.0;
pub const PAD_B: f64 = 26.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub points: Vec<Pt>,
    pub marks: Vec<Mark>,
    pub width: f64,
    pub x_max: f64,
    pub y_lo: f64,
    pub y_hi: f64,
}

impl Chart {
    pub fn new(points: Vec<Pt>, marks: Vec<Mark>, width: f64) -> Self {
        let x_max = points
            .iter()
            .map(|p| p.x)
            .chain(marks.iter().map(|m| m.x))
            .fold(1e-9, f64::max);
        let (y_lo, y_hi) = if points.is_empty() {
            (0.0, 1.0)
        } else {
            let lo = points
                .iter()
                .map(|p| p.y)
                .fold(f64::INFINITY, f64::min)
                .floor();
            let hi = points
                .iter()
                .map(|p| p.y)
                .fold(f64::NEG_INFINITY, f64::max)
                .ceil();
            (lo, hi.max(lo + 1.0))
        };
        Chart {
            points,
            marks,
            width,
            x_max,
            y_lo,
            y_hi,
        }
    }

    pub fn sx(&self, x: f64) -> f64 {
        PAD_L + (x / self.x_max) * (self.width - PAD_L - PAD_R)
    }

    pub fn sy(&self, y: f64) -> f64 {
        PAD_T + (1.0 - (y - self.y_lo) / (self.y_hi - self.y_lo)) * (H - PAD_T - PAD_B)
    }

    pub fn y_ticks(&self) -> Vec<f64> {
        let step = ((self.y_hi - self.y_lo) / 5.0).ceil().max(1.0);
        let mut out = Vec::new();
        let mut y = self.y_lo;
        while y <= self.y_hi {
            out.push(y);
            y += step;
        }
        out
    }

    /// Round steps (minutes): 1, 2, 5, 10, 15, 30, 60, 120, 240, 480 …, about five ticks.
    pub fn x_ticks(&self) -> Vec<f64> {
        const STEPS: [f64; 14] = [
            0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 240.0, 480.0, 960.0, 1440.0, 2880.0,
        ];
        let step = STEPS
            .iter()
            .copied()
            .find(|s| self.x_max / s <= 5.0)
            .unwrap_or_else(|| (self.x_max / 5.0).ceil());
        let mut out = Vec::new();
        let mut x = 0.0;
        while x <= self.x_max + 1e-9 {
            out.push(x);
            x += step;
        }
        out
    }

    pub fn path(&self) -> String {
        self.points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                format!(
                    "{}{},{}",
                    if i > 0 { "L" } else { "M" },
                    js_to_fixed(self.sx(p.x), 1),
                    js_to_fixed(self.sy(p.y), 1)
                )
            })
            .collect()
    }

    /// Milestone labels only where there is room; the rest are in the tooltip.
    pub fn labelled(&self) -> Vec<Labelled> {
        let mut last = f64::NEG_INFINITY;
        self.marks
            .iter()
            .map(|m| {
                let px = self.sx(m.x);
                let show = px - last > 90.0;
                if show {
                    last = px;
                }
                Labelled {
                    x: m.x,
                    label: m.label.clone(),
                    px,
                    show,
                }
            })
            .collect()
    }

    /// Index of the point nearest to a pixel column.
    pub fn nearest(&self, px: f64) -> usize {
        let mut best = 0;
        for i in 1..self.points.len() {
            if (self.sx(self.points[i].x) - px).abs() < (self.sx(self.points[best].x) - px).abs() {
                best = i;
            }
        }
        best
    }

    /// Marks within 2% of the chart's span from x (shown in the tooltip).
    pub fn near(&self, x: f64) -> Vec<&Mark> {
        self.marks
            .iter()
            .filter(|m| (m.x - x).abs() <= self.x_max * 0.02)
            .collect()
    }

    /// At most about 200 rows for the table view.
    pub fn rows(&self) -> Vec<Pt> {
        if self.points.len() <= 200 {
            return self.points.clone();
        }
        let every = self.points.len().div_ceil(200);
        self.points
            .iter()
            .enumerate()
            .filter(|(i, _)| i % every == 0)
            .map(|(_, p)| *p)
            .collect()
    }
}
