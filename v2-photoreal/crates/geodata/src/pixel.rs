//! Orthophoto colour classes, calibrated on the ESRI imagery of Mugello (warm tint:
//! asphalt ~(141,142,125), kerb red ~(230,170,160)/(150,85,86), green paint ~(116,156,139),
//! grass ~(96,133,80), gravel ~(200,185,158), canopy ~(51,63,38)).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Px {
    Asphalt,
    Red,
    White,
    PaintGreen,
    Gravel,
    Grass,
    /// Dark vegetation: tree canopy or its shadow.
    Dark,
    Other,
}

pub fn lum(c: [u8; 3]) -> f64 {
    (c[0] as f64 + c[1] as f64 + c[2] as f64) / 3.0
}

pub fn classify(c: [u8; 3]) -> Px {
    let [r, g, b] = c.map(i32::from);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (r + g + b) / 3;
    if r >= 120 && r - g >= 40 && r - b >= 35 {
        Px::Red
    } else if mn >= 195 && mx - mn <= 40 {
        Px::White
    } else if g - r >= 25 && b - r >= 12 && g >= b {
        Px::PaintGreen
    } else if g >= r - 3 && g > b + 6 && l < 72 {
        Px::Dark
    } else if l >= 158 && r - b >= 18 && mx - mn <= 75 {
        Px::Gravel
    } else if mx - mn <= 30 && (60..=180).contains(&l) && g - r <= 8 {
        Px::Asphalt
    } else if (g > r + 8 && g > b + 8) || (b < r.min(g) - 20 && l < 158) {
        Px::Grass
    } else {
        Px::Other
    }
}
