mod bike;
mod cockpit;
mod geom;
mod materials;
mod math;
mod rider;
mod textures;
mod tree;

pub use cockpit::{CAMERA_HFOV_DEG, CAMERA_MOUNT, CAMERA_PITCH_DOWN_DEG};
use common::{Mesh, Team, TextureSet};

pub fn cockpit(team: Team) -> Mesh {
    cockpit::build_cockpit(team)
}

pub fn player_hands() -> Mesh {
    cockpit::build_player_hands()
}

pub fn bike(team: Team, number: u32) -> Mesh {
    bike::build_bike(team, number)
}

pub fn rider(team: Team, number: u32, hang_off: f32, tuck: f32) -> Mesh {
    rider::build_rider(team, number, hang_off, tuck)
}

pub fn tree(kind: u8, seed: u32) -> Mesh {
    tree::build_tree(kind, seed)
}

pub fn textures() -> Vec<TextureSet> {
    textures::generate_all_textures()
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::MaterialKind;

    fn check(m: &Mesh, what: &str) {
        assert!(!m.indices.is_empty(), "{what}: empty");
        assert_eq!(m.positions.len(), m.normals.len(), "{what}: normals");
        assert_eq!(m.positions.len(), m.uvs.len(), "{what}: uvs");
        assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()), "{what}: index range");
        for n in &m.normals {
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((l - 1.0).abs() < 1e-3, "{what}: normal length {l}");
        }
        assert!(m.positions.iter().flatten().all(|v| v.is_finite()), "{what}: NaN");
        let mut covered = 0u32;
        for s in &m.submeshes {
            assert_eq!(s.first_index, covered, "{what}: submesh gap");
            covered += s.index_count;
        }
        assert_eq!(covered as usize, m.indices.len(), "{what}: submesh coverage");
    }

    #[test]
    fn meshes_are_well_formed() {
        for team in [Team::DucatiLenovo, Team::Ktm, Team::Aprilia, Team::Yamaha, Team::Honda, Team::Vr46] {
            check(&cockpit(team), "cockpit");
            check(&bike(team, 63), "bike");
            for (h, t) in [(-1.0, 0.0), (0.0, 1.0), (1.0, 0.5)] {
                check(&rider(team, 93, h, t), "rider");
            }
        }
        check(&player_hands(), "hands");
        for k in 0..3 {
            check(&tree(k, 7), "tree");
        }
    }

    #[test]
    fn cockpit_has_screen_and_glass() {
        let c = cockpit(Team::DucatiLenovo);
        let screens = c.submeshes.iter().filter(|s| s.material.kind == MaterialKind::DashScreen).count();
        let glass = c.submeshes.iter().filter(|s| matches!(s.material.kind, MaterialKind::Glass { .. })).count();
        assert_eq!(screens, 1);
        assert!(glass >= 1);
    }

    #[test]
    fn textures_complete() {
        let t = textures();
        for name in [
            "asphalt", "asphalt_rubber", "grass", "gravel", "concrete", "kerb", "paint_green", "carbon", "leaves", "bark",
            "tyre_wall", "air_fence", "crowd",
        ] {
            let s = t.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("missing {name}"));
            assert_eq!(s.albedo.len(), (s.width * s.height * 4) as usize);
            assert_eq!(s.normal_rough.len(), (s.width * s.height * 4) as usize);
        }
    }
}
