use engine::{Engine, PhysicsBody, PhysicsWorld};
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
const VEHICLE_ACCELERATION: f32 = 6.0;
const VEHICLE_BRAKING: f32 = 12.0;
const VEHICLE_DRAG: f32 = 2.0;
const VEHICLE_MAX_FORWARD_SPEED: f32 = 8.0;
const VEHICLE_MAX_REVERSE_SPEED: f32 = 3.5;
const VEHICLE_STEERING_RATE: f32 = 1.6;
const VEHICLE_INTERACTION_DISTANCE: f32 = 3.5;
const THIRD_PERSON_DISTANCE: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VehicleState {
    pub(crate) heading: f32,
    pub(crate) speed: f32,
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
    PhysicsBody::new(Vec3::new(0.0, -0.35, 0.0), Vec3::new(0.9, 0.65, 1.2))
}

pub(crate) fn new_player_body(position: Vec3) -> PhysicsBody {
    PhysicsBody::new(
        position,
        Vec3::new(PLAYER_RADIUS, PLAYER_HALF_HEIGHT, PLAYER_RADIUS),
    )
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
        let exit_position = Vec3::new(
            vehicle_position.x + cos_heading * (0.9 + PLAYER_RADIUS + 0.15),
            GROUND_HEIGHT + PLAYER_HALF_HEIGHT,
            vehicle_position.z - sin_heading * (0.9 + PLAYER_RADIUS + 0.15),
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
    let throttle = throttle.clamp(-1.0, 1.0);
    if brake {
        vehicle.speed = move_toward_zero(vehicle.speed, VEHICLE_BRAKING * delta_seconds);
    } else if throttle != 0.0 {
        vehicle.speed = (vehicle.speed + throttle * VEHICLE_ACCELERATION * delta_seconds)
            .clamp(-VEHICLE_MAX_REVERSE_SPEED, VEHICLE_MAX_FORWARD_SPEED);
    } else {
        vehicle.speed = move_toward_zero(vehicle.speed, VEHICLE_DRAG * delta_seconds);
    }

    if vehicle.speed.abs() > 0.05 {
        vehicle.heading += steering.clamp(-1.0, 1.0)
            * (vehicle.speed / VEHICLE_MAX_FORWARD_SPEED)
            * VEHICLE_STEERING_RATE
            * delta_seconds;
    }

    let (sin_heading, cos_heading) = vehicle.heading.sin_cos();
    physics_world.step_body(
        body,
        Vec3::new(
            vehicle.speed * sin_heading,
            0.0,
            vehicle.speed * cos_heading,
        ),
        false,
        delta_seconds,
    );
    vehicle.speed = body.velocity().x * sin_heading + body.velocity().z * cos_heading;
}

fn move_toward_zero(value: f32, amount: f32) -> f32 {
    if value > 0.0 {
        (value - amount).max(0.0)
    } else {
        (value + amount).min(0.0)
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
