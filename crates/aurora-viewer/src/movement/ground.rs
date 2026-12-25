//! Whether the avatar stands on something, from its foot plane or the terrain.

pub fn on_ground(position: glam::Vec3, height: f32, plane: Option<glam::Vec4>, terrain: Option<f32>, falling: bool) -> bool {
    if falling || !position.is_finite() || !height.is_finite() {
        return false;
    }
    let clearance = match plane {
        Some(plane) if plane.is_finite() && plane.z > 0.1 => (position.dot(plane.truncate()) - plane.w) / plane.z,
        Some(_) => return false, // An explicit cleared plane reports airborne.
        None => match terrain.filter(|height| height.is_finite()) {
            Some(ground) => position.z - ground,
            None => return false,
        },
    };
    (0.0..=height * 0.6 + 0.2).contains(&clearance)
}

#[cfg(test)]
mod tests {
    use super::on_ground;
    use glam::{Vec3, Vec4};

    #[test]
    fn support_uses_the_avatar_contact_plane_on_platforms_and_respects_airborne_clears() {
        let position = Vec3::new(100.0, 100.0, 1000.85);
        let plane = Vec4::new(0.0, 0.0, 1.0, 1000.0);
        assert!(on_ground(position, 1.7, Some(plane), Some(20.0), false));
        assert!(!on_ground(position, 1.7, Some(Vec4::ZERO), Some(1000.0), false));
        assert!(!on_ground(position, 1.7, Some(plane), Some(20.0), true));
        assert!(!on_ground(position, 1.7, None, Some(20.0), false));
        assert!(on_ground(position, 1.7, None, Some(1000.0), false));
    }
}
