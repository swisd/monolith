use renderer::Vec3;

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

    fn intersects_body(&self, position: Vec3, half_extents: Vec3) -> bool {
        position.x + half_extents.x > self.min.x
            && position.x - half_extents.x < self.max.x
            && position.y + half_extents.y > self.min.y
            && position.y - half_extents.y < self.max.y
            && position.z + half_extents.z > self.min.z
            && position.z - half_extents.z < self.max.z
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicsBody {
    position: Vec3,
    velocity: Vec3,
    half_extents: Vec3,
    grounded: bool,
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
            grounded: false,
        }
    }

    pub const fn position(&self) -> Vec3 {
        self.position
    }

    pub const fn velocity(&self) -> Vec3 {
        self.velocity
    }

    pub const fn half_extents(&self) -> Vec3 {
        self.half_extents
    }

    pub const fn is_grounded(&self) -> bool {
        self.grounded
    }
}

pub struct PhysicsWorld {
    ground_height: f32,
    gravity: f32,
    collision_boxes: Vec<CollisionBox>,
}

impl PhysicsWorld {
    pub fn new(ground_height: f32, gravity: f32) -> Self {
        Self {
            ground_height,
            gravity,
            collision_boxes: Vec::new(),
        }
    }

    pub fn add_collision_box(&mut self, collision_box: CollisionBox) {
        self.collision_boxes.push(collision_box);
    }

    pub fn collision_boxes(&self) -> &[CollisionBox] {
        &self.collision_boxes
    }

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

        let delta_seconds = delta_seconds.min(0.1);
        body.velocity.x = if horizontal_velocity.x.is_finite() {
            horizontal_velocity.x
        } else {
            0.0
        };
        body.velocity.z = if horizontal_velocity.z.is_finite() {
            horizontal_velocity.z
        } else {
            0.0
        };
        if jump && body.grounded {
            body.velocity.y = 5.0;
            body.grounded = false;
        }

        let max_displacement = (body.velocity.x * delta_seconds)
            .abs()
            .max((body.velocity.y * delta_seconds).abs())
            .max((body.velocity.z * delta_seconds).abs());
        let smallest_extent = body
            .half_extents
            .x
            .min(body.half_extents.y)
            .min(body.half_extents.z)
            .max(0.05);
        let substeps = (max_displacement / smallest_extent).ceil().clamp(1.0, 64.0) as usize;
        let step_seconds = delta_seconds / substeps as f32;
        body.grounded = false;

        for _ in 0..substeps {
            body.velocity.y += self.gravity * step_seconds;
            self.move_horizontal_axis(body, 0, body.velocity.x * step_seconds);
            self.move_horizontal_axis(body, 2, body.velocity.z * step_seconds);
            self.move_vertical(body, body.velocity.y * step_seconds);
        }
    }

    fn move_horizontal_axis(&self, body: &mut PhysicsBody, axis: usize, delta: f32) {
        if delta == 0.0 {
            return;
        }

        let mut candidate = body.position;
        let (start, target, half_extent) = if axis == 0 {
            (
                body.position.x,
                body.position.x + delta,
                body.half_extents.x,
            )
        } else {
            (
                body.position.z,
                body.position.z + delta,
                body.half_extents.z,
            )
        };
        let mut resolved = target;
        if axis == 0 {
            candidate.x = target;
        } else {
            candidate.z = target;
        }

        for box_ in &self.collision_boxes {
            if !box_.intersects_body(candidate, body.half_extents) {
                continue;
            }

            let (box_min, box_max) = if axis == 0 {
                (box_.min.x, box_.max.x)
            } else {
                (box_.min.z, box_.max.z)
            };
            if delta > 0.0 {
                let contact = box_min - half_extent;
                if start <= contact {
                    resolved = resolved.min(contact);
                }
            } else {
                let contact = box_max + half_extent;
                if start >= contact {
                    resolved = resolved.max(contact);
                }
            }
        }

        if axis == 0 {
            candidate.x = resolved;
        } else {
            candidate.z = resolved;
        }

        if resolved != target {
            if axis == 0 {
                body.velocity.x = 0.0;
            } else {
                body.velocity.z = 0.0;
            }
        }
        body.position = candidate;
    }

    fn move_vertical(&self, body: &mut PhysicsBody, delta: f32) {
        let target_y = body.position.y + delta;
        let mut resolved_y = target_y;
        let mut candidate = body.position;
        candidate.y = target_y;

        for box_ in &self.collision_boxes {
            if !box_.intersects_body(candidate, body.half_extents) {
                continue;
            }

            if delta < 0.0 {
                resolved_y = resolved_y.max(box_.max.y + body.half_extents.y);
            } else if delta > 0.0 {
                resolved_y = resolved_y.min(box_.min.y - body.half_extents.y);
            }
        }

        resolved_y = resolved_y.max(self.ground_height + body.half_extents.y);
        if resolved_y != target_y {
            body.velocity.y = 0.0;
            body.grounded = delta < 0.0;
        }
        body.position.y = resolved_y;
    }
}
