use engine::{CollisionBox, Engine, PhysicsBody, PhysicsWorld, VehicleController};
use renderer::Vec3;

pub(crate) const PLAYER_MOVE_SPEED: f32 = 3.0;
pub(crate) const PLAYER_EYE_HEIGHT: f32 = 0.65;
pub(crate) const PLAYER_HALF_HEIGHT: f32 = 0.9;
pub(crate) const PLAYER_RADIUS: f32 = 0.3;
pub(crate) const VEHICLE_EYE_HEIGHT: f32 = 0.62;
pub(crate) const CAMERA_ROTATION_STEP: f32 = 0.025;
pub(crate) const CAMERA_MOUSE_SENSITIVITY: f32 = 0.0025;
const MOUSE_SENSITIVITY_STEP: f32 = 0.0005;
pub(crate) const MIN_MOUSE_SENSITIVITY: f32 = 0.0005;
pub(crate) const MAX_MOUSE_SENSITIVITY: f32 = 0.02;
pub(crate) const GROUND_HEIGHT: f32 = -1.0;
pub(crate) const GRAVITY: f32 = -9.81;
const VEHICLE_INTERACTION_DISTANCE: f32 = 3.5;
const WORLD_INTERACTION_DISTANCE: f32 = 3.5;
const THIRD_PERSON_DISTANCE: f32 = 6.0;
pub(crate) const TRAIL_CACHE_POSITIONS: [Vec3; 3] = [
    Vec3::new(8.0, GROUND_HEIGHT, 9.0),
    Vec3::new(-9.0, GROUND_HEIGHT, 17.0),
    Vec3::new(13.0, GROUND_HEIGHT, 30.0),
];
pub(crate) const TERRAIN_BOULDERS: [(Vec3, Vec3); 4] = [
    (
        Vec3::new(-6.0, GROUND_HEIGHT, 7.0),
        Vec3::new(1.0, 0.8, 0.9),
    ),
    (
        Vec3::new(6.5, GROUND_HEIGHT, 16.0),
        Vec3::new(1.2, 0.7, 0.9),
    ),
    (
        Vec3::new(-8.0, GROUND_HEIGHT, 24.0),
        Vec3::new(1.3, 0.9, 1.1),
    ),
    (
        Vec3::new(9.0, GROUND_HEIGHT, 34.0),
        Vec3::new(1.1, 0.8, 1.0),
    ),
];

const TERRAIN_HILLS: [(f32, f32, f32, f32); 3] = [
    (-18.0, 21.0, 9.0, 2.1),
    (24.0, 25.0, 10.0, 2.7),
    (-20.0, 43.0, 11.0, 3.2),
];

pub(crate) fn terrain_height_at(x: f32, z: f32) -> f32 {
    let elevation = TERRAIN_HILLS
        .iter()
        .map(|(center_x, center_z, radius, height)| {
            let offset_x = x - center_x;
            let offset_z = z - center_z;
            let distance = (offset_x * offset_x + offset_z * offset_z).sqrt();
            let falloff = (1.0 - distance / radius).clamp(0.0, 1.0);
            height * falloff * falloff * (3.0 - 2.0 * falloff)
        })
        .fold(0.0_f32, f32::max);
    GROUND_HEIGHT + elevation
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VehicleState {
    pub(crate) heading: f32,
    pub(crate) speed: f32,
    pub(crate) pitch: f32,
    pub(crate) roll: f32,
    controller: VehicleController,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TrailCacheState {
    collected: [bool; TRAIL_CACHE_POSITIONS.len()],
}

impl TrailCacheState {
    pub(crate) const fn is_collected(&self, index: usize) -> bool {
        self.collected[index]
    }

    pub(crate) fn collected_count(&self) -> usize {
        self.collected
            .iter()
            .filter(|collected| **collected)
            .count()
    }

    fn collect(&mut self, index: usize) -> usize {
        self.collected[index] = true;
        self.collected_count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InteractionResult {
    EnteredVehicle,
    ExitedVehicle,
    CollectedTrailCache { collected: usize, total: usize },
    NothingNearby,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_camera_input(
    engine: &mut Engine,
    left: bool,
    right: bool,
    forward: bool,
    backward: bool,
    rotate_left: bool,
    rotate_right: bool,
    rotate_up: bool,
    rotate_down: bool,
    roll_left: bool,
    roll_right: bool,
) -> Vec3 {
    let mut strafe = (i32::from(right) - i32::from(left)) as f32;
    let mut forward = (i32::from(forward) - i32::from(backward)) as f32;
    let magnitude = (strafe * strafe + forward * forward).sqrt();
    if magnitude > 1.0 {
        strafe /= magnitude;
        forward /= magnitude;
    }
    let movement = camera_relative_movement(engine.camera_3d_rotation(), strafe, forward);
    let rotation = Vec3::new(
        (i32::from(rotate_up) - i32::from(rotate_down)) as f32 * CAMERA_ROTATION_STEP,
        (i32::from(rotate_right) - i32::from(rotate_left)) as f32 * CAMERA_ROTATION_STEP,
        (i32::from(roll_right) - i32::from(roll_left)) as f32 * CAMERA_ROTATION_STEP,
    );
    engine.rotate_camera_3d_by(rotation);
    Vec3::new(
        movement.x * PLAYER_MOVE_SPEED,
        0.0,
        movement.z * PLAYER_MOVE_SPEED,
    )
}

fn camera_relative_movement(rotation: Vec3, strafe: f32, forward: f32) -> Vec3 {
    let (sin_yaw, cos_yaw) = rotation.y.sin_cos();

    Vec3::new(
        strafe * cos_yaw + forward * sin_yaw,
        0.0,
        -strafe * sin_yaw + forward * cos_yaw,
    )
}

pub(crate) fn process_mouse_input(
    engine: &mut Engine,
    delta_x: f32,
    delta_y: f32,
    sensitivity: f32,
) {
    let rotation = Vec3::new(delta_y * sensitivity, delta_x * sensitivity, 0.0);
    engine.rotate_camera_3d_by(rotation);
}

pub(crate) fn adjust_mouse_sensitivity(current: f32, increase: bool, decrease: bool) -> f32 {
    let adjustment = (i32::from(increase) - i32::from(decrease)) as f32 * MOUSE_SENSITIVITY_STEP;
    (current + adjustment).clamp(MIN_MOUSE_SENSITIVITY, MAX_MOUSE_SENSITIVITY)
}

pub(crate) fn new_vehicle_body() -> PhysicsBody {
    let mut body = PhysicsBody::new(Vec3::new(0.0, -0.35, 0.0), Vec3::new(0.9, 0.65, 1.4));
    VehicleController::default().configure_body(&mut body);
    body
}

pub(crate) fn new_player_body(position: Vec3) -> PhysicsBody {
    PhysicsBody::new(
        position,
        Vec3::new(PLAYER_RADIUS, PLAYER_HALF_HEIGHT, PLAYER_RADIUS),
    )
}

pub(crate) fn new_physics_world() -> PhysicsWorld {
    let mut physics_world = PhysicsWorld::new(GROUND_HEIGHT, GRAVITY);
    physics_world.set_terrain_height_function(terrain_height_at);
    physics_world.add_collision_box(CollisionBox::new(
        Vec3::new(-1.0, -1.0, 3.0),
        Vec3::new(1.0, 1.0, 5.0),
    ));
    for (position, half_extents) in TERRAIN_BOULDERS {
        let ground_height = terrain_height_at(position.x, position.z);
        physics_world.add_collision_box(CollisionBox::new(
            Vec3::new(
                position.x - half_extents.x,
                ground_height,
                position.z - half_extents.z,
            ),
            Vec3::new(
                position.x + half_extents.x,
                ground_height + half_extents.y * 2.0,
                position.z + half_extents.z,
            ),
        ));
    }
    physics_world
}

pub(crate) fn toggle_vehicle(
    in_vehicle: &mut bool,
    player: &mut PhysicsBody,
    vehicle_body: &PhysicsBody,
    vehicle: &mut VehicleState,
) -> bool {
    if *in_vehicle {
        let vehicle_position = vehicle_body.position();
        let (sin_heading, cos_heading) = vehicle.heading.sin_cos();
        let exit_x = vehicle_position.x + cos_heading * (0.9 + PLAYER_RADIUS + 0.15);
        let exit_z = vehicle_position.z - sin_heading * (0.9 + PLAYER_RADIUS + 0.15);
        let exit_position = Vec3::new(
            exit_x,
            terrain_height_at(exit_x, exit_z) + PLAYER_HALF_HEIGHT,
            exit_z,
        );
        *player = new_player_body(exit_position);
        vehicle.speed = 0.0;
        *in_vehicle = false;
        return true;
    }

    let player_position = player.position();
    let vehicle_position = vehicle_body.position();
    let offset_x = player_position.x - vehicle_position.x;
    let offset_z = player_position.z - vehicle_position.z;
    if offset_x * offset_x + offset_z * offset_z
        > VEHICLE_INTERACTION_DISTANCE * VEHICLE_INTERACTION_DISTANCE
    {
        return false;
    }

    *in_vehicle = true;
    true
}

pub(crate) fn interact_with_world(
    in_vehicle: &mut bool,
    player: &mut PhysicsBody,
    vehicle_body: &PhysicsBody,
    vehicle: &mut VehicleState,
    trail_caches: &mut TrailCacheState,
) -> InteractionResult {
    if *in_vehicle {
        return if toggle_vehicle(in_vehicle, player, vehicle_body, vehicle) {
            InteractionResult::ExitedVehicle
        } else {
            InteractionResult::NothingNearby
        };
    }

    let player_position = player.position();
    let vehicle_position = vehicle_body.position();
    let mut nearest_distance_squared =
        horizontal_distance_squared(player_position, vehicle_position);
    let mut nearest_target = if nearest_distance_squared <= WORLD_INTERACTION_DISTANCE.powi(2) {
        Some(InteractionTarget::Vehicle)
    } else {
        None
    };

    for (index, cache_position) in TRAIL_CACHE_POSITIONS.iter().copied().enumerate() {
        if trail_caches.is_collected(index) {
            continue;
        }
        let distance_squared = horizontal_distance_squared(player_position, cache_position);
        if distance_squared < nearest_distance_squared
            && distance_squared <= WORLD_INTERACTION_DISTANCE.powi(2)
        {
            nearest_distance_squared = distance_squared;
            nearest_target = Some(InteractionTarget::TrailCache(index));
        }
    }

    match nearest_target {
        Some(InteractionTarget::Vehicle) => {
            if toggle_vehicle(in_vehicle, player, vehicle_body, vehicle) {
                InteractionResult::EnteredVehicle
            } else {
                InteractionResult::NothingNearby
            }
        }
        Some(InteractionTarget::TrailCache(index)) => {
            let collected = trail_caches.collect(index);
            InteractionResult::CollectedTrailCache {
                collected,
                total: TRAIL_CACHE_POSITIONS.len(),
            }
        }
        None => InteractionResult::NothingNearby,
    }
}

#[derive(Clone, Copy)]
enum InteractionTarget {
    Vehicle,
    TrailCache(usize),
}

fn horizontal_distance_squared(left: Vec3, right: Vec3) -> f32 {
    let offset_x = left.x - right.x;
    let offset_z = left.z - right.z;
    offset_x * offset_x + offset_z * offset_z
}

pub(crate) fn update_vehicle(
    vehicle: &mut VehicleState,
    body: &mut PhysicsBody,
    physics_world: &PhysicsWorld,
    steering: f32,
    throttle: f32,
    brake: bool,
    delta_seconds: f32,
) {
    if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
        return;
    }
    let delta_seconds = delta_seconds.min(0.1);
    let motion = vehicle.controller.step(
        body,
        physics_world,
        steering,
        throttle,
        brake,
        delta_seconds,
    );
    vehicle.heading = body.heading();
    vehicle.speed = motion.speed;

    let cornering_acceleration = motion.speed * motion.yaw_rate;
    let target_roll = if motion.has_traction {
        (-cornering_acceleration / GRAVITY.abs() * 0.35).clamp(-0.3, 0.3)
    } else {
        0.0
    };
    let roll_response = 1.0 - (-if motion.has_traction { 9.0 } else { 1.8 } * delta_seconds).exp();
    vehicle.roll += (target_roll - vehicle.roll) * roll_response;

    let velocity = body.velocity();
    let horizontal_speed = velocity.x.hypot(velocity.z);
    let target_pitch = if body.is_grounded() {
        0.0
    } else {
        velocity
            .y
            .atan2(horizontal_speed.max(0.1))
            .clamp(-0.55, 0.55)
    };
    let pitch_response = 1.0 - (-5.0 * delta_seconds).exp();
    vehicle.pitch += (target_pitch - vehicle.pitch) * pitch_response;
}

#[cfg(test)]
mod tests {
    use super::{
        GROUND_HEIGHT, InteractionResult, TRAIL_CACHE_POSITIONS, TrailCacheState, VehicleState,
        interact_with_world, new_player_body, new_vehicle_body, terrain_height_at, update_vehicle,
    };
    use engine::{CollisionBox, PhysicsBody, PhysicsWorld};
    use renderer::Vec3;

    #[test]
    fn vehicle_collision_box_covers_the_visible_footprint() {
        let half_extents = new_vehicle_body().half_extents();

        assert!(half_extents.x >= 0.9);
        assert!(half_extents.z >= 1.35);
    }

    #[test]
    fn vehicle_collision_box_rotates_with_its_heading() {
        let mut world = PhysicsWorld::new(-10.0, 0.0);
        world.add_collision_box(CollisionBox::new(
            Vec3::new(-0.2, -1.0, 1.0),
            Vec3::new(0.2, 1.0, 2.0),
        ));
        let mut body = new_vehicle_body();
        world.set_body_heading(&mut body, std::f32::consts::FRAC_PI_2);

        world.step_body(&mut body, Vec3::new(1.0, 0.0, 0.0), false, 0.1);

        assert!(body.position().x > 0.09);
    }

    #[test]
    fn terrain_elevation_has_smooth_hills_and_a_flat_roadway() {
        let roadway_height = terrain_height_at(0.0, 20.0);
        let hill_peak = terrain_height_at(24.0, 25.0);
        let hill_slope = terrain_height_at(27.0, 25.0);

        assert_eq!(roadway_height, GROUND_HEIGHT);
        assert!(hill_peak > roadway_height + 2.0);
        assert!(hill_slope > roadway_height);
        assert!(hill_slope < hill_peak);
    }

    #[test]
    fn fast_vehicle_gets_airborne_over_a_hill() {
        let mut physics_world = PhysicsWorld::new(GROUND_HEIGHT, super::GRAVITY);
        physics_world.set_terrain_height_function(terrain_height_at);
        let start_z = 19.0;
        let mut body = PhysicsBody::new(
            Vec3::new(-18.0, terrain_height_at(-18.0, start_z) + 0.65, start_z),
            Vec3::new(0.9, 0.65, 1.2),
        );
        let mut vehicle = VehicleState {
            speed: 12.0,
            ..VehicleState::default()
        };
        physics_world.step_body(&mut body, Vec3::new(0.0, 0.0, vehicle.speed), false, 0.01);
        assert!(body.is_grounded());

        let mut takeoff_velocity = None;
        let mut reached_apex = false;
        let mut landed = false;
        for _ in 0..120 {
            update_vehicle(
                &mut vehicle,
                &mut body,
                &physics_world,
                0.0,
                0.0,
                false,
                0.05,
            );
            if !body.is_grounded() {
                if takeoff_velocity.is_some() {
                    reached_apex |= body.velocity().y <= 0.0;
                } else if body.velocity().y > 0.0 {
                    takeoff_velocity = Some(body.velocity().y);
                }
            } else if takeoff_velocity.is_some() {
                landed = true;
                break;
            }
        }

        assert!(
            takeoff_velocity.is_some(),
            "a fast vehicle should launch from the hill crest; position={:?}, velocity={:?}, grounded={}",
            body.position(),
            body.velocity(),
            body.is_grounded()
        );
        assert!(
            reached_apex,
            "gravity should slow the vehicle's upward motion"
        );
        assert!(landed, "the vehicle should return to the terrain");
    }

    #[test]
    fn vehicle_landing_has_a_small_damped_rebound() {
        let mut physics_world = PhysicsWorld::new(GROUND_HEIGHT, super::GRAVITY);
        physics_world.set_terrain_height_function(terrain_height_at);
        let mut body = new_vehicle_body();
        body.set_vertical_velocity(-4.0);

        physics_world.step_body(&mut body, Vec3::default(), false, 0.05);

        assert!(
            body.velocity().y > 0.0,
            "a hard landing should compress and rebound through the suspension; position={:?}, velocity={:?}, grounded={}",
            body.position(),
            body.velocity(),
            body.is_grounded()
        );
        assert!(
            !body.is_grounded(),
            "the car should briefly settle after impact"
        );

        for _ in 0..120 {
            physics_world.step_body(&mut body, Vec3::default(), false, 1.0 / 60.0);
        }

        assert!(
            body.is_grounded(),
            "the landing rebound should quickly settle"
        );
        assert!(body.velocity().y.abs() < 1e-6);
    }

    #[test]
    fn vehicle_pitch_recovers_gradually_after_landing() {
        let mut physics_world = PhysicsWorld::new(GROUND_HEIGHT, super::GRAVITY);
        physics_world.set_terrain_height_function(terrain_height_at);
        let mut body = new_vehicle_body();
        physics_world.step_body(&mut body, Vec3::default(), false, 0.01);
        let mut vehicle = VehicleState {
            pitch: -0.3,
            ..VehicleState::default()
        };

        update_vehicle(
            &mut vehicle,
            &mut body,
            &physics_world,
            0.0,
            0.0,
            false,
            0.1,
        );

        assert!(vehicle.pitch > -0.3);
        assert!(vehicle.pitch < -0.05, "pitch should not snap to neutral");
        for _ in 0..60 {
            update_vehicle(
                &mut vehicle,
                &mut body,
                &physics_world,
                0.0,
                0.0,
                false,
                1.0 / 60.0,
            );
        }
        assert!(vehicle.pitch.abs() < 0.01);
    }

    #[test]
    fn high_speed_vehicle_experiences_more_aerodynamic_drag() {
        fn coast_speed(starting_speed: f32) -> f32 {
            let mut physics_world = PhysicsWorld::new(GROUND_HEIGHT, super::GRAVITY);
            physics_world.set_terrain_height_function(terrain_height_at);
            let mut body = new_vehicle_body();
            physics_world.step_body(&mut body, Vec3::new(0.0, 0.0, starting_speed), false, 0.01);
            let mut vehicle = VehicleState {
                speed: starting_speed,
                ..VehicleState::default()
            };

            update_vehicle(
                &mut vehicle,
                &mut body,
                &physics_world,
                0.0,
                0.0,
                false,
                0.1,
            );
            vehicle.speed
        }

        let low_speed_deceleration = 4.0 - coast_speed(4.0);
        let high_speed_deceleration = 14.0 - coast_speed(14.0);

        assert!(
            high_speed_deceleration > low_speed_deceleration + 0.1,
            "aerodynamic drag should increase with speed"
        );
    }

    #[test]
    fn airborne_vehicle_does_not_turn_when_steering() {
        let mut physics_world = PhysicsWorld::new(GROUND_HEIGHT, super::GRAVITY);
        physics_world.set_terrain_height_function(terrain_height_at);
        let mut body = PhysicsBody::new(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.9, 0.65, 1.2));
        physics_world.step_body(&mut body, Vec3::new(0.0, 0.0, 10.0), false, 0.01);
        let mut vehicle = VehicleState {
            speed: 10.0,
            roll: 0.25,
            ..VehicleState::default()
        };
        let heading = vehicle.heading;

        update_vehicle(
            &mut vehicle,
            &mut body,
            &physics_world,
            1.0,
            0.0,
            false,
            0.1,
        );

        assert_eq!(vehicle.heading, heading);
        assert!(vehicle.roll < 0.25, "airborne roll should settle gradually");
    }

    #[test]
    fn vehicle_retains_lateral_momentum_while_turning() {
        let mut physics_world = PhysicsWorld::new(GROUND_HEIGHT, super::GRAVITY);
        physics_world.set_terrain_height_function(terrain_height_at);
        let mut body = new_vehicle_body();
        physics_world.step_body(&mut body, Vec3::new(0.0, 0.0, 10.0), false, 0.01);
        let mut vehicle = VehicleState {
            speed: 10.0,
            ..VehicleState::default()
        };

        update_vehicle(
            &mut vehicle,
            &mut body,
            &physics_world,
            1.0,
            0.0,
            false,
            0.1,
        );

        let (sin_heading, cos_heading) = vehicle.heading.sin_cos();
        let lateral_speed = body.velocity().x * cos_heading - body.velocity().z * sin_heading;
        assert!(
            lateral_speed.abs() > 0.05,
            "turning should not instantly redirect the vehicle's momentum"
        );
    }

    #[test]
    fn grounded_vehicle_banks_into_a_turn() {
        let mut physics_world = PhysicsWorld::new(GROUND_HEIGHT, super::GRAVITY);
        physics_world.set_terrain_height_function(terrain_height_at);
        let mut body = new_vehicle_body();
        physics_world.step_body(&mut body, Vec3::new(0.0, 0.0, 10.0), false, 0.01);
        let mut vehicle = VehicleState {
            speed: 10.0,
            ..VehicleState::default()
        };

        update_vehicle(
            &mut vehicle,
            &mut body,
            &physics_world,
            1.0,
            0.0,
            false,
            0.1,
        );

        assert!(vehicle.roll.abs() > 0.1);
        assert!(vehicle.roll.abs() <= 0.3);
    }

    #[test]
    fn interaction_enters_nearby_vehicle_and_exits_again() {
        let mut player = new_player_body(Vec3::new(2.5, -0.1, 0.0));
        let vehicle_body = new_vehicle_body();
        let mut vehicle = VehicleState::default();
        let mut trail_caches = TrailCacheState::default();
        let mut in_vehicle = false;

        assert_eq!(
            interact_with_world(
                &mut in_vehicle,
                &mut player,
                &vehicle_body,
                &mut vehicle,
                &mut trail_caches,
            ),
            InteractionResult::EnteredVehicle
        );
        assert!(in_vehicle);
        assert_eq!(
            interact_with_world(
                &mut in_vehicle,
                &mut player,
                &vehicle_body,
                &mut vehicle,
                &mut trail_caches,
            ),
            InteractionResult::ExitedVehicle
        );
        assert!(!in_vehicle);
    }

    #[test]
    fn interaction_collects_each_nearby_trail_cache_once() {
        let cache_position = TRAIL_CACHE_POSITIONS[0];
        let mut player = new_player_body(Vec3::new(cache_position.x, -0.1, cache_position.z));
        let vehicle_body = new_vehicle_body();
        let mut vehicle = VehicleState::default();
        let mut trail_caches = TrailCacheState::default();
        let mut in_vehicle = false;

        assert_eq!(
            interact_with_world(
                &mut in_vehicle,
                &mut player,
                &vehicle_body,
                &mut vehicle,
                &mut trail_caches,
            ),
            InteractionResult::CollectedTrailCache {
                collected: 1,
                total: TRAIL_CACHE_POSITIONS.len(),
            }
        );
        assert!(trail_caches.is_collected(0));
        assert_eq!(trail_caches.collected_count(), 1);
        assert_eq!(
            interact_with_world(
                &mut in_vehicle,
                &mut player,
                &vehicle_body,
                &mut vehicle,
                &mut trail_caches,
            ),
            InteractionResult::NothingNearby
        );
    }
}

pub(crate) fn update_follow_camera(
    engine: &mut Engine,
    target: &PhysicsBody,
    third_person_view: bool,
    eye_height: f32,
) {
    let position = target.position();
    let rotation = engine.camera_3d_rotation();
    let camera_position = if third_person_view {
        let horizontal_distance = THIRD_PERSON_DISTANCE * rotation.x.cos();
        Vec3::new(
            position.x - rotation.y.sin() * horizontal_distance,
            position.y + 0.35 + THIRD_PERSON_DISTANCE * rotation.x.sin(),
            position.z - rotation.y.cos() * horizontal_distance,
        )
    } else {
        Vec3::new(position.x, position.y + eye_height, position.z)
    };
    let current_position = engine.camera_3d_position();
    engine.move_camera_3d_by(Vec3::new(
        camera_position.x - current_position.x,
        camera_position.y - current_position.y,
        camera_position.z - current_position.z,
    ));
}
