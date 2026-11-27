use engine::{Engine, PhysicsBody};

use crate::scene::SceneStats;

pub(crate) fn build_debug_lines(
    engine: &Engine,
    frames_per_second: f32,
    frame_time_ms: f32,
    player: &PhysicsBody,
    vehicle: &PhysicsBody,
    vehicle_heading: f32,
    mouse_sensitivity: f32,
    vehicle_speed: f32,
    third_person_view: bool,
    in_vehicle: bool,
    mouse_captured: bool,
    collision_box_count: usize,
    scene_stats: SceneStats,
    visible_pixels: usize,
) -> (Vec<String>, Vec<String>) {
    let framebuffer = engine.framebuffer();
    let player_position = player.position();
    let player_velocity = player.velocity();
    let vehicle_position = vehicle.position();
    let vehicle_velocity = vehicle.velocity();
    let camera_position = engine.camera_3d_position();
    let camera_rotation = engine.camera_3d_rotation();
    let engine_lines = vec![
        "ENGINE".to_owned(),
        format!("FPS {frames_per_second:.1} FRAME {frame_time_ms:.2}MS"),
        format!("RES {}X{}", framebuffer.width(), framebuffer.height()),
        format!(
            "PIX {visible_pixels}:{}",
            framebuffer.width() * framebuffer.height()
        ),
        format!(
            "COVER {:.1}%",
            visible_pixels as f32 * 100.0
                / (framebuffer.width() * framebuffer.height()).max(1) as f32
        ),
        format!(
            "CAM {:.2},{:.2},{:.2}",
            camera_position.x, camera_position.y, camera_position.z
        ),
        format!(
            "ROT P{:.2} Y{:.2} R{:.2}",
            camera_rotation.x, camera_rotation.y, camera_rotation.z
        ),
    ];
    let demo_lines = vec![
        "DEMO".to_owned(),
        format!(
            "{} {} MOUSE {}",
            if in_vehicle { "CAR" } else { "ROAM" },
            if third_person_view { "TP" } else { "FP" },
            if mouse_captured { "LOCK" } else { "FREE" }
        ),
        format!("TILE {}", scene_stats.ground_tiles),
        format!(
            "TEX {} TREE {}",
            scene_stats.texture_patches, scene_stats.trees
        ),
        format!(
            "ROCK {} WATER {} CACHE {}",
            scene_stats.boulders, scene_stats.ponds, scene_stats.trail_caches
        ),
        format!("ROAD {}", scene_stats.road_segments),
        format!(
            "ACT {:.2},{:.2},{:.2}",
            player_position.x, player_position.y, player_position.z
        ),
        format!(
            "VEL {:.2},{:.2},{:.2} G{}",
            player_velocity.x,
            player_velocity.y,
            player_velocity.z,
            if player.is_grounded() { "Y" } else { "N" }
        ),
        format!(
            "CAR {:.2},{:.2},{:.2} H{:.2}",
            vehicle_position.x, vehicle_position.y, vehicle_position.z, vehicle_heading
        ),
        format!(
            "CAR V{vehicle_speed:.2} VEL {:.2},{:.2},{:.2}",
            vehicle_velocity.x, vehicle_velocity.y, vehicle_velocity.z
        ),
        format!("INPUT SENS {mouse_sensitivity:.4} BOX {collision_box_count}"),
    ];
    (engine_lines, demo_lines)
}

#[cfg(test)]
mod tests {
    use super::build_debug_lines;
    use engine::{Engine, PhysicsBody};
    use renderer::Vec3;

    use crate::scene::SceneStats;

    #[test]
    fn telemetry_keeps_scene_specific_statistics_in_demo_panel() {
        let engine = Engine::new(64, 48);
        let player = PhysicsBody::new(Vec3::default(), Vec3::new(0.25, 0.9, 0.25));
        let (engine_lines, demo_lines) = build_debug_lines(
            &engine,
            60.0,
            16.7,
            &player,
            &player,
            0.5,
            0.0025,
            2.5,
            true,
            false,
            true,
            3,
            SceneStats {
                ground_tiles: 2,
                texture_patches: 12,
                road_segments: 8,
                trees: 3,
                boulders: 4,
                ponds: 1,
                trail_caches: 3,
            },
            1200,
        );

        assert_eq!(engine_lines[0], "ENGINE");
        assert!(engine_lines.iter().any(|line| line == "RES 64X48"));
        assert!(engine_lines.iter().any(|line| line == "PIX 1200:3072"));
        assert!(demo_lines.iter().any(|line| line == "DEMO"));
        assert!(demo_lines.iter().any(|line| line == "TILE 2"));
        assert!(demo_lines.iter().any(|line| line == "TEX 12 TREE 3"));
        assert!(
            demo_lines
                .iter()
                .any(|line| line == "ROCK 4 WATER 1 CACHE 3")
        );
        assert!(demo_lines.iter().any(|line| line == "ROAD 8"));
        assert!(
            demo_lines
                .iter()
                .any(|line| line == "INPUT SENS 0.0025 BOX 3")
        );
    }
}
