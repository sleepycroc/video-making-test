use common::BikeState;

pub const W: usize = 512;
pub const H: usize = 256;

fn glyph(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ':' => [0, 0x0C, 0x0C, 0, 0x0C, 0x0C, 0],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        _ => [0; 7],
    }
}

fn rect(px: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 3]) {
    for y in y0.max(0)..y1.min(H as i32) {
        for x in x0.max(0)..x1.min(W as i32) {
            let i = (y as usize * W + x as usize) * 4;
            px[i..i + 3].copy_from_slice(&c);
            px[i + 3] = 255;
        }
    }
}

fn text(px: &mut [u8], s: &str, x: i32, y: i32, sc: i32, c: [u8; 3]) {
    for (k, ch) in s.chars().enumerate() {
        let g = glyph(ch);
        for (r, bits) in g.iter().enumerate() {
            for b in 0..5 {
                if bits & (0x10 >> b) != 0 {
                    let ox = x + k as i32 * 6 * sc + b * sc;
                    let oy = y + r as i32 * sc;
                    rect(px, ox, oy, ox + sc - 1, oy + sc - 1, c);
                }
            }
        }
    }
}

pub fn draw(s: &BikeState, lap_t: f64, best: Option<f64>) -> Vec<u8> {
    let mut px = vec![0u8; W * H * 4];
    rect(&mut px, 0, 0, W as i32, H as i32, [4, 6, 8]);
    let frac = ((s.rpm - 6000.0) / 12500.0).clamp(0.0, 1.0);
    let segs = 30;
    for i in 0..segs {
        let lit = (i as f64) < frac * segs as f64;
        let c = if !lit {
            [24, 26, 28]
        } else if i < 18 {
            [40, 220, 90]
        } else if i < 25 {
            [250, 200, 20]
        } else {
            [250, 40, 40]
        };
        let x = 12 + i * 16;
        rect(&mut px, x, 10, x + 13, 34, c);
    }
    if s.rpm > 17600.0 {
        rect(&mut px, 0, 0, W as i32, 6, [60, 140, 255]);
    }
    let gear = if s.gear == 0 { "N".to_string() } else { s.gear.to_string() };
    text(&mut px, &gear, 236, 52, 17, [255, 255, 255]);
    let m = (lap_t / 60.0).floor() as i64;
    let sec = lap_t - m as f64 * 60.0;
    text(&mut px, &format!("{}:{:05.2}", m, sec), 14, 62, 4, [230, 230, 230]);
    if let Some(b) = best {
        let bm = (b / 60.0).floor() as i64;
        text(&mut px, &format!("{}:{:05.2}", bm, b - bm as f64 * 60.0), 14, 110, 3, [120, 200, 255]);
    }
    text(&mut px, &format!("{}", (s.speed * 3.6).round() as i64), 350, 62, 5, [240, 240, 240]);
    text(&mut px, "TC 3  MAP 1  EB 2", 14, 214, 3, [200, 60, 60]);
    text(&mut px, &format!("{:5}", (s.rpm / 10.0).round() as i64 * 10), 350, 120, 3, [180, 180, 180]);
    px
}
