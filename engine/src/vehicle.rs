//! Reusable ground-vehicle dynamics built on [`crate::PhysicsBody`] and
//! [`crate::PhysicsWorld`].

use renderer::Vec3;

use crate::{PhysicsBody, PhysicsWorld};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleTuning {
    pub acceleration: f32,
    pub braking: f32,
    pub rolling_resistance: f32,
    pub aerodynamic_drag: f32,
    pub tire_grip: f32,
    pub max_lateral_acceleration: f32,
    pub max_forward_speed: f32,
    pub max_reverse_speed: f32,
    pub wheelbase: f32,
    pub max_steering_angle: f32,
    pub crest_min_speed: f32,
    pub crest_lookahead_seconds: f32,
    pub crest_min_drop: f32,
    pub crest_min_climb_slope: f32,
    pub crest_min_launch_speed: f32,
    pub crest_max_launch_speed: f32,
    pub crest_sample_distance: f32,
    pub landing_restitution: f32,
    pub ground_contact_tolerance: f32,
}

impl Default for VehicleTuning {
    fn default() -> Self {
        Self {
            acceleration: 6.0,
            braking: 12.0,
            rolling_resistance: 0.25,
            aerodynamic_drag: 0.012,
            tire_grip: 7.0,
            max_lateral_acceleration: 9.0,
            max_forward_speed: 64.0,
            max_reverse_speed: 5.5,
            wheelbase: 2.4,
            max_steering_angle: 0.24,
            crest_min_speed: 8.0,
            crest_lookahead_seconds: 0.18,
            crest_min_drop: 0.06,
            crest_min_climb_slope: 0.08,
            crest_min_launch_speed: 1.5,
            crest_max_launch_speed: 4.5,
            crest_sample_distance: 0.75,
            landing_restitution: 0.2,
            ground_contact_tolerance: 0.02,
        }
    }
}

impl VehicleTuning {
    fn sanitized(self) -> Self {
        let defaults = Self::default();
        let non_negative = |value: f32, fallback: f32| {
            if value.is_finite() {
                value.max(0.0)
            } else {
                fallback
            }
        };
        let positive = |value: f32, fallback: f32| {
            if value.is_finite() {
                value.max(0.1)
            } else {
                fallback
            }
        };
        let crest_min_launch_speed =
            non_negative(self.crest_min_launch_speed, defaults.crest_min_launch_speed);
        Self {
            acceleration: non_negative(self.acceleration, defaults.acceleration),
            braking: non_negative(self.braking, defaults.braking),
            rolling_resistance: non_negative(self.rolling_resistance, defaults.rolling_resistance),
            aerodynamic_drag: non_negative(self.aerodynamic_drag, defaults.aerodynamic_drag),
            tire_grip: non_negative(self.tire_grip, defaults.tire_grip),
            max_lateral_acceleration: positive(
                self.max_lateral_acceleration,
                defaults.max_lateral_acceleration,
            ),
            max_forward_speed: non_negative(self.max_forward_speed, defaults.max_forward_speed),
            max_reverse_speed: non_negative(self.max_reverse_speed, defaults.max_reverse_speed),
            wheelbase: positive(self.wheelbase, defaults.wheelbase),
            max_steering_angle: if self.max_steering_angle.is_finite() {
                self.max_steering_angle.clamp(0.0, 1.4)
            } else {
                defaults.max_steering_angle
            },
            crest_min_speed: non_negative(self.crest_min_speed, defaults.crest_min_speed),
            crest_lookahead_seconds: non_negative(
                self.crest_lookahead_seconds,
                defaults.crest_lookahead_seconds,
            ),
            crest_min_drop: non_negative(self.crest_min_drop, defaults.crest_min_drop),
            crest_min_climb_slope: non_negative(
                self.crest_min_climb_slope,
                defaults.crest_min_climb_slope,
            ),
            crest_min_launch_speed,
            crest_max_launch_speed: non_negative(
                self.crest_max_launch_speed,
                defaults.crest_max_launch_speed,
            )
            .max(crest_min_launch_speed),
            crest_sample_distance: positive(
                self.crest_sample_distance,
                defaults.crest_sample_distance,
            ),
            landing_restitution: if self.landing_restitution.is_finite() {
                self.landing_restitution.clamp(0.0, 1.0)
            } else {
                defaults.landing_restitution
            },
            ground_contact_tolerance: non_negative(
                self.ground_contact_tolerance,
                defaults.ground_contact_tolerance,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleMotion {
    /// Forward velocity in the vehicle's current heading direction (m/s).
    pub speed: f32,
    /// Instantaneous yaw rate used to derive visual body roll if desired (rad/s).
    pub yaw_rate: f32,
    /// Whether tire forces were applied during this step.
    pub has_traction: bool,
    /// Vertical launch velocity when a terrain crest triggered takeoff.
    pub takeoff_velocity: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleController {
    tuning: VehicleTuning,
}

impl Default for VehicleController {
    fn default() -> Self {
        Self::new(VehicleTuning::default())
    }
}

impl VehicleController {
    pub fn new(tuning: VehicleTuning) -> Self {
        Self {
            tuning: tuning.sanitized(),
        }
    }

    pub const fn tuning(&self) -> VehicleTuning {
        self.tuning
    }

    /// Configures the generic landing response selected by this controller.
    pub fn configure_body(&self, body: &mut PhysicsBody) {
        body.set_vertical_restitution(self.tuning.landing_restitution);
    }

    /// Applies steering, throttle, braking, tire grip, drag, and terrain-crest
    /// takeoff to one vehicle for a simulation step.
    pub fn step(
        &self,
        body: &mut PhysicsBody,
        world: &PhysicsWorld,
        steering: f32,
        throttle: f32,
        brake: bool,
        delta_seconds: f32,
    ) -> VehicleMotion {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return VehicleMotion::default();
        }

        let delta_seconds = delta_seconds.min(0.1);
        let tuning = self.tuning;
        let steering = if steering.is_finite() {
            steering.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let throttle = if throttle.is_finite() {
            throttle.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let velocity = body.velocity();
        let position = body.position();
        let half_extents = body.half_extents();
        let grounded = body.is_grounded()
            || (velocity.y <= 0.0
                && position.y - half_extents.y
                    <= world.ground_height_at(position.x, position.z)
                        + tuning.ground_contact_tolerance);
        let (sin_heading, cos_heading) = body.heading().sin_cos();
        let forward_speed = velocity.x * sin_heading + velocity.z * cos_heading;
        let takeoff_velocity = self.crest_takeoff_velocity(body, world, forward_speed, grounded);
        if let Some(takeoff_velocity) = takeoff_velocity {
            body.set_vertical_velocity(takeoff_velocity);
        }

        let has_traction = grounded && takeoff_velocity.is_none();
        let velocity = body.velocity();
        let forward_speed = velocity.x * sin_heading + velocity.z * cos_heading;
        if has_traction && forward_speed.abs() > 0.05 {
            let target_heading = body.heading()
                + steering * forward_speed * tuning.max_steering_angle.tan() / tuning.wheelbase
                    * delta_seconds;
            world.set_body_heading(body, target_heading);
        }

        let yaw_rate = if has_traction {
            forward_speed * (steering * tuning.max_steering_angle).tan() / tuning.wheelbase
        } else {
            0.0
        };
        let heading = body.heading();
        let (sin_heading, cos_heading) = heading.sin_cos();
        let forward_speed = velocity.x * sin_heading + velocity.z * cos_heading;
        let lateral_speed = velocity.x * cos_heading - velocity.z * sin_heading;

        let mut longitudinal_acceleration = if has_traction {
            if brake {
                -forward_speed.signum() * tuning.braking.min(forward_speed.abs() / delta_seconds)
            } else {
                throttle * tuning.acceleration
            }
        } else {
            0.0
        };
        if has_traction && !brake {
            longitudinal_acceleration -= if forward_speed > 0.0 {
                tuning.rolling_resistance
            } else if forward_speed < 0.0 {
                -tuning.rolling_resistance
            } else {
                0.0
            };
        }
        longitudinal_acceleration = longitudinal_acceleration.clamp(
            (-tuning.max_reverse_speed - forward_speed) / delta_seconds,
            (tuning.max_forward_speed - forward_speed) / delta_seconds,
        );

        let horizontal_speed = velocity.x.hypot(velocity.z);
        let aerodynamic_drag = horizontal_speed * tuning.aerodynamic_drag;
        if brake && forward_speed > 0.0 {
            longitudinal_acceleration = longitudinal_acceleration
                .max(-forward_speed / delta_seconds + forward_speed * aerodynamic_drag);
        } else if brake && forward_speed < 0.0 {
            longitudinal_acceleration = longitudinal_acceleration
                .min(-forward_speed / delta_seconds + forward_speed * aerodynamic_drag);
        }
        let lateral_grip = if has_traction { tuning.tire_grip } else { 0.0 };
        let lateral_acceleration = (-lateral_speed * lateral_grip).clamp(
            -tuning.max_lateral_acceleration,
            tuning.max_lateral_acceleration,
        );
        let (longitudinal_acceleration, lateral_acceleration) = constrain_tire_acceleration(
            longitudinal_acceleration,
            lateral_acceleration,
            tuning.max_lateral_acceleration,
        );
        let horizontal_acceleration = Vec3::new(
            sin_heading * longitudinal_acceleration + cos_heading * lateral_acceleration
                - velocity.x * aerodynamic_drag,
            0.0,
            cos_heading * longitudinal_acceleration
                - sin_heading * lateral_acceleration
                - velocity.z * aerodynamic_drag,
        );
        world.step_body_with_horizontal_acceleration(
            body,
            horizontal_acceleration,
            false,
            delta_seconds,
        );

        let velocity = body.velocity();
        let (sin_heading, cos_heading) = body.heading().sin_cos();
        let speed = velocity.x * sin_heading + velocity.z * cos_heading;
        VehicleMotion {
            speed: if speed.abs() < 1e-6 { 0.0 } else { speed },
            yaw_rate,
            has_traction,
            takeoff_velocity,
        }
    }

    fn crest_takeoff_velocity(
        &self,
        body: &PhysicsBody,
        world: &PhysicsWorld,
        speed: f32,
        grounded: bool,
    ) -> Option<f32> {
        let tuning = self.tuning;
        let speed = speed.abs();
        if !grounded || speed < tuning.crest_min_speed {
            return None;
        }

        let direction = speed.signum()
            * if self.forward_speed(body) < 0.0 {
                -1.0
            } else {
                1.0
            };
        let (sin_heading, cos_heading) = body.heading().sin_cos();
        let forward_x = sin_heading * direction;
        let forward_z = cos_heading * direction;
        let position = body.position();
        let ground_height = world.ground_height_at(position.x, position.z);
        let behind_x = position.x - forward_x * tuning.crest_sample_distance;
        let behind_z = position.z - forward_z * tuning.crest_sample_distance;
        let lookahead = (speed * tuning.crest_lookahead_seconds).clamp(0.75, 2.0);
        let ahead_x = position.x + forward_x * lookahead;
        let ahead_z = position.z + forward_z * lookahead;
        let ahead_height = world.ground_height_at(ahead_x, ahead_z);
        let behind_height = world.ground_height_at(behind_x, behind_z);
        let uphill_slope = (ground_height - behind_height) / tuning.crest_sample_distance;
        if ground_height - ahead_height < tuning.crest_min_drop
            || uphill_slope < tuning.crest_min_climb_slope
        {
            return None;
        }

        Some(
            (uphill_slope * speed)
                .clamp(tuning.crest_min_launch_speed, tuning.crest_max_launch_speed),
        )
    }

    fn forward_speed(&self, body: &PhysicsBody) -> f32 {
        let velocity = body.velocity();
        let (sin_heading, cos_heading) = body.heading().sin_cos();
        velocity.x * sin_heading + velocity.z * cos_heading
    }
}

fn constrain_tire_acceleration(longitudinal: f32, lateral: f32, grip: f32) -> (f32, f32) {
    let magnitude = longitudinal.hypot(lateral);
    if magnitude <= grip {
        return (longitudinal, lateral);
    }

    let scale = grip / magnitude;
    (longitudinal * scale, lateral * scale)
}

#[cfg(test)]
mod tests {
    use super::{VehicleController, VehicleTuning};
    use crate::{PhysicsBody, PhysicsWorld};
    use renderer::Vec3;

    fn hill(_x: f32, z: f32) -> f32 {
        let falloff = (1.0 - (z - 5.0).abs() / 5.0).clamp(0.0, 1.0);
        -1.0 + 3.0 * falloff * falloff * (3.0 - 2.0 * falloff)
    }

    fn grounded_vehicle() -> PhysicsBody {
        PhysicsBody::new(Vec3::new(0.0, -0.35, 0.0), Vec3::new(0.9, 0.65, 1.4))
    }

    #[test]
    fn accelerating_and_turning_vehicle_keeps_lateral_momentum() {
        let world = PhysicsWorld::new(-1.0, -9.81);
        let controller = VehicleController::default();
        let mut body = grounded_vehicle();
        world.step_body(&mut body, Vec3::default(), false, 0.01);
        body.set_horizontal_velocity(0.0, 10.0);

        let motion = controller.step(&mut body, &world, 1.0, 0.0, false, 0.1);

        let (sin_heading, cos_heading) = body.heading().sin_cos();
        let lateral_speed = body.velocity().x * cos_heading - body.velocity().z * sin_heading;
        assert!(motion.has_traction);
        assert!(motion.yaw_rate > 0.0);
        assert!(lateral_speed.abs() > 0.05);
    }

    #[test]
    fn vehicle_does_not_steer_while_airborne() {
        let world = PhysicsWorld::new(-100.0, -9.81);
        let controller = VehicleController::default();
        let mut body = PhysicsBody::new(Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.9, 0.65, 1.4));
        body.set_horizontal_velocity(0.0, 10.0);

        let motion = controller.step(&mut body, &world, 1.0, 0.0, false, 0.1);

        assert!(!motion.has_traction);
        assert_eq!(motion.yaw_rate, 0.0);
        assert_eq!(body.heading(), 0.0);
    }

    #[test]
    fn vehicle_launches_from_a_fast_hill_crest_and_lands() {
        let mut world = PhysicsWorld::new(-1.0, -9.81);
        world.set_terrain_height_function(hill);
        let controller = VehicleController::default();
        let mut body = PhysicsBody::new(
            Vec3::new(0.0, hill(0.0, 4.8) + 0.65, 4.8),
            Vec3::new(0.9, 0.65, 1.4),
        );
        controller.configure_body(&mut body);
        world.step_body(&mut body, Vec3::default(), false, 0.01);
        body.set_horizontal_velocity(0.0, 12.0);

        let mut launched = false;
        let mut landed = false;
        for _ in 0..160 {
            let motion = controller.step(&mut body, &world, 0.0, 0.0, false, 1.0 / 60.0);
            launched |= motion.takeoff_velocity.is_some();
            if launched && body.is_grounded() {
                landed = true;
                break;
            }
        }

        assert!(launched, "a fast vehicle should leave a downhill crest");
        assert!(landed, "gravity should return the vehicle to the terrain");
    }

    #[test]
    fn low_speed_vehicle_does_not_launch_from_a_crest() {
        let mut world = PhysicsWorld::new(-1.0, -9.81);
        world.set_terrain_height_function(hill);
        let controller = VehicleController::default();
        let mut body = PhysicsBody::new(
            Vec3::new(0.0, hill(0.0, 4.8) + 0.65, 4.8),
            Vec3::new(0.9, 0.65, 1.4),
        );
        world.step_body(&mut body, Vec3::default(), false, 0.01);
        body.set_horizontal_velocity(0.0, 2.0);

        let motion = controller.step(&mut body, &world, 0.0, 0.0, false, 1.0 / 60.0);

        assert!(motion.takeoff_velocity.is_none());
    }

    #[test]
    fn controller_sanitizes_invalid_tuning_and_applies_landing_restitution() {
        let mut tuning = VehicleTuning::default();
        tuning.max_steering_angle = f32::NAN;
        tuning.landing_restitution = 2.0;
        let controller = VehicleController::new(tuning);
        let mut body = PhysicsBody::new(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.5, 0.5, 0.5));

        controller.configure_body(&mut body);
        body.set_vertical_velocity(-15.0);
        let world = PhysicsWorld::new(-1.0, -9.81);
        world.step_body(&mut body, Vec3::default(), false, 0.1);

        assert_eq!(controller.tuning().max_steering_angle, 0.24);
        assert!(
            body.velocity().y > 0.0,
            "landing restitution should be applied"
        );
    }

    #[test]
    fn longitudinal_and_lateral_tire_forces_share_the_grip_limit() {
        let (longitudinal, lateral) = super::constrain_tire_acceleration(12.0, 9.0, 9.0);

        assert!(longitudinal.hypot(lateral) <= 9.0 + 1e-5);
        assert!(longitudinal > 0.0);
        assert!(lateral > 0.0);
    }
}
