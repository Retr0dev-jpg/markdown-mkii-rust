//! The interface colours, recomputed here for diagrams and exported pages.
//! They use the same OKLCH values as `ui/src/styles/app.css`.

use serde::Deserialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Accent {
    Petrolio,
    Blu,
    Prugna,
    Corallo,
    Grafite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Theme {
    pub accent: Accent,
    pub dark: bool,
}

pub struct Palette {
    pub accent: String,
    pub paper: String,
    pub ground: String,
    pub ink: String,
    pub soft: String,
    pub wash: String,
    pub line: String,
}

impl Theme {
    pub fn palette(self) -> Palette {
        let (h, c, l) = match self.accent {
            Accent::Petrolio => (192.0, 1.0, 0.45),
            Accent::Blu => (256.0, 1.5, 0.48),
            Accent::Prugna => (350.0, 1.35, 0.45),
            Accent::Corallo => (34.0, 1.55, 0.52),
            Accent::Grafite => (230.0, 0.22, 0.36),
        };
        let x = |light: f64, chroma: f64| hex(light, chroma * c, h);
        if self.dark {
            Palette {
                accent: x(0.83, 0.082),
                paper: x(0.232, 0.012),
                ground: x(0.185, 0.012),
                ink: x(0.955, 0.006),
                soft: x(0.765, 0.015),
                wash: x(0.335, 0.045),
                line: x(0.325, 0.013),
            }
        } else {
            Palette {
                accent: x(l, 0.085),
                paper: x(0.997, 0.001),
                ground: x(0.957, 0.009),
                ink: x(0.235, 0.02),
                soft: x(0.475, 0.018),
                wash: x(0.93, 0.03),
                line: x(0.905, 0.01),
            }
        }
    }
}

/// OKLCH to sRGB hexadecimal, clamped to the gamut.
fn hex(l: f64, c: f64, h: f64) -> String {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let cube = |v: f64| v * v * v;
    let x = cube(l + 0.396_337_777_4 * a + 0.215_803_757_3 * b);
    let y = cube(l - 0.105_561_345_8 * a - 0.063_854_172_8 * b);
    let z = cube(l - 0.089_484_177_5 * a - 1.291_485_548 * b);
    let gamma = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u8
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        gamma(4.076_741_662_1 * x - 3.307_711_591_3 * y + 0.230_969_929_2 * z),
        gamma(-1.268_438_004_6 * x + 2.609_757_401_1 * y - 0.341_319_396_5 * z),
        gamma(-0.004_196_086_3 * x - 0.703_418_614_7 * y + 1.707_614_701 * z)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_colours_convert() {
        assert_eq!(hex(1.0, 0.0, 0.0), "#ffffff");
        assert_eq!(hex(0.0, 0.0, 0.0), "#000000");
        // Pure sRGB red.
        assert_eq!(hex(0.627_955, 0.257_683, 29.233_9), "#ff0000");
    }
}
