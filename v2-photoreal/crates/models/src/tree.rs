use crate::geom::MeshBuilder;
use crate::math::{v3, Rng, Vec3};
use crate::textures::{bark_texture, leaves_texture};
use common::{Material, MaterialKind, Mesh};

fn bark() -> Material {
    Material {
        name: "bark".into(),
        base_color: [0.55, 0.5, 0.45, 1.0],
        metallic: 0.0,
        roughness: 0.9,
        emissive: [0.0; 3],
        clearcoat: 0.0,
        kind: MaterialKind::Opaque,
        texture: Some(bark_texture()),
    }
}

fn leaves(tint: [f32; 3], kind: MaterialKind) -> Material {
    Material {
        name: "leaves".into(),
        base_color: [tint[0], tint[1], tint[2], 1.0],
        metallic: 0.0,
        roughness: 0.75,
        emissive: [0.0; 3],
        clearcoat: 0.0,
        kind,
        texture: Some(leaves_texture()),
    }
}

fn card_cluster(b: &mut MeshBuilder, c: Vec3, size: f32, rng: &mut Rng) {
    for k in 0..3 {
        let a = rng.range(0.0, std::f32::consts::PI) + k as f32 * 1.05;
        let tilt = rng.range(-0.5, 0.5);
        let u = v3(a.cos(), a.sin(), 0.0) * (size * 0.5);
        let w = v3(-a.sin() * tilt.sin(), a.cos() * tilt.sin(), tilt.cos()) * (size * 0.5);
        let (p0, p1, p2, p3) = (c - u - w, c + u - w, c + u + w, c - u + w);
        b.add_sheet_quad(p0, p1, p2, p3, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
    }
}

fn in_ellipsoid(rng: &mut Rng, c: Vec3, r: Vec3) -> Vec3 {
    loop {
        let p = v3(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
        let d = p.length_sq();
        if d <= 1.0 && d > 0.25 {
            return c + p * r;
        }
    }
}

/// Normalised tree (height 1). kind 0 broadleaf, 1 Italian cypress, 2 umbrella pine.
pub fn build_tree(kind: u8, seed: u32) -> Mesh {
    let mut rng = Rng::new(seed.wrapping_mul(2654435761).wrapping_add(kind as u32));
    let mut b = MeshBuilder::with_capacity(2_000, 6_000);
    match kind {
        1 => {
            b.begin_material(bark());
            b.add_frustum(v3(0.0, 0.0, -0.05), v3(0.0, 0.0, 0.12), 0.022, 0.016, 7, false, false);
            b.begin_material(leaves([0.55, 0.62, 0.5], MaterialKind::Opaque));
            b.add_ellipsoid(v3(0.0, 0.0, 0.53), v3(0.085, 0.0, 0.0), v3(0.0, 0.085, 0.0), v3(0.0, 0.0, 0.47), 10, 10);
            b.begin_material(leaves([0.6, 0.68, 0.55], MaterialKind::Cutout));
            for _ in 0..22 {
                let p = in_ellipsoid(&mut rng, v3(0.0, 0.0, 0.52), v3(0.1, 0.1, 0.44));
                card_cluster(&mut b, p, 0.13, &mut rng);
            }
        }
        2 => {
            b.begin_material(bark());
            let lean = v3(rng.range(-0.06, 0.06), rng.range(-0.06, 0.06), 0.0);
            b.add_spline_tube(&[v3(0.0, 0.0, -0.05), v3(0.0, 0.0, 0.3) + lean * 0.5, v3(0.0, 0.0, 0.72) + lean], 6, 8, |t| 0.03 - 0.012 * t, false);
            for k in 0..5 {
                let a = k as f32 * 1.3 + rng.range(0.0, 0.6);
                let d = v3(a.cos(), a.sin(), 0.0);
                b.add_frustum(v3(0.0, 0.0, 0.66) + lean, v3(0.0, 0.0, 0.8) + lean + d * 0.22, 0.012, 0.005, 5, false, false);
            }
            b.begin_material(leaves([0.62, 0.7, 0.55], MaterialKind::Opaque));
            b.add_ellipsoid(v3(0.0, 0.0, 0.86) + lean, v3(0.4, 0.0, 0.0), v3(0.0, 0.4, 0.0), v3(0.0, 0.0, 0.1), 6, 14);
            b.begin_material(leaves([0.66, 0.74, 0.58], MaterialKind::Cutout));
            for _ in 0..34 {
                let p = in_ellipsoid(&mut rng, v3(0.0, 0.0, 0.88) + lean, v3(0.46, 0.46, 0.12));
                card_cluster(&mut b, p, 0.2, &mut rng);
            }
        }
        _ => {
            b.begin_material(bark());
            b.add_frustum(v3(0.0, 0.0, -0.05), v3(0.0, 0.0, 0.48), 0.04, 0.024, 8, false, false);
            for k in 0..4 {
                let a = k as f32 * 1.57 + rng.range(-0.3, 0.3);
                let d = v3(a.cos(), a.sin(), 0.0);
                b.add_frustum(v3(0.0, 0.0, 0.4), v3(0.0, 0.0, 0.62) + d * 0.2, 0.016, 0.006, 6, false, false);
            }
            b.begin_material(leaves([0.7, 0.8, 0.62], MaterialKind::Opaque));
            b.add_ellipsoid(v3(0.0, 0.0, 0.66), v3(0.26, 0.0, 0.0), v3(0.0, 0.26, 0.0), v3(0.0, 0.0, 0.25), 8, 12);
            b.begin_material(leaves([0.75, 0.85, 0.66], MaterialKind::Cutout));
            for _ in 0..46 {
                let p = in_ellipsoid(&mut rng, v3(0.0, 0.0, 0.66), v3(0.36, 0.36, 0.33));
                card_cluster(&mut b, p, 0.24, &mut rng);
            }
        }
    }
    b.finish()
}
