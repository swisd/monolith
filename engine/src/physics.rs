//! A small rigid-body physics module for yaw-rotated boxes moving over terrain
//! and axis-aligned collision boxes.
//!
//! Two stepping styles are supported:
//!
//! * **Kinematic** ([`PhysicsWorld::step_body`]): the caller imposes the
//!   horizontal velocity every frame (typical character control). Gravity,
//!   vertical drag, collisions and ground following still apply.
//! * **Dynamic** ([`PhysicsWorld::step_body_with_horizontal_acceleration`]):
//!   the caller supplies an acceleration and the body keeps its momentum.
//!   Air drag, Coulomb friction, slope sliding and wall restitution all act
//!   on the body.
//!
//! Every realism feature is opt-in through per-body or per-world settings whose
//! defaults reproduce the previous behaviour (no drag, no friction, no wall
//! bounce), so existing callers keep working unchanged.

use renderer::Vec3;

/// Impacts slower than this (m/s) are absorbed instead of bouncing.
const MIN_BOUNCE_SPEED: f32 = 1.0;
/// Horizontal speed (m/s) below which a supported body counts as at rest for static friction.
const REST_SPEED: f32 = 0.01;
/// Distance (m) under which a body's underside counts as touching the terrain.
const CONTACT_TOLERANCE: f32 = 1.0e-3;
/// Extra clearance (m) left after pushing a body out of an obstacle.
const SEPARATION_MARGIN: f32 = 1.0e-4;
/// Rise over run of the steepest terrain a supported body stays glued to when moving downhill.
const GROUND_SNAP_SLOPE: f32 = 1.0;
/// Longest simulated step; longer frames are clamped (no catch-up).
const MAX_STEP_SECONDS: f32 = 0.1;
const MAX_SUBSTEPS: f32 = 64.0;
const BISECTION_ITERATIONS: usize = 16;
const DEPENETRATION_ITERATIONS: usize = 4;
/// Offset (m) used for the finite-difference terrain gradient.
const TERRAIN_NORMAL_SAMPLE_DISTANCE: f32 = 0.05;

fn up() -> Vec3 {
    Vec3::new(0.0, 1.0, 0.0)
}

fn direction(value: f32) -> f32 {
    if value < 0.0 { -1.0 } else { 1.0 }
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Reads the x (axis 0) or z (any other axis) component.
fn axis_value(vector: Vec3, axis: usize) -> f32 {
    if axis == 0 { vector.x } else { vector.z }
}

fn with_axis(mut vector: Vec3, axis: usize, value: f32) -> Vec3 {
    if axis == 0 {
        vector.x = value;
    } else {
        vector.z = value;
    }
    vector
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollisionBox {
    min: Vec3,
    max: Vec3,
}

impl CollisionBox {
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Self {
            min: Vec3::new(min.x.min(max.x), min.y.min(max.y), min.z.min(max.z)),
            max: Vec3::new(min.x.max(max.x), min.y.max(max.y), min.z.max(max.z)),
        }
    }

    pub const fn min(&self) -> Vec3 {
        self.min
    }

    pub const fn max(&self) -> Vec3 {
        self.max
    }

    fn intersects_body(&self, position: Vec3, half_extents: Vec3, heading: f32) -> bool {
        if position.y + half_extents.y <= self.min.y || position.y - half_extents.y >= self.max.y {
            return false;
        }

        let box_center_x = (self.min.x + self.max.x) * 0.5;
        let box_center_z = (self.min.z + self.max.z) * 0.5;
        let box_half_x = (self.max.x - self.min.x) * 0.5;
        let box_half_z = (self.max.z - self.min.z) * 0.5;
        let offset_x = position.x - box_center_x;
        let offset_z = position.z - box_center_z;
        let (sin_heading, cos_heading) = heading.sin_cos();
        let sin_heading_abs = sin_heading.abs();
        let cos_heading_abs = cos_heading.abs();

        let body_radius_x = cos_heading_abs * half_extents.x + sin_heading_abs * half_extents.z;
        let body_radius_z = sin_heading_abs * half_extents.x + cos_heading_abs * half_extents.z;
        if offset_x.abs() >= box_half_x + body_radius_x
            || offset_z.abs() >= box_half_z + body_radius_z
        {
            return false;
        }

        let local_x = offset_x * cos_heading - offset_z * sin_heading;
        let local_z = offset_x * sin_heading + offset_z * cos_heading;
        let box_radius_x = box_half_x * cos_heading_abs + box_half_z * sin_heading_abs;
        let box_radius_z = box_half_x * sin_heading_abs + box_half_z * cos_heading_abs;
        local_x.abs() < half_extents.x + box_radius_x
            && local_z.abs() < half_extents.z + box_radius_z
    }

    /// Minimum translation that separates an overlapping body from this box,
    /// or `None` when they do not overlap. Uses the same separating axes as
    /// [`Self::intersects_body`] plus the vertical axis.
    fn penetration(&self, position: Vec3, half_extents: Vec3, heading: f32) -> Option<Vec3> {
        if !self.intersects_body(position, half_extents, heading) {
            return None;
        }

        let box_center_x = (self.min.x + self.max.x) * 0.5;
        let box_center_z = (self.min.z + self.max.z) * 0.5;
        let box_half_x = (self.max.x - self.min.x) * 0.5;
        let box_half_z = (self.max.z - self.min.z) * 0.5;
        let offset_x = position.x - box_center_x;
        let offset_z = position.z - box_center_z;
        let (sin_heading, cos_heading) = heading.sin_cos();
        let sin_heading_abs = sin_heading.abs();
        let cos_heading_abs = cos_heading.abs();

        let body_radius_x = cos_heading_abs * half_extents.x + sin_heading_abs * half_extents.z;
        let body_radius_z = sin_heading_abs * half_extents.x + cos_heading_abs * half_extents.z;
        let local_x = offset_x * cos_heading - offset_z * sin_heading;
        let local_z = offset_x * sin_heading + offset_z * cos_heading;
        let box_radius_x = box_half_x * cos_heading_abs + box_half_z * sin_heading_abs;
        let box_radius_z = box_half_x * sin_heading_abs + box_half_z * cos_heading_abs;

        let up_push = self.max.y - (position.y - half_extents.y);
        let down_push = (position.y + half_extents.y) - self.min.y;
        let mut best = if up_push <= down_push {
            (up_push, Vec3::new(0.0, up_push, 0.0))
        } else {
            (down_push, Vec3::new(0.0, -down_push, 0.0))
        };

        let overlap_x = box_half_x + body_radius_x - offset_x.abs();
        if overlap_x < best.0 {
            best = (
                overlap_x,
                Vec3::new(overlap_x * direction(offset_x), 0.0, 0.0),
            );
        }

        let overlap_z = box_half_z + body_radius_z - offset_z.abs();
        if overlap_z < best.0 {
            best = (
                overlap_z,
                Vec3::new(0.0, 0.0, overlap_z * direction(offset_z)),
            );
        }

        // The body's own axes in world space are (cos, -sin) and (sin, cos).
        let overlap_local_x = half_extents.x + box_radius_x - local_x.abs();
        if overlap_local_x < best.0 {
            let push = overlap_local_x * direction(local_x);
            best = (
                overlap_local_x,
                Vec3::new(cos_heading * push, 0.0, -sin_heading * push),
            );
        }

        let overlap_local_z = half_extents.z + box_radius_z - local_z.abs();
        if overlap_local_z < best.0 {
            let push = overlap_local_z * direction(local_z);
            best = (
                overlap_local_z,
                Vec3::new(sin_heading * push, 0.0, cos_heading * push),
            );
        }

        Some(best.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicsBody {
    position: Vec3,
    velocity: Vec3,
    half_extents: Vec3,
    heading: f32,
    vertical_restitution: f32,
    grounded: bool,
    ground_normal: Vec3,
    mass: f32,
    drag_coefficient: f32,
    static_friction: f32,
    kinetic_friction: f32,
    wall_restitution: f32,
    jump_speed: f32,
}

impl PhysicsBody {
    pub fn new(position: Vec3, half_extents: Vec3) -> Self {
        Self {
            position,
            velocity: Vec3::default(),
            half_extents: Vec3::new(
                half_extents.x.abs(),
                half_extents.y.abs(),
                half_extents.z.abs(),
            ),
            heading: 0.0,
            vertical_restitution: 0.0,
            grounded: false,
            ground_normal: up(),
            mass: 1.0,
            drag_coefficient: 0.0,
            static_friction: 0.0,
            kinetic_friction: 0.0,
            wall_restitution: 0.0,
            jump_speed: 5.0,
        }
    }

    pub const fn position(&self) -> Vec3 {
        self.position
    }

    pub const fn velocity(&self) -> Vec3 {
        self.velocity
    }

    pub fn set_vertical_velocity(&mut self, velocity: f32) {
        self.velocity.y = if velocity.is_finite() { velocity } else { 0.0 };
    }

    /// Overwrites the horizontal velocity (m/s), e.g. to launch a body that is
    /// then driven by [`PhysicsWorld::step_body_with_horizontal_acceleration`].
    pub fn set_horizontal_velocity(&mut self, x: f32, z: f32) {
        self.velocity.x = finite_or_zero(x);
        self.velocity.z = finite_or_zero(z);
    }

    /// Instantly changes the velocity by `impulse / mass` (N·s).
    pub fn apply_impulse(&mut self, impulse: Vec3) {
        self.velocity.x += finite_or_zero(impulse.x) / self.mass;
        self.velocity.y += finite_or_zero(impulse.y) / self.mass;
        self.velocity.z += finite_or_zero(impulse.z) / self.mass;
    }

    pub fn set_vertical_restitution(&mut self, restitution: f32) {
        self.vertical_restitution = if restitution.is_finite() {
            restitution.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// Fraction of the speed kept (and reversed) when the body hits a wall.
    /// Only matters in dynamic stepping, where velocity persists between steps.
    pub fn set_wall_restitution(&mut self, restitution: f32) {
        self.wall_restitution = if restitution.is_finite() {
            restitution.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// Mass in kilograms. Invalid or non-positive values are ignored.
    pub fn set_mass(&mut self, mass: f32) {
        if mass.is_finite() && mass > 0.0 {
            self.mass = mass;
        }
    }

    /// Drag coefficient `Cd` of the body (about 1.05 for a cube, 0.04 for a
    /// streamlined shape). `0` disables air drag.
    pub fn set_drag_coefficient(&mut self, coefficient: f32) {
        self.drag_coefficient = non_negative(coefficient);
    }

    /// Coulomb friction coefficients against the ground. The kinetic value is
    /// capped by the static one, as it is for real materials.
    pub fn set_friction(&mut self, static_coefficient: f32, kinetic_coefficient: f32) {
        self.static_friction = non_negative(static_coefficient);
        self.kinetic_friction = non_negative(kinetic_coefficient).min(self.static_friction);
    }

    /// Launch speed (m/s) of a jump.
    pub fn set_jump_speed(&mut self, speed: f32) {
        self.jump_speed = non_negative(speed);
    }

    pub const fn half_extents(&self) -> Vec3 {
        self.half_extents
    }

    pub const fn heading(&self) -> f32 {
        self.heading
    }

    pub const fn is_grounded(&self) -> bool {
        self.grounded
    }

    /// Unit normal of the surface the body stands on (straight up when airborne).
    pub const fn ground_normal(&self) -> Vec3 {
        self.ground_normal
    }

    pub const fn mass(&self) -> f32 {
        self.mass
    }
}

pub struct PhysicsWorld {
    ground_height: f32,
    terrain_height_at: Option<fn(f32, f32) -> f32>,
    gravity: f32,
    air_density: f32,
    collision_boxes: Vec<CollisionBox>,
}

impl PhysicsWorld {
    pub fn new(ground_height: f32, gravity: f32) -> Self {
        Self {
            ground_height,
            terrain_height_at: None,
            gravity,
            air_density: 1.225,
            collision_boxes: Vec::new(),
        }
    }

    pub fn set_terrain_height_function(&mut self, height_at: fn(f32, f32) -> f32) {
        self.terrain_height_at = Some(height_at);
    }

    /// Air density in kg/m³ (sea level is 1.225). Only affects bodies with a drag coefficient.
    pub fn set_air_density(&mut self, density: f32) {
        self.air_density = non_negative(density);
    }

    pub fn add_collision_box(&mut self, collision_box: CollisionBox) {
        self.collision_boxes.push(collision_box);
    }

    pub fn collision_boxes(&self) -> &[CollisionBox] {
        &self.collision_boxes
    }

    /// Height of the ground (terrain or flat floor, whichever is higher) at `(x, z)`.
    pub fn ground_height_at(&self, x: f32, z: f32) -> f32 {
        self.terrain_height_at
            .map(|height_at| height_at(x, z))
            .filter(|height| height.is_finite())
            .unwrap_or(self.ground_height)
            .max(self.ground_height)
    }

    /// Unit surface normal of the ground at `(x, z)`, from the terrain gradient.
    pub fn ground_normal_at(&self, x: f32, z: f32) -> Vec3 {
        if self.terrain_height_at.is_none() {
            return up();
        }

        let e = TERRAIN_NORMAL_SAMPLE_DISTANCE;
        let slope_x =
            (self.ground_height_at(x + e, z) - self.ground_height_at(x - e, z)) / (2.0 * e);
        let slope_z =
            (self.ground_height_at(x, z + e) - self.ground_height_at(x, z - e)) / (2.0 * e);
        let inverse_length = 1.0 / (slope_x * slope_x + 1.0 + slope_z * slope_z).sqrt();
        Vec3::new(
            -slope_x * inverse_length,
            inverse_length,
            -slope_z * inverse_length,
        )
    }

    /// Speed (m/s) at which a body falling flat-on stops accelerating, or
    /// `None` when there is no drag or no downward gravity.
    pub fn terminal_velocity(&self, body: &PhysicsBody) -> Option<f32> {
        let area = 4.0 * body.half_extents.x * body.half_extents.z;
        let drag_per_speed_squared =
            0.5 * self.air_density * body.drag_coefficient * area / body.mass;
        if drag_per_speed_squared <= 0.0 || self.gravity >= 0.0 {
            return None;
        }
        Some((-self.gravity / drag_per_speed_squared).sqrt())
    }

    pub fn set_body_heading(&self, body: &mut PhysicsBody, heading: f32) {
        if !heading.is_finite() {
            return;
        }

        let angle_delta = (heading - body.heading + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let target_heading = body.heading + angle_delta;
        if !self.body_intersects_collision_box(body, body.position, target_heading) {
            body.heading = target_heading;
            return;
        }

        let mut safe_fraction = 0.0;
        let mut blocked_fraction = 1.0;
        for _ in 0..BISECTION_ITERATIONS {
            let fraction = (safe_fraction + blocked_fraction) * 0.5;
            let candidate_heading = body.heading + angle_delta * fraction;
            if self.body_intersects_collision_box(body, body.position, candidate_heading) {
                blocked_fraction = fraction;
            } else {
                safe_fraction = fraction;
            }
        }
        body.heading += angle_delta * safe_fraction;
    }

    fn body_intersects_collision_box(
        &self,
        body: &PhysicsBody,
        position: Vec3,
        heading: f32,
    ) -> bool {
        self.collision_boxes
            .iter()
            .any(|box_| box_.intersects_body(position, body.half_extents, heading))
    }

    /// Kinematic step: the horizontal velocity is imposed by the caller.
    pub fn step_body(
        &self,
        body: &mut PhysicsBody,
        horizontal_velocity: Vec3,
        jump: bool,
        delta_seconds: f32,
    ) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        let delta_seconds = delta_seconds.min(MAX_STEP_SECONDS);
        body.velocity.x = finite_or_zero(horizontal_velocity.x);
        body.velocity.z = finite_or_zero(horizontal_velocity.z);
        self.integrate_body(body, Vec3::default(), jump, delta_seconds, false);
    }

    /// Dynamic step: horizontal momentum persists and is changed by the
    /// supplied acceleration (m/s²), air drag, friction and slope gravity.
    pub fn step_body_with_horizontal_acceleration(
        &self,
        body: &mut PhysicsBody,
        horizontal_acceleration: Vec3,
        jump: bool,
        delta_seconds: f32,
    ) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        let delta_seconds = delta_seconds.min(MAX_STEP_SECONDS);
        let acceleration = Vec3::new(
            finite_or_zero(horizontal_acceleration.x),
            0.0,
            finite_or_zero(horizontal_acceleration.z),
        );
        self.integrate_body(body, acceleration, jump, delta_seconds, true);
    }

    /// Pushes a body that starts inside an obstacle (spawned there, or left
    /// there by a moving obstacle) out along the shortest direction.
    fn depenetrate(&self, body: &mut PhysicsBody) {
        for _ in 0..DEPENETRATION_ITERATIONS {
            let mut moved = false;
            for box_ in &self.collision_boxes {
                let Some(push) = box_.penetration(body.position, body.half_extents, body.heading)
                else {
                    continue;
                };

                let length = (push.x * push.x + push.y * push.y + push.z * push.z).sqrt();
                let scale = if length > 0.0 {
                    (length + SEPARATION_MARGIN) / length
                } else {
                    1.0
                };
                body.position.x += push.x * scale;
                body.position.y += push.y * scale;
                body.position.z += push.z * scale;

                if push.x * body.velocity.x < 0.0 {
                    body.velocity.x = 0.0;
                }
                if push.z * body.velocity.z < 0.0 {
                    body.velocity.z = 0.0;
                }
                if push.y > 0.0 {
                    body.velocity.y = body.velocity.y.max(0.0);
                    body.grounded = true;
                    body.ground_normal = up();
                } else if push.y < 0.0 {
                    body.velocity.y = body.velocity.y.min(0.0);
                }
                moved = true;
            }
            if !moved {
                break;
            }
        }
    }

    fn integrate_body(
        &self,
        body: &mut PhysicsBody,
        acceleration: Vec3,
        jump: bool,
        delta_seconds: f32,
        dynamic: bool,
    ) {
        self.depenetrate(body);

        if jump && body.grounded {
            body.velocity.y = body.jump_speed;
            body.grounded = false;
        }

        // Size the substeps from the fastest speed reached during the step.
        let max_displacement = (body.velocity.x.abs() + acceleration.x.abs() * delta_seconds)
            .max(body.velocity.y.abs() + self.gravity.abs() * delta_seconds)
            .max(body.velocity.z.abs() + acceleration.z.abs() * delta_seconds)
            * delta_seconds;
        let smallest_extent = body
            .half_extents
            .x
            .min(body.half_extents.y)
            .min(body.half_extents.z)
            .max(0.05);
        let substeps = (max_displacement / smallest_extent)
            .ceil()
            .clamp(1.0, MAX_SUBSTEPS) as usize;
        let step_seconds = delta_seconds / substeps as f32;

        let mut was_grounded = body.grounded;
        body.grounded = false;

        for _ in 0..substeps {
            let start_velocity = body.velocity;
            let supported = was_grounded
                || (start_velocity.y <= 0.0 && self.terrain_gap(body) <= CONTACT_TOLERANCE);
            let normal = supported.then(|| {
                if was_grounded {
                    body.ground_normal
                } else {
                    self.ground_normal_at(body.position.x, body.position.z)
                }
            });

            let mut end_velocity = start_velocity;
            if dynamic {
                self.accelerate_horizontally(
                    body,
                    &mut end_velocity,
                    acceleration,
                    normal,
                    step_seconds,
                );
            }
            end_velocity.y += self.gravity * step_seconds;
            self.apply_drag(body, &mut end_velocity, step_seconds, dynamic);

            // Trapezoidal position update: exact for constant acceleration.
            let displacement = Vec3::new(
                0.5 * (start_velocity.x + end_velocity.x) * step_seconds,
                0.5 * (start_velocity.y + end_velocity.y) * step_seconds,
                0.5 * (start_velocity.z + end_velocity.z) * step_seconds,
            );
            body.velocity = end_velocity;

            self.move_horizontal_axis(body, 0, displacement.x);
            self.move_horizontal_axis(body, 2, displacement.z);
            if supported && start_velocity.y <= 0.0 {
                self.snap_to_ground(body, displacement.x.abs() + displacement.z.abs());
            }

            body.grounded = false;
            self.move_vertical(body, displacement.y);
            was_grounded = body.grounded;
        }

        if !body.grounded {
            body.ground_normal = up();
        }
    }

    /// Distance from the body's underside to the ground below its centre.
    fn terrain_gap(&self, body: &PhysicsBody) -> f32 {
        body.position.y
            - body.half_extents.y
            - self.ground_height_at(body.position.x, body.position.z)
    }

    /// Keeps a supported body on the terrain when it walks or slides downhill
    /// instead of briefly going airborne at every step.
    fn snap_to_ground(&self, body: &mut PhysicsBody, travelled: f32) {
        let ground_y =
            self.ground_height_at(body.position.x, body.position.z) + body.half_extents.y;
        let gap = body.position.y - ground_y;
        if gap > 0.0 && gap <= travelled * GROUND_SNAP_SLOPE + CONTACT_TOLERANCE {
            body.position.y = ground_y;
            if body.velocity.y >= -MIN_BOUNCE_SPEED {
                body.velocity.y = 0.0;
            }
        }
    }

    /// Applies the commanded acceleration, gravity along a slope, and Coulomb
    /// friction to the horizontal velocity. All quantities are horizontal
    /// projections of the along-slope ones, hence the extra `n.y` factor in the
    /// friction limit.
    fn accelerate_horizontally(
        &self,
        body: &PhysicsBody,
        velocity: &mut Vec3,
        acceleration: Vec3,
        normal: Option<Vec3>,
        step_seconds: f32,
    ) {
        let mut ax = acceleration.x;
        let mut az = acceleration.z;
        let mut friction_limit = 0.0;
        if let Some(n) = normal {
            let g = -self.gravity;
            if g > 0.0 {
                ax += g * n.y * n.x;
                az += g * n.y * n.z;
                friction_limit = g * n.y * n.y;
            }
        }

        if friction_limit > 0.0
            && body.static_friction > 0.0
            && velocity.x.hypot(velocity.z) <= REST_SPEED
            && ax.hypot(az) <= body.static_friction * friction_limit
        {
            velocity.x = 0.0;
            velocity.z = 0.0;
            return;
        }

        velocity.x += ax * step_seconds;
        velocity.z += az * step_seconds;

        if friction_limit > 0.0 && body.kinetic_friction > 0.0 {
            let speed = velocity.x.hypot(velocity.z);
            if speed > 0.0 {
                // Friction can stop the body but never reverse it.
                let reduced =
                    (speed - body.kinetic_friction * friction_limit * step_seconds).max(0.0);
                let scale = reduced / speed;
                velocity.x *= scale;
                velocity.z *= scale;
            }
        }
    }

    /// Quadratic air drag, `F = ½ ρ Cd A |v| v`, with the frontal area of the
    /// box projected along the direction of motion. Integrated implicitly, so it
    /// is stable for any step size and converges to the exact terminal velocity.
    /// With imposed horizontal velocity only the vertical component is damped.
    fn apply_drag(
        &self,
        body: &PhysicsBody,
        velocity: &mut Vec3,
        step_seconds: f32,
        include_horizontal: bool,
    ) {
        if body.drag_coefficient <= 0.0 || self.air_density <= 0.0 {
            return;
        }

        let speed =
            (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt();
        if speed <= 0.0 {
            return;
        }

        let (sin_heading, cos_heading) = body.heading.sin_cos();
        let local_x = velocity.x * cos_heading - velocity.z * sin_heading;
        let local_z = velocity.x * sin_heading + velocity.z * cos_heading;
        let e = body.half_extents;
        let projected_area = (local_x.abs() * 4.0 * e.y * e.z
            + velocity.y.abs() * 4.0 * e.x * e.z
            + local_z.abs() * 4.0 * e.x * e.y)
            / speed;
        let drag_per_speed =
            0.5 * self.air_density * body.drag_coefficient * projected_area / body.mass;
        let factor = 1.0 / (1.0 + drag_per_speed * speed * step_seconds);

        velocity.y *= factor;
        if include_horizontal {
            velocity.x *= factor;
            velocity.z *= factor;
        }
    }

    fn move_horizontal_axis(&self, body: &mut PhysicsBody, axis: usize, delta: f32) {
        if delta == 0.0 {
            return;
        }

        let start = axis_value(body.position, axis);
        let target = start + delta;
        let mut resolved = target;
        let target_position = with_axis(body.position, axis, target);
        if self.body_intersects_collision_box(body, target_position, body.heading) {
            let mut safe_fraction = 0.0;
            let mut blocked_fraction = 1.0;
            for _ in 0..BISECTION_ITERATIONS {
                let fraction = (safe_fraction + blocked_fraction) * 0.5;
                let candidate = with_axis(body.position, axis, start + delta * fraction);
                if self.body_intersects_collision_box(body, candidate, body.heading) {
                    blocked_fraction = fraction;
                } else {
                    safe_fraction = fraction;
                }
            }
            resolved = start + delta * safe_fraction;

            let impact_velocity = axis_value(body.velocity, axis);
            let rebound = if body.wall_restitution > 0.0 && impact_velocity.abs() > MIN_BOUNCE_SPEED
            {
                -impact_velocity * body.wall_restitution
            } else {
                0.0
            };
            body.velocity = with_axis(body.velocity, axis, rebound);
        }

        body.position = with_axis(body.position, axis, resolved);
    }

    fn move_vertical(&self, body: &mut PhysicsBody, delta: f32) {
        let target_y = body.position.y + delta;
        let mut resolved_y = target_y;
        let mut candidate = body.position;
        candidate.y = target_y;
        let mut box_floor = f32::NEG_INFINITY;

        for box_ in &self.collision_boxes {
            if !box_.intersects_body(candidate, body.half_extents, body.heading) {
                continue;
            }

            if delta < 0.0 {
                let floor = box_.max.y + body.half_extents.y;
                resolved_y = resolved_y.max(floor);
                box_floor = box_floor.max(floor);
            } else if delta > 0.0 {
                resolved_y = resolved_y.min(box_.min.y - body.half_extents.y);
            }
        }

        let terrain_floor =
            self.ground_height_at(body.position.x, body.position.z) + body.half_extents.y;
        resolved_y = resolved_y.max(terrain_floor);

        if resolved_y > target_y {
            // Pushed up by a floor. A body still rising faster than the floor
            // (jumping uphill) is not landing.
            if body.velocity.y <= 0.0 {
                let rebound_velocity = if body.velocity.y < -MIN_BOUNCE_SPEED {
                    -body.velocity.y * body.vertical_restitution
                } else {
                    0.0
                };
                body.velocity.y = rebound_velocity;
                body.grounded = rebound_velocity == 0.0;
                if body.grounded {
                    body.ground_normal = if box_floor >= terrain_floor {
                        up()
                    } else {
                        self.ground_normal_at(body.position.x, body.position.z)
                    };
                }
            }
        } else if resolved_y < target_y {
            // Pushed down by a ceiling.
            body.velocity.y = 0.0;
            body.grounded = false;
        }
        body.position.y = resolved_y;
    }
}

#[cfg(test)]
mod tests {
    use super::{CollisionBox, PhysicsBody, PhysicsWorld};
    use renderer::Vec3;

    fn sloped_ground(x: f32, _z: f32) -> f32 {
        -1.0 + x * 0.25
    }

    fn half_slope(x: f32, _z: f32) -> f32 {
        0.5 * x
    }

    fn unit_body(position: Vec3) -> PhysicsBody {
        PhysicsBody::new(position, Vec3::new(0.5, 0.5, 0.5))
    }

    #[test]
    fn bodies_follow_the_configured_ground_height() {
        let mut world = PhysicsWorld::new(-1.0, -9.81);
        world.set_terrain_height_function(sloped_ground);
        let mut body = PhysicsBody::new(Vec3::new(0.0, -0.5, 0.0), Vec3::new(0.5, 0.5, 0.5));

        for _ in 0..20 {
            world.step_body(&mut body, Vec3::new(1.0, 0.0, 0.0), false, 0.1);
        }

        assert!((body.position().x - 2.0).abs() < 0.001);
        assert!((body.position().y - 0.0).abs() < 0.02);
        assert!(body.is_grounded());
    }

    #[test]
    fn horizontal_acceleration_preserves_and_changes_momentum() {
        let world = PhysicsWorld::new(-1.0, -9.81);
        let mut body = PhysicsBody::new(Vec3::new(0.0, -0.5, 0.0), Vec3::new(0.5, 0.5, 0.5));
        world.step_body(&mut body, Vec3::new(0.0, 0.0, 2.0), false, 0.1);
        world.step_body_with_horizontal_acceleration(
            &mut body,
            Vec3::new(2.0, 0.0, 0.0),
            false,
            0.1,
        );

        assert!((body.velocity().x - 0.2).abs() < 1e-6);
        assert!((body.velocity().z - 2.0).abs() < 1e-6);
        assert!(body.position().x > 0.0);
    }

    #[test]
    fn rotated_body_ignores_obstacles_outside_its_oriented_footprint() {
        let mut world = PhysicsWorld::new(-10.0, 0.0);
        world.add_collision_box(CollisionBox::new(
            Vec3::new(-0.2, -0.3, 1.0),
            Vec3::new(0.2, 0.3, 2.0),
        ));
        let mut body = PhysicsBody::new(Vec3::default(), Vec3::new(0.3, 0.3, 2.0));
        world.set_body_heading(&mut body, std::f32::consts::FRAC_PI_2);

        world.step_body(&mut body, Vec3::new(1.0, 0.0, 0.0), false, 0.1);

        assert!(body.position().x > 0.09);
    }

    #[test]
    fn rotated_body_stops_at_an_obstacle_along_its_long_axis() {
        let mut world = PhysicsWorld::new(-10.0, 0.0);
        world.add_collision_box(CollisionBox::new(
            Vec3::new(1.0, -1.0, -0.2),
            Vec3::new(2.0, 1.0, 0.2),
        ));
        let mut body = PhysicsBody::new(Vec3::new(-4.0, 0.0, 0.0), Vec3::new(0.3, 0.3, 2.0));
        world.set_body_heading(&mut body, std::f32::consts::FRAC_PI_2);

        for _ in 0..50 {
            world.step_body(&mut body, Vec3::new(10.0, 0.0, 0.0), false, 0.1);
        }

        assert!((body.position().x + 1.0).abs() < 0.001);
        assert_eq!(body.velocity().x, 0.0);
    }

    #[test]
    fn free_fall_matches_constant_acceleration_kinematics() {
        let world = PhysicsWorld::new(-1.0e6, -10.0);
        let mut body = unit_body(Vec3::new(0.0, 100.0, 0.0));

        for _ in 0..20 {
            world.step_body(&mut body, Vec3::default(), false, 0.1);
        }

        // y = 100 - ½·10·2², v = -10·2
        assert!((body.position().y - 80.0).abs() < 0.01);
        assert!((body.velocity().y + 20.0).abs() < 1e-3);
    }

    #[test]
    fn falling_body_reaches_the_analytic_terminal_velocity() {
        let world = PhysicsWorld::new(-1.0e6, -9.81);
        let mut body = unit_body(Vec3::default());
        body.set_mass(10.0);
        body.set_drag_coefficient(1.05);

        let expected = world.terminal_velocity(&body).expect("drag is enabled");
        let by_hand = (2.0f32 * 10.0 * 9.81 / (1.225 * 1.05 * 1.0)).sqrt();
        assert!((expected - by_hand).abs() < 1e-3);

        for _ in 0..200 {
            world.step_body(&mut body, Vec3::default(), false, 0.05);
        }

        assert!((-body.velocity().y - expected).abs() < 0.01 * expected);
    }

    #[test]
    fn drag_is_disabled_by_default() {
        let world = PhysicsWorld::new(-1.0e6, -9.81);
        let body = unit_body(Vec3::default());
        assert!(world.terminal_velocity(&body).is_none());
    }

    #[test]
    fn kinetic_friction_stops_a_sliding_body_at_the_expected_distance() {
        let world = PhysicsWorld::new(-1.0, -9.81);
        let mut body = unit_body(Vec3::new(0.0, -0.5, 0.0));
        body.set_friction(0.5, 0.5);
        world.step_body_with_horizontal_acceleration(&mut body, Vec3::default(), false, 0.01);
        assert!(body.is_grounded());

        body.set_horizontal_velocity(5.0, 0.0);
        for _ in 0..200 {
            world.step_body_with_horizontal_acceleration(&mut body, Vec3::default(), false, 0.01);
        }

        // d = v² / (2 μ g)
        let expected = 25.0 / (2.0 * 0.5 * 9.81);
        assert!((body.position().x - expected).abs() < 0.01);
        assert_eq!(body.velocity().x, 0.0);
    }

    #[test]
    fn frictionless_ground_preserves_momentum() {
        let world = PhysicsWorld::new(-1.0, -9.81);
        let mut body = unit_body(Vec3::new(0.0, -0.5, 0.0));
        world.step_body_with_horizontal_acceleration(&mut body, Vec3::default(), false, 0.01);
        body.set_horizontal_velocity(3.0, 0.0);

        for _ in 0..100 {
            world.step_body_with_horizontal_acceleration(&mut body, Vec3::default(), false, 0.01);
        }

        assert!((body.velocity().x - 3.0).abs() < 1e-5);
        assert!((body.position().x - 3.0).abs() < 1e-3);
    }

    #[test]
    fn static_friction_holds_a_body_on_a_gentle_slope() {
        // tan(θ) = 0.5 < μs = 0.8
        let mut world = PhysicsWorld::new(-100.0, -9.81);
        world.set_terrain_height_function(half_slope);
        let mut body = unit_body(Vec3::new(0.0, 0.5, 0.0));
        body.set_friction(0.8, 0.6);

        for _ in 0..40 {
            world.step_body_with_horizontal_acceleration(&mut body, Vec3::default(), false, 0.05);
        }

        assert!(body.position().x.abs() < 0.01);
        assert!(body.is_grounded());
    }

    #[test]
    fn body_slides_down_a_slope_steeper_than_friction_allows() {
        // tan(θ) = 0.5 > μs = 0.2
        let mut world = PhysicsWorld::new(-100.0, -9.81);
        world.set_terrain_height_function(half_slope);
        let mut body = unit_body(Vec3::new(0.0, 0.5, 0.0));
        body.set_friction(0.2, 0.1);

        for _ in 0..40 {
            world.step_body_with_horizontal_acceleration(&mut body, Vec3::default(), false, 0.05);
        }

        let position = body.position();
        assert!(position.x < -1.0, "slid to x = {}", position.x);
        assert!(body.is_grounded());
        assert!((position.y - (0.5 * position.x + 0.5)).abs() < 0.01);
        assert!(body.ground_normal().x > 0.0 || body.ground_normal().x < 0.0);
    }

    #[test]
    fn ground_normal_is_perpendicular_to_the_slope() {
        let mut world = PhysicsWorld::new(-100.0, -9.81);
        world.set_terrain_height_function(half_slope);

        let normal = world.ground_normal_at(0.0, 0.0);

        assert!((normal.x + 0.4472).abs() < 1e-3);
        assert!((normal.y - 0.8944).abs() < 1e-3);
        assert!(normal.z.abs() < 1e-6);
    }

    #[test]
    fn bodies_bounce_off_walls_with_restitution() {
        let mut world = PhysicsWorld::new(-100.0, 0.0);
        world.add_collision_box(CollisionBox::new(
            Vec3::new(2.0, -1.0, -1.0),
            Vec3::new(3.0, 1.0, 1.0),
        ));
        let mut body = unit_body(Vec3::default());
        body.set_wall_restitution(0.5);
        body.set_horizontal_velocity(10.0, 0.0);

        let mut bounced = false;
        for _ in 0..10 {
            world.step_body_with_horizontal_acceleration(&mut body, Vec3::default(), false, 0.1);
            if body.velocity().x < 0.0 {
                assert!((body.velocity().x + 5.0).abs() < 1e-3);
                bounced = true;
                break;
            }
        }
        assert!(bounced);
    }

    #[test]
    fn overlapping_bodies_are_pushed_out_the_short_way() {
        let mut world = PhysicsWorld::new(-100.0, 0.0);
        world.add_collision_box(CollisionBox::new(
            Vec3::new(0.0, -1.0, -1.0),
            Vec3::new(1.0, 1.0, 1.0),
        ));
        let mut body = unit_body(Vec3::new(0.9, 0.0, 0.0));

        world.step_body(&mut body, Vec3::default(), false, 0.016);

        assert!(body.position().x >= 1.5 && body.position().x < 1.51);
        assert!(body.position().y.abs() < 1e-3);
    }

    #[test]
    fn landing_on_a_box_is_stable_and_reports_flat_ground() {
        let mut world = PhysicsWorld::new(-100.0, -9.81);
        world.add_collision_box(CollisionBox::new(
            Vec3::new(-2.0, -1.0, -2.0),
            Vec3::new(2.0, 0.0, 2.0),
        ));
        let mut body = unit_body(Vec3::new(0.0, 3.0, 0.0));

        for _ in 0..100 {
            world.step_body(&mut body, Vec3::default(), false, 0.05);
        }

        assert!(body.is_grounded());
        assert!((body.position().y - 0.5).abs() < 0.01);
        assert!(body.velocity().y.abs() < 1e-6);
        assert_eq!(body.ground_normal(), Vec3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn vertical_restitution_returns_the_expected_fraction_of_impact_speed() {
        let world = PhysicsWorld::new(-1.0, -10.0);
        let mut body = unit_body(Vec3::new(0.0, 10.0, 0.0));
        body.set_vertical_restitution(0.5);

        let mut rebound = None;
        for _ in 0..400 {
            world.step_body(&mut body, Vec3::default(), false, 0.01);
            if body.velocity().y > 0.0 {
                rebound = Some(body.velocity().y);
                break;
            }
        }

        // Falls 10.5 m before touching down.
        let expected = 0.5 * (2.0f32 * 10.0 * 10.5).sqrt();
        let rebound = rebound.expect("the body should bounce");
        assert!((rebound - expected).abs() < 0.2, "rebound {rebound}");
    }

    #[test]
    fn supported_body_preserves_hard_downward_velocity_until_contact() {
        let world = PhysicsWorld::new(-1.0, -9.81);
        let mut body = PhysicsBody::new(Vec3::new(0.0, -0.35, 0.0), Vec3::new(0.9, 0.65, 1.4));
        body.set_vertical_restitution(0.2);
        body.set_vertical_velocity(-4.0);

        world.step_body(&mut body, Vec3::default(), false, 0.05);

        assert!(body.velocity().y > 0.0, "hard contact should rebound");
        assert!(
            !body.is_grounded(),
            "the body should leave the ground briefly"
        );
    }

    #[test]
    fn jump_reaches_the_ballistic_apex_and_lands_again() {
        let world = PhysicsWorld::new(-1.0, -9.81);
        let mut body = unit_body(Vec3::new(0.0, -0.5, 0.0));
        world.step_body(&mut body, Vec3::default(), false, 0.01);
        assert!(body.is_grounded());

        let start_y = body.position().y;
        let mut apex = start_y;
        world.step_body(&mut body, Vec3::default(), true, 0.01);
        for _ in 0..120 {
            apex = apex.max(body.position().y);
            world.step_body(&mut body, Vec3::default(), false, 0.01);
        }

        // h = v² / (2 g)
        let expected = 25.0 / (2.0 * 9.81);
        assert!((apex - start_y - expected).abs() < 0.02);
        assert!(body.is_grounded());
        assert!((body.position().y - start_y).abs() < 1e-3);
    }
}
