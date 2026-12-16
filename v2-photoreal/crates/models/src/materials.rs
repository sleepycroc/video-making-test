//! Procedural PBR materials, team liveries, and 7-segment race number decals.

use crate::math::{srgb_hex, srgb_rgb, Vec3};
use common::{Material, MaterialKind, Team, TextureSet};

#[derive(Clone, Debug)]
pub struct TeamPalette {
    pub primary: [f32; 4],
    pub secondary: [f32; 4],
    pub accent: [f32; 4],
    pub dark: [f32; 4],
    pub number_fg: [f32; 4],
    pub suit_primary: [f32; 4],
    pub suit_secondary: [f32; 4],
    pub helmet_primary: [f32; 4],
    pub helmet_accent: [f32; 4],
}

pub fn team_palette(team: Team) -> TeamPalette {
    match team {
        Team::DucatiLenovo => TeamPalette {
            primary: srgb_hex(0xD80E16),      // Ducati Corsa crimson red
            secondary: srgb_hex(0xF3F3F5),    // Crisp sponsor white
            accent: srgb_hex(0x9E0810),       // Deep burgundy accent
            dark: srgb_hex(0x16171A),         // Matte/satin black
            number_fg: srgb_hex(0xEE2028),    // Red race number with white border look
            suit_primary: srgb_hex(0xCC1119),
            suit_secondary: srgb_hex(0x17181B),
            helmet_primary: srgb_hex(0xD6121A),
            helmet_accent: srgb_hex(0xF4F4F6),
        },
        Team::Ktm => TeamPalette {
            primary: srgb_hex(0xFF5A00),      // KTM racing orange
            secondary: srgb_hex(0x0B152A),    // Red Bull deep navy
            accent: srgb_hex(0xFFB800),       // Yellow bull accent
            dark: srgb_hex(0x14161A),
            number_fg: srgb_hex(0xFF6600),
            suit_primary: srgb_hex(0x0D172E),
            suit_secondary: srgb_hex(0xFF5A00),
            helmet_primary: srgb_hex(0x0C1830),
            helmet_accent: srgb_hex(0xFF5F05),
        },
        Team::Aprilia => TeamPalette {
            primary: srgb_hex(0x17171B),      // Matte stealth black
            secondary: srgb_hex(0x6D22B6),    // Aprilia racing purple
            accent: srgb_hex(0xE61C24),       // Fluorescent Aprilia red
            dark: srgb_hex(0x111114),
            number_fg: srgb_hex(0xF0F0F2),
            suit_primary: srgb_hex(0x18181C),
            suit_secondary: srgb_hex(0xE61C24),
            helmet_primary: srgb_hex(0x1C1A22),
            helmet_accent: srgb_hex(0x7B2CBF),
        },
        Team::Yamaha => TeamPalette {
            primary: srgb_hex(0x0A369D),      // Yamaha Racing Blue
            secondary: srgb_hex(0x121418),    // Monster black
            accent: srgb_hex(0xEBF0F7),       // White tuning-fork stripe
            dark: srgb_hex(0x101215),
            number_fg: srgb_hex(0x37C848),    // Monster green / bright number
            suit_primary: srgb_hex(0x0C348E),
            suit_secondary: srgb_hex(0x131519),
            helmet_primary: srgb_hex(0x0F3DA8),
            helmet_accent: srgb_hex(0xF0F3F8),
        },
        Team::Honda => TeamPalette {
            primary: srgb_hex(0xF2F3F5),      // HRC Pearl White
            secondary: srgb_hex(0xDC1820),    // HRC Red
            accent: srgb_hex(0x0D3B9E),       // HRC Royal Blue
            dark: srgb_hex(0x16181D),
            number_fg: srgb_hex(0xF5F5F7),
            suit_primary: srgb_hex(0xECEEF2),
            suit_secondary: srgb_hex(0xD81A22),
            helmet_primary: srgb_hex(0xD81A22),
            helmet_accent: srgb_hex(0x0D3B9E),
        },
        Team::Vr46 => TeamPalette {
            primary: srgb_hex(0xDCE800),      // VR46 Fluo Yellow
            secondary: srgb_hex(0x18191E),    // Carbon black
            accent: srgb_hex(0xFFFFFF),       // White fade accent
            dark: srgb_hex(0x141518),
            number_fg: srgb_hex(0xE8F400),
            suit_primary: srgb_hex(0xD8E400),
            suit_secondary: srgb_hex(0x181A1F),
            helmet_primary: srgb_hex(0xE4F200),
            helmet_accent: srgb_hex(0x15A8E8),
        },
    }
}

pub fn mat_paint(name: &str, color: [f32; 4]) -> Material {
    Material {
        name: name.to_string(),
        base_color: color,
        metallic: 0.0,
        roughness: 0.24,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 1.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_satin_paint(name: &str, color: [f32; 4]) -> Material {
    Material {
        name: name.to_string(),
        base_color: color,
        metallic: 0.0,
        roughness: 0.38,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.45,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_carbon(name: &str, tex: Option<TextureSet>) -> Material {
    Material {
        name: name.to_string(),
        base_color: if tex.is_some() { [1.0, 1.0, 1.0, 1.0] } else { srgb_rgb(34, 36, 40) },
        metallic: 0.05,
        roughness: 0.28,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.92,
        kind: MaterialKind::Opaque,
        texture: tex,
    }
}

pub fn mat_matte_carbon(name: &str, tex: Option<TextureSet>) -> Material {
    Material {
        name: name.to_string(),
        base_color: if tex.is_some() { [0.85, 0.85, 0.87, 1.0] } else { srgb_rgb(28, 29, 32) },
        metallic: 0.05,
        roughness: 0.48,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.25,
        kind: MaterialKind::Opaque,
        texture: tex,
    }
}

pub fn mat_aluminium(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(198, 203, 210),
        metallic: 1.0,
        roughness: 0.34,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_dark_anodized_alu(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(56, 60, 66),
        metallic: 0.92,
        roughness: 0.38,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_ohlins_gold(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(225, 168, 44),
        metallic: 1.0,
        roughness: 0.28,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.15,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_anodized_blue(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(32, 108, 218),
        metallic: 0.95,
        roughness: 0.30,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.1,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_anodized_red(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(205, 28, 36),
        metallic: 0.95,
        roughness: 0.30,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.1,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_titanium_exhaust(name: &str, heat_tint: f32) -> Material {
    // Heat tint 0 = raw warm titanium, 0.5 = bronze/straw, 1.0 = violet-blue weld zone
    let raw = srgb_rgb(174, 166, 154);
    let straw = srgb_rgb(186, 144, 96);
    let blue = srgb_rgb(104, 118, 178);
    let c = if heat_tint < 0.5 {
        let t = heat_tint * 2.0;
        [
            raw[0] + (straw[0] - raw[0]) * t,
            raw[1] + (straw[1] - raw[1]) * t,
            raw[2] + (straw[2] - raw[2]) * t,
            1.0,
        ]
    } else {
        let t = (heat_tint - 0.5) * 2.0;
        [
            straw[0] + (blue[0] - straw[0]) * t,
            straw[1] + (blue[1] - straw[1]) * t,
            straw[2] + (blue[2] - straw[2]) * t,
            1.0,
        ]
    };
    Material {
        name: name.to_string(),
        base_color: c,
        metallic: 1.0,
        roughness: 0.33,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_steel_chrome(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(220, 224, 228),
        metallic: 1.0,
        roughness: 0.16,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_carbon_brake(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(48, 47, 46),
        metallic: 0.25,
        roughness: 0.58,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_rubber_tyre(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(30, 31, 34),
        metallic: 0.0,
        roughness: 0.85,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_rubber_grip(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(36, 38, 42),
        metallic: 0.0,
        roughness: 0.86,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_plastic_dark(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(28, 30, 34),
        metallic: 0.0,
        roughness: 0.52,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_brake_fluid_cup(name: &str) -> Material {
    Material {
        name: name.to_string(),
        base_color: srgb_rgb(96, 72, 40),
        metallic: 0.0,
        roughness: 0.18,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.8,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_leather(name: &str, color: [f32; 4]) -> Material {
    Material {
        name: name.to_string(),
        base_color: color,
        metallic: 0.0,
        roughness: 0.54,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 0.08,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

pub fn mat_windscreen_glass() -> Material {
    Material {
        name: "windscreen_glass".to_string(),
        base_color: [0.82, 0.85, 0.88, 0.14],
        metallic: 0.0,
        roughness: 0.04,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 1.0,
        kind: MaterialKind::Glass {
            tint: [0.84, 0.86, 0.88],
            opacity: 0.13,
        },
        texture: None,
    }
}

pub fn mat_visor_glass() -> Material {
    Material {
        name: "helmet_visor".to_string(),
        base_color: [0.06, 0.07, 0.09, 0.86],
        metallic: 0.25,
        roughness: 0.05,
        emissive: [0.0, 0.0, 0.0],
        clearcoat: 1.0,
        kind: MaterialKind::Glass {
            tint: [0.12, 0.14, 0.18],
            opacity: 0.86,
        },
        texture: None,
    }
}

pub fn mat_dash_screen() -> Material {
    Material {
        name: "dash_tft_screen".to_string(),
        base_color: [0.03, 0.04, 0.06, 1.0],
        metallic: 0.0,
        roughness: 0.12,
        emissive: [0.08, 0.12, 0.18],
        clearcoat: 0.8,
        kind: MaterialKind::DashScreen,
        texture: None,
    }
}

pub fn mat_emissive_led(name: &str, color_srgb: [u8; 3], intensity: f32) -> Material {
    let c = srgb_rgb(color_srgb[0], color_srgb[1], color_srgb[2]);
    Material {
        name: name.to_string(),
        base_color: c,
        metallic: 0.0,
        roughness: 0.2,
        emissive: [c[0] * intensity, c[1] * intensity, c[2] * intensity],
        clearcoat: 0.5,
        kind: MaterialKind::Opaque,
        texture: None,
    }
}

/// 7-segment digit segments:
///  0: top, 1: top-right, 2: bottom-right, 3: bottom, 4: bottom-left, 5: top-left, 6: middle
const DIGIT_SEGS: [u8; 10] = [
    0b0111111, // 0
    0b0000110, // 1
    0b1011011, // 2
    0b1001111, // 3
    0b1100110, // 4
    0b1101101, // 5
    0b1111101, // 6
    0b0000111, // 7
    0b1111111, // 8
    0b1101111, // 9
];

/// Emit 3D italic racing-number quads slightly offset above a planar patch.
/// `center`: patch center; `right`: +horizontal unit vector; `up`: +vertical unit vector;
/// `normal`: outward unit vector.
pub fn build_race_number_quads(
    number: u32,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    normal: Vec3,
    total_width: f32,
    height: f32,
) -> Vec<[Vec3; 4]> {
    let n = number % 100;
    let digits: Vec<usize> = if n >= 10 {
        vec![(n / 10) as usize, (n % 10) as usize]
    } else {
        vec![n as usize]
    };

    let count = digits.len() as f32;
    let gap = total_width * 0.12;
    let dw = if digits.len() == 2 { (total_width - gap) * 0.5 } else { total_width * 0.62 };
    let thick = (dw * 0.24).min(height * 0.16);
    let slant = 0.18; // Motorsport italic forward lean
    let out = normal * 0.0018;

    let mut quads = Vec::with_capacity(14);

    for (idx, &d) in digits.iter().enumerate() {
        let mask = DIGIT_SEGS[d];
        let x0 = if digits.len() == 2 {
            (idx as f32 - 0.5) * (dw + gap)
        } else {
            0.0 * count
        };

        let pt = |lx: f32, ly: f32| -> Vec3 {
            center + right * (x0 + lx + ly * slant) + up * ly + out
        };

        let hw = dw * 0.5;
        let hh = height * 0.5;
        let t = thick;

        // Counter-clockwise quad `[bl, br, tr, tl]` when viewed along `-normal` (since right x up = normal)
        let mut add_rect = |x_min: f32, y_min: f32, x_max: f32, y_max: f32| {
            quads.push([
                pt(x_min, y_min),
                pt(x_max, y_min),
                pt(x_max, y_max),
                pt(x_min, y_max),
            ]);
        };

        if mask & (1 << 0) != 0 {
            add_rect(-hw, hh - t, hw, hh);
        }
        if mask & (1 << 1) != 0 {
            add_rect(hw - t, 0.0, hw, hh);
        }
        if mask & (1 << 2) != 0 {
            add_rect(hw - t, -hh, hw, 0.0);
        }
        if mask & (1 << 3) != 0 {
            add_rect(-hw, -hh, hw, -hh + t);
        }
        if mask & (1 << 4) != 0 {
            add_rect(-hw, -hh, -hw + t, 0.0);
        }
        if mask & (1 << 5) != 0 {
            add_rect(-hw, 0.0, -hw + t, hh);
        }
        if mask & (1 << 6) != 0 {
            add_rect(-hw + t * 0.2, -t * 0.5, hw - t * 0.2, t * 0.5);
        }
    }

    quads
}
