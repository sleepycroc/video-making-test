// MotoGP onboard lap of Mugello, rendered in pure Rust (no crates).
// Video frames are piped to ffmpeg; engine audio is synthesized into a WAV.
use std::f64::consts::PI;
use std::io::{BufWriter, Write};
use std::process::{Command, Stdio};

const W: usize = 1280;
const H: usize = 720;
const FPS: f64 = 30.0;
const SEG: f64 = 2.5;
const HW: f64 = 7.0; // half track width (m)
const G: f64 = 9.81;
const WS: usize = 1560; // square world buffer, rotated into the screen for lean
const WC: f64 = 780.0;
const FOC: f64 = 640.0;
const NROWS: usize = 300;
const VTOP: f64 = 101.0; // ~364 km/h
const ALAT: f64 = 15.0; // lateral grip -> ~57 deg lean
const BRK: f64 = 13.5;
const GV: [f64; 6] = [38.0, 52.0, 65.0, 78.0, 91.0, 104.0]; // m/s at 18000 rpm

type Col = [u8; 3];

struct Img {
    w: usize,
    h: usize,
    p: Vec<Col>,
}

impl Img {
    fn new(w: usize, h: usize) -> Img {
        Img { w, h, p: vec![[0, 0, 0]; w * h] }
    }
}

fn mix(a: Col, b: Col, t: f64) -> Col {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f64 + (b[0] as f64 - a[0] as f64) * t) as u8,
        (a[1] as f64 + (b[1] as f64 - a[1] as f64) * t) as u8,
        (a[2] as f64 + (b[2] as f64 - a[2] as f64) * t) as u8,
    ]
}

fn fill_poly(img: &mut Img, pts: &[(f64, f64)], c: Col, a: f64) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    let mut miny = f64::MAX;
    let mut maxy = f64::MIN;
    for p in pts {
        if !p.0.is_finite() || !p.1.is_finite() {
            return;
        }
        miny = miny.min(p.1);
        maxy = maxy.max(p.1);
    }
    let y0 = miny.ceil().max(0.0) as i64;
    let y1 = maxy.floor().min(img.h as f64 - 1.0) as i64;
    for y in y0..=y1 {
        let yf = y as f64;
        let mut xl = f64::MAX;
        let mut xr = f64::MIN;
        for i in 0..n {
            let (ax, ay) = pts[i];
            let (bx, by) = pts[(i + 1) % n];
            if (ay <= yf && by > yf) || (by <= yf && ay > yf) {
                let x = ax + (yf - ay) / (by - ay) * (bx - ax);
                xl = xl.min(x);
                xr = xr.max(x);
            }
        }
        if xl > xr {
            continue;
        }
        let xa = xl.round().max(0.0) as i64;
        let xb = xr.round().min(img.w as f64) as i64;
        let row = y as usize * img.w;
        for x in xa..xb {
            let px = &mut img.p[row + x as usize];
            *px = if a >= 1.0 { c } else { mix(*px, c, a) };
        }
    }
}

fn rect(img: &mut Img, x0: f64, y0: f64, x1: f64, y1: f64, c: Col, a: f64) {
    fill_poly(img, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], c, a);
}

fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64, n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * 2.0 * PI;
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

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
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        ':' => [0, 0x0C, 0x0C, 0, 0x0C, 0x0C, 0],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        _ => [0; 7],
    }
}

fn text_w(s: &str, sc: f64) -> f64 {
    s.chars().count() as f64 * 6.0 * sc - sc
}

fn text(img: &mut Img, s: &str, x: f64, y: f64, sc: f64, c: Col, a: f64) {
    for (i, ch) in s.chars().enumerate() {
        let g = glyph(ch);
        let ox = x + i as f64 * 6.0 * sc;
        for (r, bits) in g.iter().enumerate() {
            for b in 0..5 {
                if bits & (0x10 >> b) != 0 {
                    let px = ox + b as f64 * sc;
                    let py = y + r as f64 * sc;
                    rect(img, px, py, px + sc, py + sc, c, a);
                }
            }
        }
    }
}

struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn hash(i: usize) -> u64 {
    let mut x = (i as u64).wrapping_mul(0x9E3779B97F4A7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58476D1CE4E5B9);
    x ^ (x >> 32)
}

#[derive(Clone, Copy)]
struct Corner {
    name: &'static str,
    start: f64,
    end: f64,
    right: bool,
}

struct Track {
    k: Vec<f64>,
    ks: Vec<f64>,
    v: Vec<f64>,
    line: Vec<f64>,
    len: f64,
    corners: Vec<Corner>,
    boards: Vec<(usize, u8, f64)>, // segment, number, lateral
}

// periodic linear sample of a per-segment table
fn samp(t: &[f64], s: f64) -> f64 {
    let n = t.len();
    let x = (s / SEG).rem_euclid(n as f64);
    let i = x.floor() as usize % n;
    let f = x - x.floor();
    t[i] * (1.0 - f) + t[(i + 1) % n] * f
}

fn build_track() -> Track {
    // Mugello, clockwise. (corner, straight before, turn angle deg (+ = right), radius m)
    // Layout approximated from the circuit map: 5.245 km, 1.141 km main straight, 15 turns.
    let spec: [(&str, f64, f64, f64); 15] = [
        ("SAN DONATO", 740.0, 105.0, 52.0),
        ("LUCO", 70.0, -65.0, 60.0),
        ("POGGIO SECCO", 25.0, 85.0, 55.0),
        ("MATERASSI", 140.0, -55.0, 95.0),
        ("BORGO SAN LORENZO", 40.0, 75.0, 68.0),
        ("CASANOVA", 260.0, 60.0, 115.0),
        ("SAVELLI", 30.0, -75.0, 95.0),
        ("ARRABBIATA 1", 300.0, 95.0, 165.0),
        ("ARRABBIATA 2", 110.0, 75.0, 140.0),
        ("SCARPERIA", 210.0, 85.0, 62.0),
        ("PALAGIO", 30.0, -95.0, 72.0),
        ("CORRENTAIO", 260.0, 115.0, 55.0),
        ("BIONDETTI", 260.0, -45.0, 85.0),
        ("BIONDETTI", 25.0, 55.0, 85.0),
        ("BUCINE", 210.0, 165.0, 78.0),
    ];
    let mut k: Vec<f64> = Vec::new();
    let mut corners = Vec::new();
    for &(name, st, ang, r) in spec.iter() {
        for _ in 0..(st / SEG) as usize {
            k.push(0.0);
        }
        let arc = ang.abs().to_radians() * r;
        let n = (arc / SEG).max(4.0) as usize;
        let start = k.len() as f64 * SEG;
        let w: Vec<f64> = (0..n)
            .map(|i| {
                let x = (i as f64 + 0.5) / n as f64;
                (x / 0.25).min(1.0).min((1.0 - x) / 0.25)
            })
            .collect();
        let sum: f64 = w.iter().sum();
        let scale = ang.to_radians() / (sum * SEG);
        for wi in w {
            k.push(wi * scale);
        }
        corners.push(Corner { name, start, end: k.len() as f64 * SEG, right: ang > 0.0 });
    }
    for _ in 0..(420.0 / SEG) as usize {
        k.push(0.0);
    }
    let n = k.len();
    let len = n as f64 * SEG;
    // smoothed curvature for line/lean
    let ks: Vec<f64> = (0..n)
        .map(|i| {
            let mut s = 0.0;
            for d in -8i64..=8 {
                s += k[((i as i64 + d).rem_euclid(n as i64)) as usize];
            }
            s / 17.0
        })
        .collect();
    // speed profile (3 laps to make it periodic)
    let vlim = |kk: f64| -> f64 {
        if kk.abs() < 1e-6 {
            VTOP
        } else {
            (ALAT / kk.abs()).sqrt().min(VTOP)
        }
    };
    let mut v: Vec<f64> = (0..3 * n).map(|i| vlim(ks[i % n])).collect();
    for i in 1..3 * n {
        let vp = v[i - 1];
        let a = (11.0 * (1.0 - vp / 108.0)).max(0.4);
        v[i] = v[i].min((vp * vp + 2.0 * a * SEG).sqrt());
    }
    for i in (0..3 * n - 1).rev() {
        let vn = v[i + 1];
        v[i] = v[i].min((vn * vn + 2.0 * BRK * SEG).sqrt());
    }
    let v: Vec<f64> = v[n..2 * n].to_vec();
    // racing line: outside - apex - outside
    let kat = |i: i64| ks[(i.rem_euclid(n as i64)) as usize];
    let raw: Vec<f64> = (0..n as i64)
        .map(|i| -0.72 * (110.0 * (kat(i + 28) - 2.0 * kat(i + 4) + kat(i - 24))).tanh())
        .collect();
    let line: Vec<f64> = (0..n as i64)
        .map(|i| {
            let mut s = 0.0;
            for d in -12..=12 {
                s += raw[((i + d).rem_euclid(n as i64)) as usize];
            }
            s / 25.0
        })
        .collect();
    // braking boards before corners that need real braking
    let mut boards = Vec::new();
    for c in &corners {
        let vin = samp(&v, c.start - 150.0);
        let vmin = (0..((c.end - c.start) / SEG) as usize)
            .map(|i| samp(&v, c.start + i as f64 * SEG))
            .fold(f64::MAX, f64::min);
        if vin - vmin > 18.0 {
            let side = if c.right { -(HW + 5.0) } else { HW + 5.0 };
            for (d, num) in [(300.0, 3u8), (200.0, 2), (100.0, 1)] {
                let s = c.start - d;
                if s > 0.0 {
                    boards.push(((s / SEG) as usize, num, side));
                }
            }
        }
    }
    Track { k, ks, v, line, len, corners, boards }
}

fn elev(s: f64, len: f64) -> f64 {
    let a = 2.0 * PI * s / len;
    9.0 * (2.0 * a + 0.5).sin() + 5.0 * (5.0 * a + 1.3).sin() + 2.0 * (11.0 * a).sin()
}

struct Row {
    s: f64,
    th: f64,
    x: f64,
    z: f64,
    y: f64,
    idx: usize,
}

struct Rival {
    col: Col,
    suit: Col,
    base: f64,
    rate: f64,
    off: f64,
}

fn write_wav(path: &str, sr: u32, data: &[i16]) {
    let mut f = BufWriter::new(std::fs::File::create(path).unwrap());
    let bytes = (data.len() * 2) as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + bytes).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&sr.to_le_bytes()).unwrap();
    f.write_all(&(sr * 2).to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&bytes.to_le_bytes()).unwrap();
    for s in data {
        f.write_all(&s.to_le_bytes()).unwrap();
    }
}

fn fmt_time(t: f64) -> String {
    let m = (t / 60.0).floor() as u32;
    let s = t - m as f64 * 60.0;
    format!("{}:{:06.3}", m, s)
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "mugello_onboard.mp4".into());
    let tr = build_track();
    let n = tr.k.len();
    let len = tr.len;
    eprintln!("track length {:.0} m, {} corners", len, tr.corners.len());

    // ---- simulate the lap: s(t) per frame (unwrapped)
    let mut traj = vec![0.0f64];
    let mut s = 0.0;
    let mut lap_time = 0.0;
    let mut t = 0.0;
    let sub = 8;
    loop {
        for _ in 0..sub {
            s += samp(&tr.v, s) / (FPS * sub as f64);
        }
        t += 1.0 / FPS;
        traj.push(s);
        if lap_time == 0.0 && s >= len {
            lap_time = t;
        }
        if lap_time > 0.0 && t > lap_time + 8.0 {
            break;
        }
    }
    let frames = ((lap_time + 3.0) * FPS) as usize;
    eprintln!("lap time {} -> {} frames", fmt_time(lap_time), frames);
    let s_at = |t: f64| -> f64 {
        let x = (t * FPS).clamp(0.0, (traj.len() - 2) as f64);
        let i = x.floor() as usize;
        traj[i] + (traj[i + 1] - traj[i]) * (x - i as f64)
    };

    // ---- per-frame engine state
    let mut gear = 6usize;
    let mut rpm_f = vec![0.0; frames];
    let mut thr_f = vec![0.0; frames];
    let mut gear_f = vec![0usize; frames];
    let mut shift_f = vec![false; frames];
    for f in 0..frames {
        let sc = traj[f];
        let v = samp(&tr.v, sc);
        let vn = samp(&tr.v, traj[f + 1]);
        let accel = vn >= v - 0.02;
        let mut shifted = false;
        if 18000.0 * v / GV[gear - 1] > 17400.0 && gear < 6 {
            gear += 1;
            shifted = true;
        }
        while gear > 1 && 18000.0 * v / GV[gear - 2] < 15800.0 && !accel {
            gear -= 1;
        }
        while gear > 1 && 18000.0 * v / GV[gear - 1] < 6500.0 {
            gear -= 1;
        }
        rpm_f[f] = (18000.0 * v / GV[gear - 1]).clamp(5500.0, 18200.0);
        thr_f[f] = if accel { 1.0 } else { 0.0 };
        gear_f[f] = gear;
        shift_f[f] = shifted;
    }

    // ---- audio synthesis
    let sr = 44100u32;
    let ns = (frames as f64 / FPS * sr as f64) as usize;
    let mut audio = Vec::with_capacity(ns);
    let mut rng = Rng(0x1234_5678_9abc_def1);
    let (mut ph, mut wind, mut thr_s, mut pop, mut cut) = (0.0f64, 0.0f64, 1.0f64, 0.0f64, 0.0f64);
    let (mut lp, mut rpm_s) = (0.0f64, rpm_f[0]);
    let orders = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];
    let amps = [0.55, 1.0, 0.5, 0.45, 0.3, 0.22, 0.15, 0.1, 0.06];
    let mut last_f = usize::MAX;
    for i in 0..ns {
        let tt = i as f64 / sr as f64;
        let fx = (tt * FPS).min(frames as f64 - 1.001);
        let fi = fx as usize;
        let fr = fx - fi as f64;
        let rpm = rpm_f[fi] * (1.0 - fr) + rpm_f[(fi + 1).min(frames - 1)] * fr;
        rpm_s += (rpm - rpm_s) * 0.002;
        thr_s += (thr_f[fi] - thr_s) * 0.0015;
        if fi != last_f {
            last_f = fi;
            if shift_f[fi] {
                cut = 0.045;
            }
        }
        let v = samp(&tr.v, traj[fi]);
        let f0 = rpm_s / 60.0 * 2.0;
        ph += 2.0 * PI * f0 / sr as f64;
        let mut e = 0.0;
        for (k2, (o, a)) in orders.iter().zip(amps.iter()).enumerate() {
            e += a * (o * ph + k2 as f64).sin();
        }
        let mut gate = 0.3 + 0.7 * thr_s;
        if cut > 0.0 {
            cut -= 1.0 / sr as f64;
            gate *= 0.15;
        }
        e = (e * 0.9 * gate).tanh();
        let nz = rng.f() - 0.5;
        wind += (nz - wind) * 0.08;
        if thr_s < 0.35 && rng.f() < 0.00025 {
            pop = if rng.f() < 0.5 { 1.0 } else { -1.0 };
        }
        pop *= 0.985;
        let raw = 0.55 * e + wind * 1.6 * (v / 100.0).powi(2) + pop * (0.6 * (rng.f() - 0.3));
        lp += (raw - lp) * 0.6;
        audio.push((lp.clamp(-1.0, 1.0) * 26000.0) as i16);
    }
    let wav = format!("{}.wav", out);
    write_wav(&wav, sr, &audio);

    // ---- video
    let mut ff = Command::new("ffmpeg")
        .args([
            "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1280x720", "-r", "30", "-i", "-", "-i",
            &wav, "-c:v", "libx264", "-preset", "fast", "-crf", "19", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k",
            "-shortest", "-movflags", "+faststart", &out,
        ])
        .stdin(Stdio::piped())
        .spawn()
        .expect("ffmpeg not found");
    let mut pipe = BufWriter::new(ff.stdin.take().unwrap());

    let rivals = [
        Rival { col: [200, 18, 24], suit: [120, 10, 14], base: 1.0, rate: 0.011, off: -1.5 },
        Rival { col: [240, 110, 10], suit: [40, 40, 45], base: 1.8, rate: 0.016, off: 1.7 },
        Rival { col: [25, 55, 170], suit: [15, 25, 80], base: 3.0, rate: 0.019, off: -1.9 },
    ];

    let mut world = Img::new(WS, WS);
    let mut screen = Img::new(W, H);
    let mut prev = vec![[0u8; 3]; W * H];
    let vign: Vec<f64> = (0..W * H)
        .map(|i| {
            let x = (i % W) as f64 / W as f64 - 0.5;
            let y = (i / W) as f64 / H as f64 - 0.45;
            1.0 - 0.55 * (x * x + y * y).powf(1.3)
        })
        .collect();
    let fog: Col = [178, 196, 212];
    let mut lean = 0.0f64;
    let mut frng = Rng(0xdead_beef_cafe_f00d);
    let mut heading_cam = 0.0f64;
    let mut last_s = 0.0f64;

    for f in 0..frames {
        let t = f as f64 / FPS;
        let s_cam = traj[f];
        heading_cam += samp(&tr.k, s_cam) * (s_cam - last_s);
        last_s = s_cam;
        let v = samp(&tr.v, s_cam);
        let lean_t = (v * v * samp(&tr.ks, s_cam) / G).atan();
        lean += (lean_t - lean) * 0.22;
        let roll = lean * 0.9;
        let cam_lat = samp(&tr.line, s_cam) * HW;
        let yaw = ((samp(&tr.line, s_cam + 4.0) - samp(&tr.line, s_cam - 4.0)) * HW / 8.0).atan();
        let cam_y = elev(s_cam, len) + 1.0 - 0.25 * lean.abs();
        let slope = (elev(s_cam + 6.0, len) - elev(s_cam - 6.0, len)) / 12.0;
        let (cyw, syw) = (yaw.cos(), yaw.sin());

        // rows ahead
        let mut rows: Vec<Row> = Vec::with_capacity(NROWS + 1);
        let (mut th, mut x, mut z, mut sp) = (0.0f64, 0.0f64, 0.0f64, s_cam);
        let first = s_cam + 1.0;
        let mut st = first;
        for r in 0..NROWS {
            if r > 0 {
                st = ((first / SEG).floor() + r as f64) * SEG;
            }
            let ds = st - sp;
            let kk = samp(&tr.k, sp + ds * 0.5);
            let thm = th + kk * ds * 0.5;
            x += thm.sin() * ds;
            z += thm.cos() * ds;
            th += kk * ds;
            sp = st;
            rows.push(Row { s: st, th, x, z, y: elev(st, len), idx: ((st / SEG).floor() as usize) % n });
        }
        let proj = |r: &Row, l: f64, h: f64| -> Option<(f64, f64, f64)> {
            let wx = r.x + l * r.th.cos() - cam_lat;
            let wz = r.z - l * r.th.sin();
            let xc = wx * cyw - wz * syw;
            let zc = wx * syw + wz * cyw;
            if zc < 0.4 {
                return None;
            }
            let yr = r.y + h - cam_y - slope * zc;
            Some((WC + FOC * xc / zc, WC - FOC * yr / zc, zc))
        };

        // sky + distant Tuscan hills
        let hy = WC + FOC * slope;
        for y in 0..WS {
            let yf = y as f64;
            let c = if yf < hy {
                let tt = (yf / hy.max(1.0)).clamp(0.0, 1.0);
                mix([58, 108, 186], [176, 200, 224], tt.powf(1.6))
            } else {
                [96, 132, 78]
            };
            let row = &mut world.p[y * WS..(y + 1) * WS];
            row.fill(c);
        }
        for xpx in 0..WS {
            let ang = heading_cam + yaw + ((xpx as f64 - WC) / FOC).atan();
            let h1 = FOC * (0.05 + 0.03 * (2.0 * ang).sin() + 0.02 * (5.0 * ang + 1.0).sin() + 0.008 * (13.0 * ang).sin());
            let h2 = FOC * (0.025 + 0.02 * (3.0 * ang + 2.0).sin() + 0.01 * (9.0 * ang).sin());
            let y1 = (hy - h1).max(0.0) as usize;
            let y2 = (hy - h2).max(0.0) as usize;
            let ye = (hy.max(0.0) as usize).min(WS);
            for y in y1.min(ye)..ye {
                world.p[y * WS + xpx] = mix([118, 146, 150], [150, 172, 182], (y as f64 - y1 as f64) / (ye - y1).max(1) as f64);
            }
            for y in y2.min(ye)..ye {
                world.p[y * WS + xpx] = [88, 118, 86];
            }
        }

        // rival placement
        let mut rival_at: Vec<(usize, f64, usize)> = Vec::new(); // row j, frac, rival index
        let mut rival_ds = Vec::new();
        for (ri, rv) in rivals.iter().enumerate() {
            let d = rv.base - rv.rate * t;
            let sr_ = s_at(t + d);
            let ds = sr_ - s_cam;
            rival_ds.push(sr_);
            if ds > 2.0 && ds < rows[NROWS - 2].s - s_cam {
                let j = rows.iter().position(|r| r.s > sr_).unwrap_or(1).max(1) - 1;
                let fr = (sr_ - rows[j].s) / (rows[j + 1].s - rows[j].s);
                rival_at.push((j, fr, ri));
            }
        }

        // painter: far to near
        for j in (0..NROWS - 1).rev() {
            let r0 = &rows[j];
            let r1 = &rows[j + 1];
            let idx = r0.idx;
            let fz = ((r0.z / 650.0).min(1.0)).powf(1.2) * 0.8;
            let stripe = (idx / 4) % 2 == 0;
            let band = |img: &mut Img, l0: f64, l1: f64, h0: f64, h1: f64, c: Col, vertical: bool| {
                let pts = if vertical {
                    [proj(r0, l0, h0), proj(r0, l0, h1), proj(r1, l0, h1), proj(r1, l0, h0)]
                } else {
                    [proj(r0, l0, h0), proj(r0, l1, h0), proj(r1, l1, h1), proj(r1, l0, h1)]
                };
                if pts.iter().all(|p| p.is_some()) {
                    let q: Vec<(f64, f64)> = pts.iter().map(|p| (p.unwrap().0, p.unwrap().1)).collect();
                    fill_poly(img, &q, mix(c, fog, fz), 1.0);
                }
            };
            let grass = if stripe { [74, 128, 52] } else { [64, 116, 45] };
            band(&mut world, -160.0, 160.0, 0.0, 0.0, grass, false);
            band(&mut world, -(HW + 15.0), HW + 15.0, 0.0, 0.0, if stripe { [205, 186, 146] } else { [196, 177, 138] }, false);
            band(&mut world, -(HW + 3.5), HW + 3.5, 0.0, 0.0, [64, 132, 74], false);
            let asph = if (idx / 2) % 2 == 0 { [92, 94, 98] } else { [86, 88, 92] };
            band(&mut world, -HW, HW, 0.0, 0.0, asph, false);
            let ln = tr.line[idx] * HW;
            band(&mut world, ln - 0.8, ln + 0.8, 0.0, 0.0, [74, 76, 80], false);
            band(&mut world, -HW, -HW + 0.25, 0.0, 0.0, [235, 235, 235], false);
            band(&mut world, HW - 0.25, HW, 0.0, 0.0, [235, 235, 235], false);
            if tr.ks[idx].abs() > 0.003 {
                let c = if idx % 2 == 0 { [215, 30, 30] } else { [240, 240, 240] };
                band(&mut world, -HW - 1.3, -HW, 0.0, 0.0, c, false);
                band(&mut world, HW, HW + 1.3, 0.0, 0.0, c, false);
            }
            // start/finish checkered line
            if idx == 0 {
                for cell in 0..14 {
                    let l0 = -HW + cell as f64;
                    let c = if cell % 2 == 0 { [245, 245, 245] } else { [20, 20, 20] };
                    band(&mut world, l0, l0 + 1.0, 0.0, 0.0, c, false);
                }
            }
            let s_lap = (r0.s).rem_euclid(len);
            let main_straight = s_lap < 380.0 || s_lap > len - 400.0;
            if main_straight {
                // grandstand (left) with crowd, pit wall + garages (right)
                let tiers: [Col; 4] = [[200, 40, 40], [230, 200, 40], [40, 90, 200], [230, 230, 230]];
                for tier in 0..6 {
                    let hh = hash(idx * 7 + tier);
                    let c = mix([70, 70, 75], tiers[(hh % 4) as usize], 0.55);
                    band(&mut world, -(HW + 18.0 + tier as f64 * 2.0), 0.0, tier as f64 * 1.6, tier as f64 * 1.6 + 1.6, c, true);
                }
                band(&mut world, -(HW + 30.0), 0.0, 9.6, 13.0, [210, 212, 215], true);
                band(&mut world, HW + 30.0, 0.0, 0.0, 9.0, if idx % 4 == 0 { [60, 62, 70] } else { [215, 215, 220] }, true);
                band(&mut world, HW + 4.0, 0.0, 0.0, 1.2, if (idx / 3) % 2 == 0 { [230, 230, 230] } else { [30, 120, 200] }, true);
            } else {
                // air fence / tyre wall
                band(&mut world, -(HW + 15.0), 0.0, 0.0, 1.4, if (idx / 4) % 2 == 0 { [30, 90, 170] } else { [235, 235, 235] }, true);
                band(&mut world, HW + 15.0, 0.0, 0.0, 1.4, if (idx / 4) % 2 == 0 { [30, 90, 170] } else { [235, 235, 235] }, true);
            }

            // sprites on this row: trees, boards
            let hh = hash(idx);
            if !main_straight && hh % 5 == 0 {
                let side = if (hh >> 8) % 2 == 0 { -1.0 } else { 1.0 };
                let l = side * (HW + 22.0 + ((hh >> 12) % 60) as f64);
                if let Some((sx, sy, zc)) = proj(r0, l, 0.0) {
                    let ppm = FOC / zc;
                    if (hh >> 20) % 3 == 0 {
                        // umbrella pine
                        rect(&mut world, sx - 0.25 * ppm, sy - 6.0 * ppm, sx + 0.25 * ppm, sy, mix([80, 60, 40], fog, fz), 1.0);
                        let e = ellipse(sx, sy - 7.5 * ppm, 4.5 * ppm, 2.2 * ppm, 18);
                        fill_poly(&mut world, &e, mix([46, 84, 40], fog, fz), 1.0);
                    } else {
                        // cypress
                        let hgt = 10.0 + ((hh >> 4) % 6) as f64;
                        let e = ellipse(sx, sy - hgt * 0.5 * ppm, 1.2 * ppm, hgt * 0.5 * ppm, 18);
                        fill_poly(&mut world, &e, mix([34, 62, 36], fog, fz), 1.0);
                    }
                }
            }
            for &(bidx, num, side) in tr.boards.iter() {
                if bidx == idx {
                    if let Some((sx, sy, zc)) = proj(r0, side, 0.0) {
                        let ppm = FOC / zc;
                        rect(&mut world, sx - 0.05 * ppm, sy - 0.6 * ppm, sx + 0.05 * ppm, sy, [60, 60, 60], 1.0);
                        rect(&mut world, sx - 0.9 * ppm, sy - 2.2 * ppm, sx + 0.9 * ppm, sy - 0.6 * ppm, mix([245, 245, 245], fog, fz), 1.0);
                        let sc = 0.18 * ppm;
                        let ns_ = format!("{}", num);
                        text(&mut world, &ns_, sx - text_w(&ns_, sc) / 2.0, sy - 2.05 * ppm, sc, [20, 20, 20], 1.0);
                    }
                }
            }
            // rivals
            for &(rj, fr, ri) in rival_at.iter() {
                if rj != j {
                    continue;
                }
                let rv = &rivals[ri];
                let sr_ = rival_ds[ri];
                let lat = samp(&tr.line, sr_) * HW + rv.off;
                let row = Row {
                    s: sr_,
                    th: r0.th + (r1.th - r0.th) * fr,
                    x: r0.x + (r1.x - r0.x) * fr,
                    z: r0.z + (r1.z - r0.z) * fr,
                    y: elev(sr_, len),
                    idx: 0,
                };
                if let Some((sx, sy, zc)) = proj(&row, lat, 0.0) {
                    let ppm = FOC / zc;
                    let vr = samp(&tr.v, sr_);
                    let ph_ = (vr * vr * samp(&tr.ks, sr_) / G).atan();
                    let (c, sn) = (ph_.cos(), ph_.sin());
                    let tf = |u: f64, w: f64| -> (f64, f64) {
                        let u2 = u * c + w * sn;
                        let w2 = -u * sn + w * c;
                        (sx + u2 * ppm, sy - w2 * ppm)
                    };
                    let poly = |img: &mut Img, p: &[(f64, f64)], col: Col| {
                        let q: Vec<(f64, f64)> = p.iter().map(|&(u, w)| tf(u, w)).collect();
                        fill_poly(img, &q, mix(col, fog, fz), 1.0);
                    };
                    let hang = 0.28 * ph_.signum() * (ph_.abs() / 0.9).min(1.0);
                    // shadow
                    let sh: Vec<(f64, f64)> = ellipse(sx, sy, 0.5 * ppm, 0.08 * ppm, 12);
                    fill_poly(&mut world, &sh, [30, 30, 30], 0.5);
                    poly(&mut world, &[(-0.11, 0.0), (0.11, 0.0), (0.11, 0.62), (-0.11, 0.62)], [18, 18, 18]);
                    poly(&mut world, &[(-0.26, 0.5), (0.26, 0.5), (0.2, 0.82), (-0.2, 0.82)], rv.col);
                    poly(&mut world, &[(-0.07, 0.66), (0.07, 0.66), (0.07, 0.71), (-0.07, 0.71)], [255, 40, 40]);
                    let b = hang;
                    poly(&mut world, &[(b - 0.3, 0.62), (b + 0.3, 0.62), (b + 0.24, 1.02), (b - 0.24, 1.02)], rv.suit);
                    poly(&mut world, &[(b - 0.2, 0.92), (b + 0.2, 0.92), (b + 0.17, 1.08), (b - 0.17, 1.08)], rv.col);
                    let hc = tf(b * 1.3, 1.17);
                    let e = ellipse(hc.0, hc.1, 0.15 * ppm, 0.14 * ppm, 16);
                    fill_poly(&mut world, &e, mix([240, 240, 240], fog, fz), 1.0);
                    let e2 = ellipse(hc.0, hc.1, 0.05 * ppm, 0.14 * ppm, 10);
                    fill_poly(&mut world, &e2, mix(rv.col, fog, fz), 1.0);
                }
            }
        }

        // rotate world into screen (camera lean), with engine vibration
        let shake = (v / 100.0) * 1.4;
        let shx = (frng.f() - 0.5) * 2.0 * shake;
        let shy = (frng.f() - 0.5) * 2.0 * shake;
        let (cr, sr2) = (roll.cos(), roll.sin());
        let (pcx, pcy) = (640.0 + shx, 300.0 + shy);
        for y in 0..H {
            for x in 0..W {
                let dx = x as f64 - pcx;
                let dy = y as f64 - pcy;
                let wx = (dx * cr - dy * sr2 + WC).clamp(0.0, (WS - 2) as f64);
                let wy = (dx * sr2 + dy * cr + WC).clamp(0.0, (WS - 2) as f64);
                let (ix, iy) = (wx as usize, wy as usize);
                let (fx, fy) = (wx - ix as f64, wy - iy as f64);
                let p00 = world.p[iy * WS + ix];
                let p10 = world.p[iy * WS + ix + 1];
                let p01 = world.p[(iy + 1) * WS + ix];
                let p11 = world.p[(iy + 1) * WS + ix + 1];
                let i = y * W + x;
                let mut o = [0u8; 3];
                for ch in 0..3 {
                    let a = p00[ch] as f64 * (1.0 - fx) + p10[ch] as f64 * fx;
                    let b = p01[ch] as f64 * (1.0 - fx) + p11[ch] as f64 * fx;
                    let val = a * (1.0 - fy) + b * fy;
                    // motion blur with previous frame, then vignette
                    let blended = if f == 0 { val } else { val * 0.72 + prev[i][ch] as f64 * 0.28 };
                    o[ch] = blended.clamp(0.0, 255.0) as u8;
                }
                prev[i] = o;
                let vg = vign[i];
                screen.p[i] = [(o[0] as f64 * vg) as u8, (o[1] as f64 * vg) as u8, (o[2] as f64 * vg) as u8];
            }
        }

        // ---- cockpit (fixed to the bike)
        let cs = ((frng.f() - 0.5) * shake * 0.8, (frng.f() - 0.5) * shake * 0.8);
        let m = |p: &[(f64, f64)], mirror: bool| -> Vec<(f64, f64)> {
            p.iter()
                .map(|&(x, y)| (if mirror { W as f64 - x } else { x } + cs.0, y + cs.1))
                .collect()
        };
        let sc = &mut screen;
        fill_poly(sc, &m(&[(300.0, 720.0), (370.0, 470.0), (520.0, 412.0), (760.0, 412.0), (910.0, 470.0), (980.0, 720.0)], false), [20, 30, 42], 0.32);
        fill_poly(sc, &m(&[(520.0, 412.0), (760.0, 412.0), (764.0, 418.0), (516.0, 418.0)], false), [10, 10, 12], 0.7);
        for mir in [false, true] {
            fill_poly(sc, &m(&[(0.0, 720.0), (0.0, 600.0), (150.0, 566.0), (310.0, 552.0), (372.0, 600.0), (335.0, 720.0)], mir), [24, 24, 28], 1.0);
            fill_poly(sc, &m(&[(0.0, 640.0), (0.0, 612.0), (150.0, 578.0), (300.0, 566.0), (308.0, 580.0), (150.0, 596.0)], mir), [150, 25, 70], 1.0);
            // clip-on + grip + glove
            fill_poly(sc, &m(&[(400.0, 626.0), (165.0, 676.0), (172.0, 706.0), (406.0, 656.0)], mir), [44, 44, 48], 1.0);
            let gc = (if mir { W as f64 - 205.0 } else { 205.0 } + cs.0, 688.0 + cs.1);
            fill_poly(sc, &ellipse(gc.0, gc.1, 78.0, 44.0, 24), [18, 18, 20], 1.0);
            fill_poly(sc, &ellipse(gc.0, gc.1 - 10.0, 52.0, 16.0, 18), [150, 25, 70], 1.0);
        }
        // brake lever (right)
        fill_poly(sc, &m(&[(890.0, 622.0), (1120.0, 640.0), (1120.0, 648.0), (892.0, 632.0)], false), [175, 175, 180], 1.0);
        // tank / top yoke
        fill_poly(sc, &m(&[(335.0, 720.0), (380.0, 600.0), (470.0, 560.0), (810.0, 560.0), (900.0, 600.0), (945.0, 720.0)], false), [30, 30, 34], 1.0);
        // dashboard
        let (dx0, dy0) = (515.0 + cs.0, 572.0 + cs.1);
        rect(sc, dx0 - 4.0, dy0 - 4.0, dx0 + 254.0, dy0 + 124.0, [70, 70, 74], 1.0);
        rect(sc, dx0, dy0, dx0 + 250.0, dy0 + 120.0, [6, 8, 10], 1.0);
        let rpm = rpm_f[f];
        let lit = ((rpm - 5000.0) / 13000.0 * 24.0).clamp(0.0, 24.0) as usize;
        let flash = rpm > 17000.0 && (f / 2) % 2 == 0;
        for i in 0..24 {
            let c: Col = if flash {
                [60, 140, 255]
            } else if i < lit {
                if i < 14 {
                    [40, 220, 70]
                } else if i < 20 {
                    [250, 210, 30]
                } else {
                    [250, 40, 40]
                }
            } else {
                [30, 34, 36]
            };
            let x0 = dx0 + 8.0 + i as f64 * 9.8;
            rect(sc, x0, dy0 + 8.0, x0 + 7.5, dy0 + 22.0, c, 1.0);
        }
        let spd = format!("{}", (v * 3.6).round() as i64);
        text(sc, &spd, dx0 + 150.0 - text_w(&spd, 6.0), dy0 + 38.0, 6.0, [240, 240, 240], 1.0);
        text(sc, "KM/H", dx0 + 100.0, dy0 + 90.0, 2.0, [150, 150, 150], 1.0);
        let gs = format!("{}", gear_f[f]);
        text(sc, &gs, dx0 + 180.0, dy0 + 32.0, 9.0, [250, 210, 30], 1.0);
        let rp = format!("{}", (rpm / 100.0).round() as i64 * 100);
        text(sc, &rp, dx0 + 10.0, dy0 + 104.0, 1.5, [120, 200, 255], 1.0);

        // ---- broadcast HUD
        let lap_t = t.min(lap_time);
        rect(sc, 30.0, 30.0, 440.0, 120.0, [14, 14, 18], 0.75);
        rect(sc, 30.0, 30.0, 38.0, 120.0, [220, 20, 30], 1.0);
        text(sc, "MUGELLO", 52.0, 42.0, 3.0, [255, 255, 255], 1.0);
        text(sc, "LAP 1/1", 300.0, 42.0, 3.0, [200, 200, 200], 1.0);
        text(sc, &fmt_time(lap_t), 52.0, 76.0, 4.5, if t >= lap_time { [250, 210, 30] } else { [255, 255, 255] }, 1.0);
        let s_lap = s_cam.rem_euclid(len);
        if t < lap_time {
            if let Some(c) = tr.corners.iter().find(|c| s_lap > c.start - 140.0 && s_lap < c.end + 30.0) {
                let w_ = text_w(c.name, 3.0) + 30.0;
                rect(sc, 30.0, 128.0, 30.0 + w_, 164.0, [250, 210, 30], 0.9);
                text(sc, c.name, 45.0, 136.0, 3.0, [15, 15, 15], 1.0);
            }
        }
        rect(sc, 1000.0, 30.0, 1250.0, 120.0, [14, 14, 18], 0.75);
        text(sc, &spd, 1170.0 - text_w(&spd, 6.0), 42.0, 6.0, [255, 255, 255], 1.0);
        text(sc, "KM/H", 1180.0, 70.0, 2.0, [200, 200, 200], 1.0);
        let ls = format!("LEAN {}", (lean.abs().to_degrees()).round() as i64);
        text(sc, &ls, 1015.0, 96.0, 2.0, [250, 210, 30], 1.0);
        let gl = format!("GEAR {}", gear_f[f]);
        text(sc, &gl, 1150.0, 96.0, 2.0, [200, 200, 200], 1.0);

        if t < 4.0 {
            let a = if t < 3.0 { 0.85 } else { 0.85 * (4.0 - t) };
            rect(sc, 240.0, 250.0, 1040.0, 400.0, [10, 10, 14], a);
            rect(sc, 240.0, 250.0, 1040.0, 258.0, [220, 20, 30], a);
            let t1 = "MOTOGP ONBOARD";
            text(sc, t1, 640.0 - text_w(t1, 7.0) / 2.0, 280.0, 7.0, [255, 255, 255], a);
            let t2 = "AUTODROMO DEL MUGELLO - FLYING LAP";
            text(sc, t2, 640.0 - text_w(t2, 3.0) / 2.0, 350.0, 3.0, [250, 210, 30], a);
        }
        if t >= lap_time {
            rect(sc, 340.0, 250.0, 940.0, 400.0, [10, 10, 14], 0.85);
            for cx in 0..30 {
                let c = if cx % 2 == 0 { [255, 255, 255] } else { [10, 10, 10] };
                rect(sc, 340.0 + cx as f64 * 20.0, 250.0, 360.0 + cx as f64 * 20.0, 260.0, c, 1.0);
            }
            let t1 = "CHEQUERED FLAG";
            text(sc, t1, 640.0 - text_w(t1, 5.0) / 2.0, 285.0, 5.0, [255, 255, 255], 1.0);
            let t2 = format!("LAP {}", fmt_time(lap_time));
            text(sc, &t2, 640.0 - text_w(&t2, 5.0) / 2.0, 340.0, 5.0, [250, 210, 30], 1.0);
        }

        let mut buf = Vec::with_capacity(W * H * 3);
        for p in &screen.p {
            buf.extend_from_slice(p);
        }
        pipe.write_all(&buf).unwrap();
        if f % 300 == 0 {
            eprintln!("frame {}/{}", f, frames);
        }
    }
    drop(pipe);
    let st = ff.wait().unwrap();
    std::fs::remove_file(&wav).ok();
    eprintln!("done: {} ({})", out, st);
}
