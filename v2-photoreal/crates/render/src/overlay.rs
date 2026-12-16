use ab_glyph::{point, Font, FontArc, PxScale, ScaleFont};
use common::{Team, Telemetry};

const FONT: &str = "/System/Library/Fonts/Supplemental/DIN Condensed Bold.ttf";

pub struct Overlay {
    font: FontArc,
    w: u32,
    h: u32,
    k: f32,
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Right,
    Center,
}

fn team_color(t: Team) -> [u8; 3] {
    match t {
        Team::DucatiLenovo => [226, 0, 26],
        Team::Ktm => [255, 102, 0],
        Team::Aprilia => [120, 40, 180],
        Team::Yamaha => [20, 60, 200],
        Team::Honda => [235, 235, 235],
        Team::Vr46 => [255, 214, 0],
    }
}

fn tla(name: &str) -> String {
    let last = name.split_whitespace().last().unwrap_or(name);
    last.chars().take(3).collect::<String>().to_uppercase()
}

fn fmt_time(t: f64) -> String {
    let m = (t / 60.0).floor() as i64;
    format!("{}:{:06.3}", m, t - m as f64 * 60.0)
}

impl Overlay {
    pub fn new(w: u32, h: u32) -> Overlay {
        let data = std::fs::read(FONT).expect("DIN Condensed font");
        Overlay { font: FontArc::try_from_vec(data).expect("font"), w, h, k: h as f32 / 1080.0 }
    }

    fn rect(&self, px: &mut [u8], x: f32, y: f32, w: f32, h: f32, c: [u8; 3], a: f32) {
        let (x0, y0) = ((x * self.k) as i32, (y * self.k) as i32);
        let (x1, y1) = (((x + w) * self.k) as i32, ((y + h) * self.k) as i32);
        for yy in y0.max(0)..y1.min(self.h as i32) {
            for xx in x0.max(0)..x1.min(self.w as i32) {
                let i = ((yy as u32 * self.w + xx as u32) * 4) as usize;
                for ch in 0..3 {
                    px[i + ch] = (px[i + ch] as f32 * (1.0 - a) + c[ch] as f32 * a) as u8;
                }
            }
        }
    }

    fn text_width(&self, s: &str, size: f32) -> f32 {
        let sf = self.font.as_scaled(PxScale::from(size * self.k));
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let id = sf.glyph_id(ch);
            if let Some(p) = prev {
                w += sf.kern(p, id);
            }
            w += sf.h_advance(id);
            prev = Some(id);
        }
        w / self.k
    }

    fn text(&self, px: &mut [u8], s: &str, x: f32, y: f32, size: f32, c: [u8; 3], align: Align) {
        let scale = PxScale::from(size * self.k);
        let sf = self.font.as_scaled(scale);
        let start = match align {
            Align::Left => x,
            Align::Right => x - self.text_width(s, size),
            Align::Center => x - self.text_width(s, size) * 0.5,
        };
        let mut caret = start * self.k;
        let base = y * self.k + sf.ascent();
        let mut prev = None;
        for ch in s.chars() {
            let id = sf.glyph_id(ch);
            if let Some(p) = prev {
                caret += sf.kern(p, id);
            }
            let g = id.with_scale_and_position(scale, point(caret, base));
            caret += sf.h_advance(id);
            prev = Some(id);
            if let Some(og) = self.font.outline_glyph(g) {
                let b = og.px_bounds();
                og.draw(|gx, gy, cov| {
                    let xx = b.min.x as i32 + gx as i32;
                    let yy = b.min.y as i32 + gy as i32;
                    if xx < 0 || yy < 0 || xx >= self.w as i32 || yy >= self.h as i32 {
                        return;
                    }
                    let i = ((yy as u32 * self.w + xx as u32) * 4) as usize;
                    for k in 0..3 {
                        px[i + k] = (px[i + k] as f32 * (1.0 - cov) + c[k] as f32 * cov) as u8;
                    }
                });
            }
        }
    }

    pub fn draw(&self, px: &mut [u8], tel: &Telemetry, t: f64) {
        let white = [255, 255, 255];
        let grey = [170, 172, 178];
        let dark = [12, 13, 18];
        let red = [226, 0, 26];
        let p = Telemetry::sample(&tel.player.states, tel.sample_rate, t);
        let mut field: Vec<(String, Team, f64, f64, bool)> = vec![(tla(&tel.player.rider), tel.player.team, p.s, p.speed, true)];
        for rv in &tel.rivals {
            let s = Telemetry::sample(&rv.states, tel.sample_rate, t);
            field.push((tla(&rv.rider), rv.team, s.s, s.speed, false));
        }
        field.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
        let lead_s = field[0].2;

        let (x0, y0) = (48.0, 44.0);
        self.rect(px, x0, y0, 250.0, 40.0, red, 0.95);
        self.text(px, "MUGELLO", x0 + 12.0, y0 + 8.0, 30.0, white, Align::Left);
        let lap_label = if t < tel.lap_time { "LAP 1/1" } else { "FINISH" };
        self.text(px, lap_label, x0 + 238.0, y0 + 8.0, 30.0, white, Align::Right);
        for (i, (name, team, s, v, me)) in field.iter().enumerate() {
            let y = y0 + 44.0 + i as f32 * 36.0;
            self.rect(px, x0, y, 250.0, 34.0, if *me { [40, 42, 52] } else { dark }, 0.82);
            self.text(px, &format!("{}", i + 1), x0 + 22.0, y + 6.0, 28.0, white, Align::Center);
            self.rect(px, x0 + 40.0, y + 6.0, 5.0, 22.0, team_color(*team), 1.0);
            self.text(px, name, x0 + 54.0, y + 6.0, 28.0, if *me { [255, 214, 0] } else { white }, Align::Left);
            let gap = if i == 0 { "LEADER".to_string() } else { format!("+{:.3}", (lead_s - s) / v.max(20.0)) };
            self.text(px, &gap, x0 + 238.0, y + 6.0, 26.0, grey, Align::Right);
        }

        let (tx, ty) = (1920.0 - 48.0 - 290.0, 44.0);
        self.rect(px, tx, ty, 290.0, 44.0, dark, 0.82);
        self.rect(px, tx, ty, 6.0, 44.0, red, 1.0);
        let lap_t = t.min(tel.lap_time);
        self.text(px, &fmt_time(lap_t), tx + 270.0, ty + 7.0, 36.0, if t >= tel.lap_time { [255, 214, 0] } else { white }, Align::Right);
        self.text(px, "LAP TIME", tx + 18.0, ty + 13.0, 24.0, grey, Align::Left);

        let (bx, by) = (48.0, 1080.0 - 44.0 - 122.0);
        self.rect(px, bx, by, 470.0, 122.0, dark, 0.8);
        self.rect(px, bx, by, 96.0, 122.0, red, 0.95);
        self.text(px, &format!("{}", tel.player.number), bx + 48.0, by + 22.0, 78.0, white, Align::Center);
        let full = tel.player.rider.to_uppercase();
        self.text(px, &full, bx + 112.0, by + 10.0, 30.0, white, Align::Left);
        self.text(px, "DUCATI LENOVO TEAM", bx + 112.0, by + 42.0, 22.0, grey, Align::Left);
        self.text(px, &format!("{}", (p.speed * 3.6).round() as i64), bx + 280.0, by + 58.0, 50.0, white, Align::Right);
        self.text(px, "KM/H", bx + 286.0, by + 78.0, 22.0, grey, Align::Left);
        self.text(px, &format!("{}", p.gear), bx + 360.0, by + 58.0, 50.0, [255, 214, 0], Align::Center);
        self.text(px, "GEAR", bx + 360.0, by + 44.0, 16.0, grey, Align::Center);
        let lean = p.lean.abs().to_degrees();
        self.text(px, &format!("{:.0}\u{b0}", lean), bx + 450.0, by + 58.0, 44.0, white, Align::Right);
        self.text(px, "LEAN", bx + 450.0, by + 44.0, 16.0, grey, Align::Right);
        self.rect(px, bx + 112.0, by + 76.0, 10.0, 36.0, [50, 52, 58], 1.0);
        let th = p.throttle.clamp(0.0, 1.0) as f32 * 36.0;
        self.rect(px, bx + 112.0, by + 112.0 - th, 10.0, th, [40, 210, 90], 1.0);
        self.rect(px, bx + 128.0, by + 76.0, 10.0, 36.0, [50, 52, 58], 1.0);
        let br = p.brake.clamp(0.0, 1.0) as f32 * 36.0;
        self.rect(px, bx + 128.0, by + 112.0 - br, 10.0, br, [235, 40, 40], 1.0);
        let rpm = ((p.rpm - 6000.0) / 12500.0).clamp(0.0, 1.0) as f32;
        self.rect(px, bx + 150.0, by + 110.0, 300.0, 5.0, [50, 52, 58], 1.0);
        self.rect(px, bx + 150.0, by + 110.0, 300.0 * rpm, 5.0, if rpm > 0.93 { [60, 140, 255] } else { white }, 1.0);
    }

    pub fn finish_card(&self, px: &mut [u8], tel: &Telemetry, t: f64) {
        if t < tel.lap_time + 0.3 {
            return;
        }
        let a = ((t - tel.lap_time - 0.3) / 0.4).clamp(0.0, 1.0) as f32;
        let (cx, cy) = (960.0, 150.0);
        self.rect(px, cx - 260.0, cy, 520.0, 96.0, [12, 13, 18], 0.85 * a);
        self.rect(px, cx - 260.0, cy, 520.0, 6.0, [226, 0, 26], a);
        if a > 0.5 {
            self.text(px, "LAP TIME", cx, cy + 14.0, 26.0, [170, 172, 178], Align::Center);
            self.text(px, &fmt_time(tel.lap_time), cx, cy + 38.0, 52.0, [255, 214, 0], Align::Center);
        }
    }
}
