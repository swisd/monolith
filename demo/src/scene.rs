use engine::{Engine, PhysicsBody};
use renderer::Vec3;
use std::sync::OnceLock;

use crate::assets::Model;
use crate::gameplay::{
    GROUND_HEIGHT, PLAYER_HALF_HEIGHT, PLAYER_RADIUS, TERRAIN_BOULDERS, TRAIL_CACHE_POSITIONS,
    TrailCacheState, terrain_height_at,
};

pub(crate) const SCENE_BACKGROUND_COLOR: (u32, u32, u32) = (12, 16, 28);
const GROUND_COLOR: (u32, u32, u32) = (48, 96, 56);
pub(crate) const GROUND_TILE_ALT_COLOR: (u32, u32, u32) = (40, 80, 48);
const GROUND_TILE_SIZE: f32 = 8.0;
const GROUND_TILE_SUBDIVISIONS: usize = 2;
const GROUND_RENDER_DISTANCE: f32 = 56.0;
const GROUND_TEXTURE_DISTANCE: f32 = 24.0;
const TREE_SPACING: f32 = 24.0;
const TREE_RENDER_DISTANCE: f32 = 40.0;
pub(crate) const SKY_TOP_COLOR: (u32, u32, u32) = (35, 75, 135);
pub(crate) const SKY_HORIZON_COLOR: (u32, u32, u32) = (162, 202, 220);
const SKY_BOTTOM_COLOR: (u32, u32, u32) = (105, 154, 181);
pub(crate) const SKY_SUN_COLOR: (u32, u32, u32) = (255, 255, 255);
const SUN_LIGHT_DIRECTION: Vec3 = Vec3::new(0.34, 0.33, 0.90);
const SUN_LIGHT_DIRECTION_LENGTH: f32 = 1.017_104;
#[cfg(test)]
const SUN_HORIZONTAL_LENGTH: f32 = 0.962_081;
const CLOUD_DIRECTIONS: [Vec3; 2] = [Vec3::new(-0.48, 0.36, 1.0), Vec3::new(0.05, 0.50, 1.0)];
const SUNLIGHT_COLOR: (u32, u32, u32) = (255, 255, 255);
const SKY_AMBIENT_COLOR: (u32, u32, u32) = (164, 196, 255);
const GROUND_AMBIENT_COLOR: (u32, u32, u32) = (164, 132, 100);
const SHADOW_COLOR: (u32, u32, u32) = (0, 0, 0);
#[cfg(test)]
const SHADOW_SURFACE_HEIGHT: f32 = GROUND_HEIGHT + 0.045;
const AMBIENT_LIGHT: f32 = 0.14;
const HEMISPHERE_LIGHT_STRENGTH: f32 = 0.25;
const DIRECT_LIGHT_STRENGTH: f32 = 0.76;
const SHADOWED_DIRECT_LIGHT_STRENGTH: f32 = 0.06;
const SPECULAR_STRENGTH: f32 = 0.22;
const SPECULAR_POWER: f32 = 28.0;
const SUN_ANGULAR_RADIUS: f32 = 0.08;
const MAX_SCENE_SHADOW_CASTERS: usize = 3;
const SUN_RAY_SAMPLE_OFFSETS: [(f32, f32); 9] = [
    (0.0, 0.0),
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (0.707_107, 0.707_107),
    (-0.707_107, 0.707_107),
    (0.707_107, -0.707_107),
    (-0.707_107, -0.707_107),
];

#[derive(Clone, Copy)]
pub(crate) struct ShadowCaster {
    minimum: Vec3,
    maximum: Vec3,
    center: Vec3,
    radius: f32,
}

impl ShadowCaster {
    fn new(center: Vec3, half_extents: Vec3) -> Self {
        Self::from_bounds(
            Vec3::new(
                center.x - half_extents.x,
                center.y - half_extents.y,
                center.z - half_extents.z,
            ),
            Vec3::new(
                center.x + half_extents.x,
                center.y + half_extents.y,
                center.z + half_extents.z,
            ),
        )
    }

    fn from_bounds(minimum: Vec3, maximum: Vec3) -> Self {
        let center = Vec3::new(
            (minimum.x + maximum.x) * 0.5,
            (minimum.y + maximum.y) * 0.5,
            (minimum.z + maximum.z) * 0.5,
        );
        let radius_x = maximum.x - center.x;
        let radius_y = maximum.y - center.y;
        let radius_z = maximum.z - center.z;
        Self {
            minimum,
            maximum,
            center,
            radius: (radius_x * radius_x + radius_y * radius_y + radius_z * radius_z).sqrt(),
        }
    }

    fn contains(self, point: Vec3) -> bool {
        const SURFACE_BIAS: f32 = 0.02;
        point.x >= self.minimum.x - SURFACE_BIAS
            && point.x <= self.maximum.x + SURFACE_BIAS
            && point.y >= self.minimum.y - SURFACE_BIAS
            && point.y <= self.maximum.y + SURFACE_BIAS
            && point.z >= self.minimum.z - SURFACE_BIAS
            && point.z <= self.maximum.z + SURFACE_BIAS
    }

    fn may_block_sun(self, origin: Vec3, sun_direction: Vec3) -> bool {
        let to_center = Vec3::new(
            self.center.x - origin.x,
            self.center.y - origin.y,
            self.center.z - origin.z,
        );
        let along_sun = to_center.x * sun_direction.x
            + to_center.y * sun_direction.y
            + to_center.z * sun_direction.z;
        if along_sun < -self.radius {
            return false;
        }

        let distance_squared =
            to_center.x * to_center.x + to_center.y * to_center.y + to_center.z * to_center.z;
        let perpendicular_squared = (distance_squared - along_sun * along_sun).max(0.0);
        let cone_radius = self.radius + along_sun.max(0.0) * SUN_ANGULAR_RADIUS.tan();
        perpendicular_squared <= cone_radius * cone_radius
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneStats {
    pub(crate) ground_tiles: usize,
    pub(crate) texture_patches: usize,
    pub(crate) road_segments: usize,
    pub(crate) trees: usize,
    pub(crate) boulders: usize,
    pub(crate) ponds: usize,
    pub(crate) trail_caches: usize,
}

pub(crate) fn draw_crosshair(engine: &mut Engine) {
    let width = engine.framebuffer().width() as i32;
    let height = engine.framebuffer().height() as i32;
    let center_x = width / 2;
    let center_y = height / 2;
    let color = (240, 248, 255);
    engine.draw_line((center_x - 12, center_y), (center_x - 5, center_y), color);
    engine.draw_line((center_x + 5, center_y), (center_x + 12, center_y), color);
    engine.draw_line((center_x, center_y - 12), (center_x, center_y - 5), color);
    engine.draw_line((center_x, center_y + 5), (center_x, center_y + 12), color);
    engine.draw_square((center_x, center_y), 1, (80, 255, 160));
}

#[cfg(test)]
pub(crate) fn draw_scene(
    engine: &mut Engine,
    player: &PhysicsBody,
    vehicle: &PhysicsBody,
    vehicle_heading: f32,
    third_person_view: bool,
    in_vehicle: bool,
) -> SceneStats {
    draw_scene_with_caches(
        engine,
        player,
        vehicle,
        vehicle_heading,
        0.0,
        0.0,
        third_person_view,
        in_vehicle,
        &TrailCacheState::default(),
    )
}

pub(crate) fn draw_scene_with_caches(
    engine: &mut Engine,
    player: &PhysicsBody,
    vehicle: &PhysicsBody,
    vehicle_heading: f32,
    vehicle_pitch: f32,
    vehicle_roll: f32,
    third_person_view: bool,
    in_vehicle: bool,
    trail_caches: &TrailCacheState,
) -> SceneStats {
    engine.clear(SCENE_BACKGROUND_COLOR);
    draw_sky(engine);
    let stats = draw_ground(engine);
    let mut stats = stats;
    draw_road(engine, &mut stats);
    let showcase_center = Vec3::new(0.0, 0.0, 4.0);
    let showcase = showcase_model();
    let car_model = race_car_model().ok();
    let vehicle_position = vehicle.position();
    let terrain_height = terrain_height_at(vehicle_position.x, vehicle_position.z);
    let car_center = Vec3::new(
        vehicle_position.x,
        vehicle_position.y - vehicle.half_extents().y,
        vehicle_position.z,
    );
    let mut shadow_casters = [
        model_shadow_caster(showcase, showcase_center, 0.0, Vec3::new(1.0, 1.0, 1.0)),
        car_model
            .map(|model| {
                model_shadow_caster(
                    model,
                    car_center,
                    vehicle_heading,
                    Vec3::new(0.9, 1.15, 0.9),
                )
            })
            .unwrap_or_else(|| vehicle_shadow_caster(vehicle.position(), vehicle_heading)),
        ShadowCaster::new(Vec3::default(), Vec3::default()),
    ];
    let shadow_caster_count = if !in_vehicle {
        shadow_casters[2] = ShadowCaster::new(
            player.position(),
            Vec3::new(PLAYER_RADIUS, PLAYER_HALF_HEIGHT, PLAYER_RADIUS),
        );
        3
    } else {
        2
    };
    let shadow_casters = &shadow_casters[..shadow_caster_count];
    draw_model_shadow(
        engine,
        showcase,
        showcase_center,
        0.0,
        Vec3::new(1.0, 1.0, 1.0),
    );
    if let Some(model) = car_model {
        draw_model_shadow(
            engine,
            model,
            car_center,
            vehicle_heading,
            Vec3::new(0.9, 1.15, 0.9),
        );
    } else {
        draw_vehicle_shadow(
            engine,
            vehicle_position,
            vehicle_heading,
            (car_center.y - terrain_height).max(0.0),
        );
    }
    if !in_vehicle {
        draw_player_shadow(engine, player.position());
    }
    draw_trees(engine, &mut stats);
    draw_terrain_features(engine, &mut stats);
    draw_trail_caches(engine, trail_caches, &mut stats);

    let camera_position = engine.camera_3d_position();
    showcase.draw_culled(engine, showcase_center, 0.0, 1.0, |color, normal, point| {
        light_color_with_view_and_shadowing(color, normal, point, shadow_casters, camera_position)
    });

    draw_race_car_with_attitude(
        engine,
        car_center,
        vehicle_position,
        vehicle_heading,
        vehicle_pitch,
        vehicle_roll,
        shadow_casters,
    );
    if third_person_view && !in_vehicle {
        let player_heading = engine.camera_3d_rotation().y;
        draw_capsule(engine, player.position(), player_heading, shadow_casters);
    } else if in_vehicle && !third_person_view {
        draw_vehicle_dashboard(engine);
    }

    stats
}

fn showcase_model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join("showcase.obj");
            crate::assets::load_obj(path).expect("could not import the showcase OBJ model")
        }
        #[cfg(target_arch = "wasm32")]
        {
            crate::assets::load_obj_from_bytes(
                include_bytes!("../assets/showcase.obj"),
                |resource| match resource {
                    "showcase.mtl" => Ok(include_bytes!("../assets/showcase.mtl").to_vec()),
                    "showcase.ppm" => Ok(include_bytes!("../assets/showcase.ppm").to_vec()),
                    _ => Err(crate::assets::AssetError::new(format!(
                        "unknown showcase resource {resource:?}"
                    ))),
                },
            )
            .expect("could not import the embedded showcase model")
        }
    })
}

fn race_car_model() -> Result<&'static Model, &'static crate::assets::AssetError> {
    static MODEL: OnceLock<Result<Model, crate::assets::AssetError>> = OnceLock::new();
    MODEL
        .get_or_init(|| {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("assets")
                    .join("race-car-obj")
                    .join("race-car.obj");
                crate::assets::load_obj(path)
            }
            #[cfg(target_arch = "wasm32")]
            {
                crate::assets::load_obj_from_bytes(
                    include_bytes!("../assets/race-car-obj/race-car.obj"),
                    |resource| match resource {
                        "race-car.mtl" => {
                            Ok(include_bytes!("../assets/race-car-obj/race-car.mtl").to_vec())
                        }
                        "race-car_body_basecolor.jpg" => Ok(include_bytes!(
                            "../assets/race-car-obj/race-car_body_basecolor.jpg"
                        )
                        .to_vec()),
                        _ => Err(crate::assets::AssetError::new(format!(
                            "unknown race car resource {resource:?}"
                        ))),
                    },
                )
            }
        })
        .as_ref()
}

pub(crate) fn race_car_model_error() -> Option<&'static crate::assets::AssetError> {
    race_car_model().err()
}

#[cfg(test)]
fn draw_race_car(
    engine: &mut Engine,
    position: Vec3,
    body_center: Vec3,
    heading: f32,
    shadow_casters: &[ShadowCaster],
) {
    draw_race_car_with_attitude(
        engine,
        position,
        body_center,
        heading,
        0.0,
        0.0,
        shadow_casters,
    );
}

fn draw_race_car_with_attitude(
    engine: &mut Engine,
    position: Vec3,
    body_center: Vec3,
    heading: f32,
    pitch: f32,
    roll: f32,
    shadow_casters: &[ShadowCaster],
) {
    let model = match race_car_model() {
        Ok(model) => model,
        Err(_) => {
            draw_vehicle(engine, body_center, heading, shadow_casters);
            return;
        }
    };
    let camera_position = engine.camera_3d_position();
    let ground_height = terrain_height_at(position.x, position.z);
    let airborne = position.y - ground_height > 0.02;
    let ground_normal = if airborne {
        None
    } else {
        Some(terrain_normal_at(position.x, position.z))
    };
    model.draw_culled_with_attitude(
        engine,
        position,
        heading,
        ground_normal,
        pitch,
        roll,
        Vec3::new(0.9, 1.15, 0.9),
        |color, normal, point| {
            light_color_with_view_and_shadowing(
                color,
                normal,
                point,
                shadow_casters,
                camera_position,
            )
        },
    );
}

fn draw_sky(engine: &mut Engine) {
    let width = engine.framebuffer().width();
    let height = engine.framebuffer().height();
    if width == 0 || height == 0 {
        return;
    }

    let pitch = engine.camera_3d_rotation().x;
    let focal_length = engine.camera_3d_focal_length();
    let center_y = height as f32 * 0.5;
    let top_angle = (center_y / focal_length).atan() - pitch;
    let bottom_angle = (center_y / focal_length).atan() + pitch;
    for y in 0..height {
        let elevation = ((center_y - y as f32) / focal_length).atan() - pitch;
        let color = if elevation >= 0.0 {
            let amount = if top_angle > 0.0 {
                elevation / top_angle
            } else {
                1.0
            };
            blend_color(SKY_HORIZON_COLOR, SKY_TOP_COLOR, amount.clamp(0.0, 1.0))
        } else {
            let amount = if bottom_angle > 0.0 {
                -elevation / bottom_angle
            } else {
                1.0
            };
            blend_color(SKY_HORIZON_COLOR, SKY_BOTTOM_COLOR, amount.clamp(0.0, 1.0))
        };
        engine.fill_screen_row(y, color);
    }

    let height = height as i32;
    let sun_radius = (height as f32 * 0.06).max(4.0) as i32;
    if let Some((sun_x, sun_y)) = sun_screen_position(engine) {
        draw_ellipse(
            engine,
            sun_x,
            sun_y,
            sun_radius * 2,
            sun_radius * 2,
            (218, 226, 238),
        );
        draw_ellipse(
            engine,
            sun_x,
            sun_y,
            sun_radius * 3 / 2,
            sun_radius * 3 / 2,
            (246, 249, 255),
        );
        draw_ellipse(engine, sun_x, sun_y, sun_radius, sun_radius, SKY_SUN_COLOR);
    }

    let cloud_size = width.min(height as usize) as f32;
    if let Some((cloud_x, cloud_y)) = sky_direction_screen_position(engine, CLOUD_DIRECTIONS[0]) {
        draw_cloud(
            engine,
            cloud_x,
            cloud_y,
            (cloud_size * 0.055).max(8.0) as i32,
        );
    }
    if let Some((cloud_x, cloud_y)) = sky_direction_screen_position(engine, CLOUD_DIRECTIONS[1]) {
        draw_cloud(
            engine,
            cloud_x,
            cloud_y,
            (cloud_size * 0.038).max(6.0) as i32,
        );
    }
}

fn sun_screen_position(engine: &Engine) -> Option<(i32, i32)> {
    sky_direction_screen_position(engine, SUN_LIGHT_DIRECTION)
}

fn sky_direction_screen_position(engine: &Engine, world_direction: Vec3) -> Option<(i32, i32)> {
    let width = engine.framebuffer().width();
    let height = engine.framebuffer().height();
    if width == 0 || height == 0 {
        return None;
    }

    let direction = engine.camera_3d_world_direction(world_direction);
    if !direction.z.is_finite() || direction.z <= 0.1 {
        return None;
    }

    let focal_length = engine.camera_3d_focal_length();
    let screen_x = width as f32 * 0.5 + direction.x * focal_length / direction.z;
    let screen_y = height as f32 * 0.5 - direction.y * focal_length / direction.z;
    let margin = width.max(height) as f32 * 0.12;
    if !screen_x.is_finite()
        || !screen_y.is_finite()
        || screen_x < -margin
        || screen_x > width as f32 + margin
        || screen_y < -margin
        || screen_y > height as f32 + margin
    {
        return None;
    }

    Some((screen_x.round() as i32, screen_y.round() as i32))
}

fn blend_color(start: (u32, u32, u32), end: (u32, u32, u32), amount: f32) -> (u32, u32, u32) {
    let blend =
        |from: u32, to: u32| (from as f32 + (to as f32 - from as f32) * amount).round() as u32;
    (
        blend(start.0, end.0),
        blend(start.1, end.1),
        blend(start.2, end.2),
    )
}

pub(crate) fn light_color(color: (u32, u32, u32), normal: Vec3) -> (u32, u32, u32) {
    light_color_with_shadowing(color, normal, Vec3::default(), &[])
}

fn light_color_with_shadowing(
    color: (u32, u32, u32),
    normal: Vec3,
    point: Vec3,
    shadow_casters: &[ShadowCaster],
) -> (u32, u32, u32) {
    light_color_with_view_and_shadowing(color, normal, point, shadow_casters, Vec3::default())
}

fn light_color_with_view_and_shadowing(
    color: (u32, u32, u32),
    normal: Vec3,
    point: Vec3,
    shadow_casters: &[ShadowCaster],
    camera_position: Vec3,
) -> (u32, u32, u32) {
    let normal = normalized(normal);
    let sky_weight = ((normal.y + 1.0) * 0.5).clamp(0.0, 1.0);
    let ambient = AMBIENT_LIGHT + HEMISPHERE_LIGHT_STRENGTH * sky_weight;
    let sun_direction = Vec3::new(
        SUN_LIGHT_DIRECTION.x / SUN_LIGHT_DIRECTION_LENGTH,
        SUN_LIGHT_DIRECTION.y / SUN_LIGHT_DIRECTION_LENGTH,
        SUN_LIGHT_DIRECTION.z / SUN_LIGHT_DIRECTION_LENGTH,
    );
    let diffuse =
        (normal.x * sun_direction.x + normal.y * sun_direction.y + normal.z * sun_direction.z)
            .max(0.0);
    let direct_visibility = sun_visibility(point, shadow_casters);
    let direct_strength = SHADOWED_DIRECT_LIGHT_STRENGTH
        + (DIRECT_LIGHT_STRENGTH - SHADOWED_DIRECT_LIGHT_STRENGTH) * direct_visibility;
    let direct = direct_strength * diffuse;
    let view_direction = normalized(Vec3::new(
        camera_position.x - point.x,
        camera_position.y - point.y,
        camera_position.z - point.z,
    ));
    let has_view_direction =
        view_direction.x != 0.0 || view_direction.y != 0.0 || view_direction.z != 0.0;
    let half_direction = normalized(Vec3::new(
        sun_direction.x + view_direction.x,
        sun_direction.y + view_direction.y,
        sun_direction.z + view_direction.z,
    ));
    let specular = if diffuse > 0.0 && has_view_direction {
        (normal.x * half_direction.x + normal.y * half_direction.y + normal.z * half_direction.z)
            .max(0.0)
            .powf(SPECULAR_POWER)
            * SPECULAR_STRENGTH
            * direct_visibility
    } else {
        0.0
    };
    let shade = |channel: u32, sky_channel: u32, ground_channel: u32, sunlight_channel: u32| {
        let ambient_color =
            sky_channel as f32 * sky_weight + ground_channel as f32 * (1.0 - sky_weight);
        let ambient_linear = ambient_color * ambient_color / 65_025.0;
        let sunlight_linear = sunlight_channel as f32 * sunlight_channel as f32 / 65_025.0;
        let illumination =
            (ambient * ambient_linear + (direct + specular) * sunlight_linear).clamp(0.0, 1.0);
        let material_linear = channel as f32 * channel as f32 / 65_025.0;
        (material_linear * illumination).sqrt().mul_add(255.0, 0.5) as u32
    };
    (
        shade(
            color.0,
            SKY_AMBIENT_COLOR.0,
            GROUND_AMBIENT_COLOR.0,
            SUNLIGHT_COLOR.0,
        ),
        shade(
            color.1,
            SKY_AMBIENT_COLOR.1,
            GROUND_AMBIENT_COLOR.1,
            SUNLIGHT_COLOR.1,
        ),
        shade(
            color.2,
            SKY_AMBIENT_COLOR.2,
            GROUND_AMBIENT_COLOR.2,
            SUNLIGHT_COLOR.2,
        ),
    )
}

fn sun_visibility(origin: Vec3, shadow_casters: &[ShadowCaster]) -> f32 {
    if shadow_casters.is_empty() {
        return 1.0;
    }

    debug_assert!(shadow_casters.len() <= MAX_SCENE_SHADOW_CASTERS);
    let sun_direction = normalized(SUN_LIGHT_DIRECTION);
    let mut candidate_indices = [0; MAX_SCENE_SHADOW_CASTERS];
    let mut candidate_count = 0;
    for (index, caster) in shadow_casters.iter().enumerate() {
        if !caster.contains(origin) && caster.may_block_sun(origin, sun_direction) {
            candidate_indices[candidate_count] = index;
            candidate_count += 1;
        }
    }
    if candidate_count == 0 {
        return 1.0;
    }

    let sun_rays = sun_rays();
    let visible_samples = sun_rays
        .iter()
        .filter(|ray| {
            !candidate_indices[..candidate_count].iter().any(|index| {
                ray_intersects_shadow_caster_with_inverse(
                    origin,
                    ray.direction,
                    ray.inverse_direction,
                    shadow_casters[*index],
                )
            })
        })
        .count();
    visible_samples as f32 / sun_rays.len() as f32
}

#[derive(Clone, Copy)]
struct SunRay {
    direction: Vec3,
    inverse_direction: Vec3,
}

fn sun_rays() -> &'static [SunRay; 9] {
    static RAYS: OnceLock<[SunRay; 9]> = OnceLock::new();
    RAYS.get_or_init(|| {
        let sun_direction = normalized(SUN_LIGHT_DIRECTION);
        let tangent_right = normalized(cross(sun_direction, Vec3::new(0.0, 1.0, 0.0)));
        let tangent_up = cross(sun_direction, tangent_right);
        std::array::from_fn(|index| {
            let (offset_x, offset_y) = SUN_RAY_SAMPLE_OFFSETS[index];
            let offset_x = offset_x * SUN_ANGULAR_RADIUS;
            let offset_y = offset_y * SUN_ANGULAR_RADIUS;
            let direction = normalized(Vec3::new(
                sun_direction.x + tangent_right.x * offset_x + tangent_up.x * offset_y,
                sun_direction.y + tangent_right.y * offset_x + tangent_up.y * offset_y,
                sun_direction.z + tangent_right.z * offset_x + tangent_up.z * offset_y,
            ));
            SunRay {
                direction,
                inverse_direction: Vec3::new(
                    1.0 / direction.x,
                    1.0 / direction.y,
                    1.0 / direction.z,
                ),
            }
        })
    })
}

fn normalized(vector: Vec3) -> Vec3 {
    let length = (vector.x * vector.x + vector.y * vector.y + vector.z * vector.z).sqrt();
    if length > f32::EPSILON {
        Vec3::new(vector.x / length, vector.y / length, vector.z / length)
    } else {
        Vec3::default()
    }
}

#[cfg(test)]
fn ray_intersects_shadow_caster(origin: Vec3, direction: Vec3, caster: ShadowCaster) -> bool {
    ray_intersects_shadow_caster_with_inverse(
        origin,
        direction,
        Vec3::new(
            if direction.x.abs() > f32::EPSILON {
                1.0 / direction.x
            } else {
                0.0
            },
            if direction.y.abs() > f32::EPSILON {
                1.0 / direction.y
            } else {
                0.0
            },
            if direction.z.abs() > f32::EPSILON {
                1.0 / direction.z
            } else {
                0.0
            },
        ),
        caster,
    )
}

fn ray_intersects_shadow_caster_with_inverse(
    origin: Vec3,
    direction: Vec3,
    inverse_direction: Vec3,
    caster: ShadowCaster,
) -> bool {
    let mut near = 0.0_f32;
    let mut far = f32::INFINITY;
    for (origin, direction, inverse_direction, minimum, maximum) in [
        (
            origin.x,
            direction.x,
            inverse_direction.x,
            caster.minimum.x,
            caster.maximum.x,
        ),
        (
            origin.y,
            direction.y,
            inverse_direction.y,
            caster.minimum.y,
            caster.maximum.y,
        ),
        (
            origin.z,
            direction.z,
            inverse_direction.z,
            caster.minimum.z,
            caster.maximum.z,
        ),
    ] {
        if direction.abs() <= f32::EPSILON {
            if origin < minimum || origin > maximum {
                return false;
            }
            continue;
        }

        let first = (minimum - origin) * inverse_direction;
        let second = (maximum - origin) * inverse_direction;
        near = near.max(first.min(second));
        far = far.min(first.max(second));
        if far < near {
            return false;
        }
    }
    far > 0.01
}

fn face_center(vertices: [Vec3; 4]) -> Vec3 {
    Vec3::new(
        vertices.iter().map(|vertex| vertex.x).sum::<f32>() * 0.25,
        vertices.iter().map(|vertex| vertex.y).sum::<f32>() * 0.25,
        vertices.iter().map(|vertex| vertex.z).sum::<f32>() * 0.25,
    )
}

fn triangle_center(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    Vec3::new(
        (a.x + b.x + c.x) / 3.0,
        (a.y + b.y + c.y) / 3.0,
        (a.z + b.z + c.z) / 3.0,
    )
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

fn outward_normal(a: Vec3, b: Vec3, c: Vec3, center: Vec3) -> Vec3 {
    let edge_a = Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z);
    let edge_b = Vec3::new(c.x - a.x, c.y - a.y, c.z - a.z);
    let mut normal = cross(edge_a, edge_b);
    let from_center = Vec3::new(a.x - center.x, a.y - center.y, a.z - center.z);
    if normal.x * from_center.x + normal.y * from_center.y + normal.z * from_center.z < 0.0 {
        normal = Vec3::new(-normal.x, -normal.y, -normal.z);
    }
    normal
}

fn draw_model_shadow(engine: &mut Engine, model: &Model, center: Vec3, heading: f32, scale: Vec3) {
    let height =
        (center.y + model.maximum_y() * scale.y - terrain_height_at(center.x, center.z)).max(0.0);
    let outline =
        projected_shadow_footprint(model.shadow_footprint(), center, heading, scale, height);
    draw_profile_shadow(engine, &outline);
}

fn model_shadow_caster(model: &Model, center: Vec3, heading: f32, scale: Vec3) -> ShadowCaster {
    let (sin_heading, cos_heading) = heading.sin_cos();
    let mut minimum = Vec3::new(f32::INFINITY, GROUND_HEIGHT, f32::INFINITY);
    let mut maximum = Vec3::new(
        f32::NEG_INFINITY,
        center.y + model.maximum_y() * scale.y,
        f32::NEG_INFINITY,
    );
    for (local_x, local_z) in model.shadow_footprint() {
        let x = local_x * scale.x;
        let z = local_z * scale.z;
        let world_x = center.x + x * cos_heading + z * sin_heading;
        let world_z = center.z - x * sin_heading + z * cos_heading;
        minimum.x = minimum.x.min(world_x);
        minimum.z = minimum.z.min(world_z);
        maximum.x = maximum.x.max(world_x);
        maximum.z = maximum.z.max(world_z);
    }
    ShadowCaster::from_bounds(minimum, maximum)
}

fn draw_vehicle_shadow(engine: &mut Engine, position: Vec3, heading: f32, airborne_height: f32) {
    let footprint = [(-0.9, -1.35), (0.9, -1.35), (0.9, 1.35), (-0.9, 1.35)];
    let outline = projected_shadow_footprint(
        &footprint,
        position,
        heading,
        Vec3::new(1.0, 1.0, 1.0),
        0.9 + airborne_height,
    );
    draw_profile_shadow(engine, &outline);
}

fn draw_player_shadow(engine: &mut Engine, position: Vec3) {
    let outline = player_shadow_outline(position);
    let foot_height =
        (position.y - PLAYER_HALF_HEIGHT - terrain_height_at(position.x, position.z)).max(0.0);
    draw_profile_shadow_with_opacity(engine, &outline, player_shadow_opacity(foot_height));
}

fn player_shadow_outline(position: Vec3) -> Vec<Vec3> {
    const SEGMENTS: usize = 20;
    const HEMISPHERE_STEPS: usize = 6;
    let cylinder_half_height = PLAYER_HALF_HEIGHT - PLAYER_RADIUS;
    let mut vertices = Vec::with_capacity(SEGMENTS * HEMISPHERE_STEPS * 2 + 2);
    vertices.push(Vec3::new(
        position.x,
        position.y - PLAYER_HALF_HEIGHT,
        position.z,
    ));
    vertices.push(Vec3::new(
        position.x,
        position.y + PLAYER_HALF_HEIGHT,
        position.z,
    ));
    for segment in 0..SEGMENTS {
        let angle = segment as f32 * std::f32::consts::TAU / SEGMENTS as f32;
        let (sin_angle, cos_angle) = angle.sin_cos();
        for step in 1..=HEMISPHERE_STEPS {
            let hemisphere_angle =
                step as f32 * std::f32::consts::FRAC_PI_2 / HEMISPHERE_STEPS as f32;
            vertices.push(Vec3::new(
                position.x + PLAYER_RADIUS * cos_angle * hemisphere_angle.sin(),
                position.y - cylinder_half_height - PLAYER_RADIUS * hemisphere_angle.cos(),
                position.z + PLAYER_RADIUS * sin_angle * hemisphere_angle.sin(),
            ));
        }
        for step in 0..HEMISPHERE_STEPS {
            let hemisphere_angle =
                step as f32 * std::f32::consts::FRAC_PI_2 / HEMISPHERE_STEPS as f32;
            vertices.push(Vec3::new(
                position.x + PLAYER_RADIUS * cos_angle * hemisphere_angle.cos(),
                position.y + cylinder_half_height + PLAYER_RADIUS * hemisphere_angle.sin(),
                position.z + PLAYER_RADIUS * sin_angle * hemisphere_angle.cos(),
            ));
        }
    }
    projected_shadow_vertices(&vertices)
}

fn player_shadow_opacity(foot_height: f32) -> f32 {
    1.0 / (1.0 + foot_height.max(0.0) * 0.45)
}

fn projected_shadow_vertices(vertices: &[Vec3]) -> Vec<Vec3> {
    let shadow_per_height_x = -SUN_LIGHT_DIRECTION.x / SUN_LIGHT_DIRECTION.y;
    let shadow_per_height_z = -SUN_LIGHT_DIRECTION.z / SUN_LIGHT_DIRECTION.y;
    let projected = vertices
        .iter()
        .map(|vertex| {
            let height = (vertex.y - terrain_height_at(vertex.x, vertex.z)).max(0.0);
            let shadow_x = vertex.x + shadow_per_height_x * height;
            let shadow_z = vertex.z + shadow_per_height_z * height;
            Vec3::new(
                shadow_x,
                terrain_height_at(shadow_x, shadow_z) + 0.045,
                shadow_z,
            )
        })
        .collect();
    convex_shadow_hull(projected)
}

fn projected_shadow_footprint(
    footprint: &[(f32, f32)],
    center: Vec3,
    heading: f32,
    scale: Vec3,
    object_height: f32,
) -> Vec<Vec3> {
    if footprint.len() < 3 {
        return Vec::new();
    }

    let (sin_heading, cos_heading) = heading.sin_cos();
    let shadow_offset_x = -SUN_LIGHT_DIRECTION.x / SUN_LIGHT_DIRECTION.y * object_height.max(0.0);
    let shadow_offset_z = -SUN_LIGHT_DIRECTION.z / SUN_LIGHT_DIRECTION.y * object_height.max(0.0);
    let mut points = Vec::with_capacity(footprint.len() * 2);
    for (local_x, local_z) in footprint {
        let x = local_x * scale.x;
        let z = local_z * scale.z;
        let world_x = center.x + x * cos_heading + z * sin_heading;
        let world_z = center.z - x * sin_heading + z * cos_heading;
        points.push(Vec3::new(
            world_x,
            terrain_height_at(world_x, world_z) + 0.045,
            world_z,
        ));
        let shadow_x = world_x + shadow_offset_x;
        let shadow_z = world_z + shadow_offset_z;
        points.push(Vec3::new(
            shadow_x,
            terrain_height_at(shadow_x, shadow_z) + 0.045,
            shadow_z,
        ));
    }
    convex_shadow_hull(points)
}

fn convex_shadow_hull(points: Vec<Vec3>) -> Vec<Vec3> {
    let mut points = points
        .into_iter()
        .filter(|point| point.x.is_finite() && point.z.is_finite())
        .collect::<Vec<_>>();
    points.sort_by(|left, right| left.x.total_cmp(&right.x).then(left.z.total_cmp(&right.z)));
    points.dedup_by(|left, right| left.x == right.x && left.z == right.z);
    if points.len() <= 2 {
        return points;
    }

    let cross = |origin: Vec3, a: Vec3, b: Vec3| {
        (a.x - origin.x) * (b.z - origin.z) - (a.z - origin.z) * (b.x - origin.x)
    };
    let mut lower = Vec::with_capacity(points.len());
    for point in points.iter().copied() {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], point) <= 0.0
        {
            lower.pop();
        }
        lower.push(point);
    }
    let mut upper = Vec::with_capacity(points.len());
    for point in points.iter().rev().copied() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], point) <= 0.0
        {
            upper.pop();
        }
        upper.push(point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn draw_profile_shadow(engine: &mut Engine, outline: &[Vec3]) {
    draw_profile_shadow_with_opacity(engine, outline, 1.0);
}

fn draw_profile_shadow_with_opacity(engine: &mut Engine, outline: &[Vec3], opacity_scale: f32) {
    draw_profile_shadow_layers_with_opacity(
        engine,
        outline,
        &[(1.18, 24), (1.08, 46), (1.0, 112)],
        opacity_scale,
    );
}

fn draw_profile_shadow_layers(engine: &mut Engine, outline: &[Vec3], layers: &[(f32, u8)]) {
    draw_profile_shadow_layers_with_opacity(engine, outline, layers, 1.0);
}

fn draw_profile_shadow_layers_with_opacity(
    engine: &mut Engine,
    outline: &[Vec3],
    layers: &[(f32, u8)],
    opacity_scale: f32,
) {
    if outline.len() < 3 {
        return;
    }

    let center_x = outline.iter().map(|point| point.x).sum::<f32>() / outline.len() as f32;
    let center_z = outline.iter().map(|point| point.z).sum::<f32>() / outline.len() as f32;
    let center = Vec3::new(
        center_x,
        terrain_height_at(center_x, center_z) + 0.045,
        center_z,
    );
    for (scale, opacity) in layers {
        let points = outline
            .iter()
            .map(|point| {
                Vec3::new(
                    center.x + (point.x - center.x) * *scale,
                    terrain_height_at(
                        center.x + (point.x - center.x) * *scale,
                        center.z + (point.z - center.z) * *scale,
                    ) + 0.045,
                    center.z + (point.z - center.z) * *scale,
                )
            })
            .collect::<Vec<_>>();
        for index in 0..points.len() {
            engine.draw_translucent_triangle_3d(
                center,
                points[index],
                points[(index + 1) % points.len()],
                SHADOW_COLOR,
                (*opacity as f32 * opacity_scale.clamp(0.0, 1.0)).round() as u8,
            );
        }
    }
}

fn draw_ellipse(
    engine: &mut Engine,
    center_x: i32,
    center_y: i32,
    radius_x: i32,
    radius_y: i32,
    color: (u32, u32, u32),
) {
    const SEGMENTS: usize = 16;
    for segment in 0..SEGMENTS {
        let angle_a = segment as f32 * std::f32::consts::TAU / SEGMENTS as f32;
        let angle_b = (segment + 1) as f32 * std::f32::consts::TAU / SEGMENTS as f32;
        let point_a = (
            center_x + (radius_x as f32 * angle_a.cos()) as i32,
            center_y + (radius_y as f32 * angle_a.sin()) as i32,
        );
        let point_b = (
            center_x + (radius_x as f32 * angle_b.cos()) as i32,
            center_y + (radius_y as f32 * angle_b.sin()) as i32,
        );
        engine.draw_filled_triangle((center_x, center_y), point_a, point_b, color);
    }
}

fn draw_cloud(engine: &mut Engine, center_x: i32, center_y: i32, size: i32) {
    let underside = (128, 164, 183);
    let highlight = (224, 238, 239);
    draw_ellipse(
        engine,
        center_x,
        center_y + size / 5,
        size,
        size / 3,
        underside,
    );
    draw_ellipse(
        engine,
        center_x - size / 2,
        center_y,
        size / 2,
        size / 2,
        highlight,
    );
    draw_ellipse(
        engine,
        center_x,
        center_y - size / 4,
        size * 2 / 3,
        size * 2 / 3,
        highlight,
    );
    draw_ellipse(
        engine,
        center_x + size / 2,
        center_y,
        size / 2,
        size / 2,
        highlight,
    );
}

fn draw_road(engine: &mut Engine, stats: &mut SceneStats) {
    let camera_z = engine.camera_3d_position().z;
    if !camera_z.is_finite() {
        return;
    }

    let near_z = camera_z - GROUND_RENDER_DISTANCE;
    let far_z = camera_z + GROUND_RENDER_DISTANCE;
    let road_y = GROUND_HEIGHT + 0.025;
    let line_y = road_y + 0.015;
    let camera_rotation = engine.camera_3d_rotation();
    let toward_camera = Vec3::new(
        -camera_rotation.y.sin() * camera_rotation.x.cos() * 0.05,
        camera_rotation.x.sin() * 0.05,
        -camera_rotation.y.cos() * camera_rotation.x.cos() * 0.05,
    );
    let biased_point = |x, y, z| {
        Vec3::new(
            x + toward_camera.x,
            y + toward_camera.y,
            z + toward_camera.z,
        )
    };
    let road_half_width = 3.5;
    let shoulder_width = 0.45;
    engine.draw_filled_quad_3d(
        Vec3::new(-road_half_width, road_y, near_z),
        Vec3::new(-road_half_width, road_y, far_z),
        Vec3::new(road_half_width, road_y, far_z),
        Vec3::new(road_half_width, road_y, near_z),
        light_color((54, 60, 67), Vec3::new(0.0, 1.0, 0.0)),
    );
    engine.draw_filled_quad_3d(
        Vec3::new(-road_half_width - shoulder_width, road_y, near_z),
        Vec3::new(-road_half_width, road_y, near_z),
        Vec3::new(-road_half_width, road_y, far_z),
        Vec3::new(-road_half_width - shoulder_width, road_y, far_z),
        light_color((116, 105, 78), Vec3::new(0.0, 1.0, 0.0)),
    );
    engine.draw_filled_quad_3d(
        Vec3::new(road_half_width, road_y, near_z),
        Vec3::new(road_half_width + shoulder_width, road_y, near_z),
        Vec3::new(road_half_width + shoulder_width, road_y, far_z),
        Vec3::new(road_half_width, road_y, far_z),
        light_color((116, 105, 78), Vec3::new(0.0, 1.0, 0.0)),
    );
    for edge_x in [-3.18, 3.18] {
        let line_half_width = 0.055;
        engine.draw_filled_quad_3d(
            biased_point(edge_x - line_half_width, line_y, near_z),
            biased_point(edge_x - line_half_width, line_y, far_z),
            biased_point(edge_x + line_half_width, line_y, far_z),
            biased_point(edge_x + line_half_width, line_y, near_z),
            light_color((222, 220, 196), Vec3::new(0.0, 1.0, 0.0)),
        );
    }

    const DASH_SPACING: f32 = 8.0;
    const DASH_LENGTH: f32 = 3.2;
    let first_dash = (near_z / DASH_SPACING).floor() as i32;
    let last_dash = (far_z / DASH_SPACING).ceil() as i32;
    for dash in first_dash..=last_dash {
        let dash_start = dash as f32 * DASH_SPACING;
        engine.draw_filled_quad_3d(
            biased_point(-0.07, line_y, dash_start),
            biased_point(-0.07, line_y, dash_start + DASH_LENGTH),
            biased_point(0.07, line_y, dash_start + DASH_LENGTH),
            biased_point(0.07, line_y, dash_start),
            light_color((245, 196, 72), Vec3::new(0.0, 1.0, 0.0)),
        );
        stats.road_segments += 1;
    }
}

fn draw_trees(engine: &mut Engine, stats: &mut SceneStats) {
    let camera = engine.camera_3d_position();
    if !camera.x.is_finite() || !camera.z.is_finite() {
        return;
    }

    let first_x = ((camera.x - TREE_RENDER_DISTANCE) / TREE_SPACING).floor() as i32;
    let last_x = ((camera.x + TREE_RENDER_DISTANCE) / TREE_SPACING).ceil() as i32;
    let first_z = ((camera.z - TREE_RENDER_DISTANCE) / TREE_SPACING).floor() as i32;
    let last_z = ((camera.z + TREE_RENDER_DISTANCE) / TREE_SPACING).ceil() as i32;
    let max_distance_squared = TREE_RENDER_DISTANCE * TREE_RENDER_DISTANCE;
    for chunk_x in first_x..=last_x {
        for chunk_z in first_z..=last_z {
            let seed = scene_hash(chunk_x, chunk_z, 0);
            if seed % 4 == 0 {
                continue;
            }
            let mut x = chunk_x as f32 * TREE_SPACING + (seed % 1400) as f32 / 100.0 - 7.0;
            let z = chunk_z as f32 * TREE_SPACING + ((seed >> 12) % 1400) as f32 / 100.0 - 7.0;
            if x.abs() < 5.0 {
                x += if x < 0.0 { -6.0 } else { 6.0 };
            }
            let distance_x = camera.x - x;
            let distance_z = camera.z - z;
            if distance_x * distance_x + distance_z * distance_z > max_distance_squared {
                continue;
            }

            draw_tree(engine, Vec3::new(x, terrain_height_at(x, z), z), seed);
            stats.trees += 1;
        }
    }
}

fn draw_terrain_features(engine: &mut Engine, stats: &mut SceneStats) {
    const RENDER_DISTANCE: f32 = 48.0;
    const ROCK_COLORS: [(u32, u32, u32); 4] = [
        (112, 111, 101),
        (126, 118, 101),
        (101, 111, 108),
        (121, 112, 96),
    ];
    let camera = engine.camera_3d_position();
    let max_distance_squared = RENDER_DISTANCE * RENDER_DISTANCE;
    for (index, (position, half_extents)) in TERRAIN_BOULDERS.iter().copied().enumerate() {
        let distance_x = camera.x - position.x;
        let distance_z = camera.z - position.z;
        if distance_x * distance_x + distance_z * distance_z > max_distance_squared {
            continue;
        }

        let ground_height = terrain_height_at(position.x, position.z);
        let center = Vec3::new(position.x, ground_height + half_extents.y, position.z);
        draw_box_3d(
            engine,
            center,
            half_extents,
            index as f32 * 0.31,
            ROCK_COLORS[index],
        );
        draw_box_3d(
            engine,
            Vec3::new(
                center.x + half_extents.x * 0.25,
                center.y + half_extents.y * 0.48,
                center.z - half_extents.z * 0.12,
            ),
            Vec3::new(
                half_extents.x * 0.56,
                half_extents.y * 0.52,
                half_extents.z * 0.61,
            ),
            index as f32 * 0.31 - 0.2,
            ROCK_COLORS[index],
        );
        stats.boulders += 1;
    }

    if draw_pond(engine) {
        stats.ponds = 1;
    }
}

fn draw_pond(engine: &mut Engine) -> bool {
    const SEGMENTS: usize = 12;
    const RENDER_DISTANCE: f32 = 48.0;
    let center = Vec3::new(-14.0, GROUND_HEIGHT, 10.0);
    let camera = engine.camera_3d_position();
    let distance_x = camera.x - center.x;
    let distance_z = camera.z - center.z;
    if distance_x * distance_x + distance_z * distance_z > RENDER_DISTANCE * RENDER_DISTANCE {
        return false;
    }

    let shoreline: [Vec3; SEGMENTS] = std::array::from_fn(|segment| {
        let angle = segment as f32 * std::f32::consts::TAU / SEGMENTS as f32;
        Vec3::new(
            center.x + angle.cos() * 3.5,
            GROUND_HEIGHT + 0.018,
            center.z + angle.sin() * 2.45,
        )
    });
    let waterline: [Vec3; SEGMENTS] = std::array::from_fn(|segment| {
        let angle = segment as f32 * std::f32::consts::TAU / SEGMENTS as f32;
        Vec3::new(
            center.x + angle.cos() * 2.92,
            GROUND_HEIGHT + 0.026,
            center.z + angle.sin() * 1.94,
        )
    });
    let water_center = Vec3::new(center.x, GROUND_HEIGHT + 0.027, center.z);
    for segment in 0..SEGMENTS {
        let next = (segment + 1) % SEGMENTS;
        engine.draw_filled_quad_3d(
            shoreline[segment],
            shoreline[next],
            waterline[next],
            waterline[segment],
            light_color((127, 112, 74), Vec3::new(0.0, 1.0, 0.0)),
        );
        engine.draw_filled_triangle_3d(
            water_center,
            waterline[segment],
            waterline[next],
            light_color((39, 133, 164), Vec3::new(0.0, 1.0, 0.0)),
        );
    }

    for ripple in 0..3 {
        let z = center.z - 0.75 + ripple as f32 * 0.72;
        let half_width = 0.38 + ripple as f32 * 0.11;
        engine.draw_filled_quad_3d(
            Vec3::new(center.x - half_width, GROUND_HEIGHT + 0.032, z),
            Vec3::new(
                center.x - half_width * 0.65,
                GROUND_HEIGHT + 0.032,
                z + 0.08,
            ),
            Vec3::new(center.x + half_width, GROUND_HEIGHT + 0.032, z + 0.08),
            Vec3::new(center.x + half_width * 0.65, GROUND_HEIGHT + 0.032, z),
            (112, 199, 208),
        );
    }
    true
}

fn draw_trail_caches(engine: &mut Engine, caches: &TrailCacheState, stats: &mut SceneStats) {
    const RENDER_DISTANCE: f32 = 40.0;
    let camera = engine.camera_3d_position();
    let max_distance_squared = RENDER_DISTANCE * RENDER_DISTANCE;
    for (index, position) in TRAIL_CACHE_POSITIONS.iter().copied().enumerate() {
        if caches.is_collected(index) {
            continue;
        }
        let distance_x = camera.x - position.x;
        let distance_z = camera.z - position.z;
        if distance_x * distance_x + distance_z * distance_z > max_distance_squared {
            continue;
        }
        draw_trail_cache(engine, position, index);
        stats.trail_caches += 1;
    }
}

fn draw_trail_cache(engine: &mut Engine, position: Vec3, index: usize) {
    const GEM_COLORS: [(u32, u32, u32); 4] = [
        (95, 231, 224),
        (75, 182, 239),
        (127, 170, 255),
        (104, 221, 193),
    ];
    let base_y = position.y + 0.13;
    draw_box_3d(
        engine,
        Vec3::new(position.x, position.y + 0.07, position.z),
        Vec3::new(0.27, 0.07, 0.27),
        0.0,
        (51, 74, 77),
    );
    let top = Vec3::new(position.x, position.y + 0.86, position.z);
    let bottom = Vec3::new(position.x, base_y, position.z);
    let ring = [
        Vec3::new(position.x, position.y + 0.3, position.z - 0.22),
        Vec3::new(position.x + 0.22, position.y + 0.3, position.z),
        Vec3::new(position.x, position.y + 0.3, position.z + 0.22),
        Vec3::new(position.x - 0.22, position.y + 0.3, position.z),
    ];
    let color = GEM_COLORS[index % GEM_COLORS.len()];
    for segment in 0..ring.len() {
        let next = (segment + 1) % ring.len();
        engine.draw_filled_triangle_3d(top, ring[segment], ring[next], color);
        engine.draw_filled_triangle_3d(
            bottom,
            ring[next],
            ring[segment],
            (color.0 / 2, color.1 / 2, color.2 / 2),
        );
    }
}

fn draw_tree(engine: &mut Engine, base: Vec3, seed: u32) {
    let trunk_height = 1.15 + (seed % 35) as f32 / 100.0;
    let lower_radius = 1.05 + ((seed >> 5) % 35) as f32 / 100.0;
    let upper_radius = lower_radius * 0.72;
    let lower_peak = base.y + trunk_height + lower_radius * 1.5;
    let upper_peak = base.y + trunk_height + lower_radius * 0.45 + upper_radius * 1.55;
    let outline = tree_shadow_outline(base, seed);
    draw_profile_shadow_layers(engine, &outline, &[(1.12, 26), (1.0, 88)]);

    draw_box_3d(
        engine,
        Vec3::new(base.x, base.y + trunk_height * 0.5, base.z),
        Vec3::new(0.16, trunk_height * 0.5, 0.16),
        0.0,
        (104, 73, 45),
    );

    let lower_base = base.y + trunk_height * 0.7;
    let upper_base = base.y + trunk_height + lower_radius * 0.45;
    draw_tree_cone(
        engine,
        base.x,
        lower_base,
        lower_peak,
        base.z,
        lower_radius,
        seed,
    );
    draw_tree_cone(
        engine,
        base.x,
        upper_base,
        upper_peak,
        base.z,
        upper_radius,
        seed.rotate_left(9),
    );
}

fn tree_shadow_outline(base: Vec3, seed: u32) -> Vec<Vec3> {
    const TRUNK_HALF_WIDTH: f32 = 0.16;
    let trunk_height = 1.15 + (seed % 35) as f32 / 100.0;
    let lower_radius = 1.05 + ((seed >> 5) % 35) as f32 / 100.0;
    let upper_radius = lower_radius * 0.72;
    let lower_base = base.y + trunk_height * 0.7;
    let lower_peak = base.y + trunk_height + lower_radius * 1.5;
    let upper_base = base.y + trunk_height + lower_radius * 0.45;
    let upper_peak = upper_base + upper_radius * 1.55;
    let mut vertices = Vec::with_capacity(2 + 8 + 2 * 11);
    for y in [base.y, base.y + trunk_height] {
        for x in [-TRUNK_HALF_WIDTH, TRUNK_HALF_WIDTH] {
            for z in [-TRUNK_HALF_WIDTH, TRUNK_HALF_WIDTH] {
                vertices.push(Vec3::new(base.x + x, y, base.z + z));
            }
        }
    }
    for (cone_base, cone_peak, radius, cone_seed) in [
        (lower_base, lower_peak, lower_radius, seed),
        (upper_base, upper_peak, upper_radius, seed.rotate_left(9)),
    ] {
        let (ring, peak) =
            tree_cone_geometry(base.x, cone_base, cone_peak, base.z, radius, cone_seed);
        vertices.extend(ring);
        vertices.push(peak);
    }
    projected_shadow_vertices(&vertices)
}

fn draw_tree_cone(
    engine: &mut Engine,
    center_x: f32,
    base_y: f32,
    peak_y: f32,
    center_z: f32,
    radius: f32,
    seed: u32,
) {
    let (ring, peak) = tree_cone_geometry(center_x, base_y, peak_y, center_z, radius, seed);
    let shades = [100, 82, 91, 73];
    for side in 0..ring.len() {
        let shade = shades[(side + (seed as usize & 3)) % shades.len()];
        let base_color = (34 * shade / 100, 120 * shade / 100, 58 * shade / 100);
        let edge_a = ring[side];
        let edge_b = ring[(side + 1) % ring.len()];
        let edge_direction = Vec3::new(
            edge_b.x - edge_a.x,
            edge_b.y - edge_a.y,
            edge_b.z - edge_a.z,
        );
        let peak_direction = Vec3::new(peak.x - edge_a.x, peak.y - edge_a.y, peak.z - edge_a.z);
        let mut normal = cross(edge_direction, peak_direction);
        let radial_x = (edge_a.x + edge_b.x) * 0.5 - center_x;
        let radial_z = (edge_a.z + edge_b.z) * 0.5 - center_z;
        if normal.x * radial_x + normal.z * radial_z < 0.0 {
            normal = Vec3::new(-normal.x, -normal.y, -normal.z);
        }
        let color = light_color(base_color, normal);
        engine.draw_filled_triangle_3d(edge_a, edge_b, peak, color);
    }
}

fn tree_cone_geometry(
    center_x: f32,
    base_y: f32,
    peak_y: f32,
    center_z: f32,
    radius: f32,
    seed: u32,
) -> ([Vec3; 10], Vec3) {
    const SIDES: usize = 10;
    let ring: [Vec3; SIDES] = std::array::from_fn(|index| {
        let angle =
            index as f32 * std::f32::consts::TAU / SIDES as f32 + (seed % 30) as f32 / 100.0;
        Vec3::new(
            center_x + radius * angle.cos(),
            base_y,
            center_z + radius * angle.sin(),
        )
    });
    let peak = Vec3::new(center_x, peak_y, center_z);
    (ring, peak)
}

fn scene_hash(tile_x: i32, tile_z: i32, salt: u32) -> u32 {
    let mut hash = (tile_x as u32).wrapping_mul(0x9E37_79B9)
        ^ (tile_z as u32).wrapping_mul(0x85EB_CA6B)
        ^ salt.wrapping_mul(0xC2B2_AE35);
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x7FEB_352D);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x846C_A68B);
    hash ^ (hash >> 16)
}

fn draw_vehicle_dashboard(engine: &mut Engine) {
    let width = engine.framebuffer().width() as i32;
    let height = engine.framebuffer().height() as i32;
    let dash_top = height * 9 / 10;
    engine.draw_filled_triangle(
        (0, dash_top),
        (width, dash_top),
        (width, height),
        (24, 28, 32),
    );
    engine.draw_filled_triangle((0, dash_top), (width, height), (0, height), (24, 28, 32));

    let hood_top = height * 4 / 5;
    let left = width / 4;
    let right = width * 3 / 4;
    engine.draw_filled_triangle(
        (left, hood_top),
        (right, hood_top),
        (right + width / 8, dash_top),
        (246, 53, 35),
    );
    engine.draw_filled_triangle(
        (left, hood_top),
        (right + width / 8, dash_top),
        (left - width / 8, dash_top),
        (246, 53, 35),
    );
}

pub(crate) fn draw_capsule(
    engine: &mut Engine,
    center: Vec3,
    heading: f32,
    shadow_casters: &[ShadowCaster],
) {
    const SEGMENTS: usize = 16;
    const HEMISPHERE_STEPS: usize = 6;
    let cylinder_half_height = PLAYER_HALF_HEIGHT - PLAYER_RADIUS;
    let ring_directions: [(f32, f32); SEGMENTS] = std::array::from_fn(|segment| {
        let angle = segment as f32 * std::f32::consts::TAU / SEGMENTS as f32;
        angle.sin_cos()
    });
    let ring_vertices = |y: f32, ring_radius: f32| {
        std::array::from_fn(|segment| {
            let (sin_angle, cos_angle) = ring_directions[segment];
            vehicle_local_to_world(
                center,
                Vec3::new(
                    ring_radius * cos_angle,
                    y - center.y,
                    ring_radius * sin_angle,
                ),
                heading,
            )
        })
    };
    let mut rings = [[Vec3::default(); SEGMENTS]; HEMISPHERE_STEPS * 2];
    for step in 1..=HEMISPHERE_STEPS {
        let angle = step as f32 * std::f32::consts::FRAC_PI_2 / HEMISPHERE_STEPS as f32;
        rings[step - 1] = ring_vertices(
            center.y - cylinder_half_height - PLAYER_RADIUS * angle.cos(),
            PLAYER_RADIUS * angle.sin(),
        );
    }
    for step in 0..HEMISPHERE_STEPS {
        let angle = step as f32 * std::f32::consts::FRAC_PI_2 / HEMISPHERE_STEPS as f32;
        rings[HEMISPHERE_STEPS + step] = ring_vertices(
            center.y + cylinder_half_height + PLAYER_RADIUS * angle.sin(),
            PLAYER_RADIUS * angle.cos(),
        );
    }

    let color = (48, 144, 216);
    let camera_position = engine.camera_3d_position();
    let bottom_pole = Vec3::new(center.x, center.y - PLAYER_HALF_HEIGHT, center.z);
    let top_pole = Vec3::new(center.x, center.y + PLAYER_HALF_HEIGHT, center.z);
    for segment in 0..SEGMENTS {
        let next = (segment + 1) % SEGMENTS;
        let bottom_normal = outward_normal(bottom_pole, rings[0][segment], rings[0][next], center);
        engine.draw_filled_triangle_3d_culled(
            bottom_pole,
            rings[0][segment],
            rings[0][next],
            light_color_with_view_and_shadowing(
                color,
                bottom_normal,
                triangle_center(bottom_pole, rings[0][segment], rings[0][next]),
                shadow_casters,
                camera_position,
            ),
        );
        let top_normal = outward_normal(
            top_pole,
            rings[rings.len() - 1][next],
            rings[rings.len() - 1][segment],
            center,
        );
        engine.draw_filled_triangle_3d_culled(
            top_pole,
            rings[rings.len() - 1][next],
            rings[rings.len() - 1][segment],
            light_color_with_view_and_shadowing(
                color,
                top_normal,
                triangle_center(
                    top_pole,
                    rings[rings.len() - 1][next],
                    rings[rings.len() - 1][segment],
                ),
                shadow_casters,
                camera_position,
            ),
        );
    }
    for pair in rings.windows(2) {
        for segment in 0..SEGMENTS {
            let next = (segment + 1) % SEGMENTS;
            let normal = outward_normal(pair[0][segment], pair[1][segment], pair[1][next], center);
            engine.draw_filled_quad_3d_culled(
                pair[0][segment],
                pair[1][segment],
                pair[1][next],
                pair[0][next],
                light_color_with_view_and_shadowing(
                    color,
                    normal,
                    face_center([
                        pair[0][segment],
                        pair[1][segment],
                        pair[1][next],
                        pair[0][next],
                    ]),
                    shadow_casters,
                    camera_position,
                ),
            );
        }
    }

    let arrow_y = center.y + PLAYER_HALF_HEIGHT + 0.015;
    let arrow_left =
        vehicle_local_to_world(center, Vec3::new(-0.13, arrow_y - center.y, -0.10), heading);
    let arrow_right =
        vehicle_local_to_world(center, Vec3::new(0.13, arrow_y - center.y, -0.10), heading);
    let arrow_tip =
        vehicle_local_to_world(center, Vec3::new(0.0, arrow_y - center.y, 0.22), heading);
    engine.draw_filled_triangle_3d(arrow_left, arrow_right, arrow_tip, (255, 190, 48));
}

fn vehicle_shadow_caster(position: Vec3, heading: f32) -> ShadowCaster {
    let (sin_heading, cos_heading) = heading.sin_cos();
    ShadowCaster::new(
        Vec3::new(position.x, position.y - 0.04, position.z),
        Vec3::new(
            cos_heading.abs() * 0.92 + sin_heading.abs() * 1.34,
            0.62,
            sin_heading.abs() * 0.92 + cos_heading.abs() * 1.34,
        ),
    )
}

fn draw_vehicle(
    engine: &mut Engine,
    position: Vec3,
    heading: f32,
    shadow_casters: &[ShadowCaster],
) {
    let red = (196, 38, 28);
    let bright_red = (224, 52, 38);
    let dark_trim = (32, 38, 44);
    draw_vehicle_box(
        engine,
        position,
        heading,
        Vec3::new(0.0, -0.31, 0.0),
        Vec3::new(0.72, 0.13, 0.98),
        dark_trim,
        shadow_casters,
    );
    draw_vehicle_box(
        engine,
        position,
        heading,
        Vec3::new(0.0, -0.13, 0.0),
        Vec3::new(0.78, 0.21, 1.14),
        red,
        shadow_casters,
    );
    draw_vehicle_box(
        engine,
        position,
        heading,
        Vec3::new(0.0, 0.045, 0.65),
        Vec3::new(0.70, 0.085, 0.46),
        bright_red,
        shadow_casters,
    );
    draw_vehicle_box(
        engine,
        position,
        heading,
        Vec3::new(0.0, 0.015, -0.82),
        Vec3::new(0.68, 0.075, 0.27),
        red,
        shadow_casters,
    );
    draw_vehicle_box(
        engine,
        position,
        heading,
        Vec3::new(0.0, 0.23, -0.12),
        Vec3::new(0.52, 0.25, 0.55),
        (31, 72, 93),
        shadow_casters,
    );
    draw_vehicle_box(
        engine,
        position,
        heading,
        Vec3::new(0.0, 0.50, -0.12),
        Vec3::new(0.41, 0.045, 0.44),
        bright_red,
        shadow_casters,
    );

    for z in [-1.20, 1.20] {
        draw_vehicle_box(
            engine,
            position,
            heading,
            Vec3::new(0.0, -0.22, z),
            Vec3::new(0.78, 0.075, 0.09),
            dark_trim,
            shadow_casters,
        );
    }
    draw_vehicle_box(
        engine,
        position,
        heading,
        Vec3::new(0.0, -0.07, 1.29),
        Vec3::new(0.31, 0.085, 0.025),
        (18, 22, 25),
        shadow_casters,
    );
    for side in [-1.0, 1.0] {
        draw_vehicle_box(
            engine,
            position,
            heading,
            Vec3::new(side * 0.78, -0.31, 0.0),
            Vec3::new(0.045, 0.07, 0.72),
            dark_trim,
            shadow_casters,
        );
        draw_vehicle_box(
            engine,
            position,
            heading,
            Vec3::new(side * 0.67, 0.31, 0.31),
            Vec3::new(0.12, 0.065, 0.11),
            red,
            shadow_casters,
        );
        draw_vehicle_box(
            engine,
            position,
            heading,
            Vec3::new(side * 0.80, -0.015, -0.08),
            Vec3::new(0.025, 0.025, 0.09),
            (180, 190, 196),
            shadow_casters,
        );
        for z in [-0.48, 0.30] {
            draw_vehicle_box(
                engine,
                position,
                heading,
                Vec3::new(side * 0.515, 0.31, z),
                Vec3::new(0.025, 0.18, 0.035),
                bright_red,
                shadow_casters,
            );
        }
        draw_vehicle_panel(
            engine,
            position,
            heading,
            [
                Vec3::new(side * 0.53, 0.18, -0.50),
                Vec3::new(side * 0.53, 0.18, 0.25),
                Vec3::new(side * 0.53, 0.42, 0.10),
                Vec3::new(side * 0.53, 0.42, -0.36),
            ],
            (78, 156, 190),
            shadow_casters,
        );
        draw_vehicle_box(
            engine,
            position,
            heading,
            Vec3::new(side * 0.29, 0.16, 0.74),
            Vec3::new(0.025, 0.012, 0.31),
            (220, 224, 220),
            shadow_casters,
        );
    }
    draw_vehicle_panel(
        engine,
        position,
        heading,
        [
            Vec3::new(-0.43, 0.17, 0.45),
            Vec3::new(0.43, 0.17, 0.45),
            Vec3::new(0.35, 0.44, 0.25),
            Vec3::new(-0.35, 0.44, 0.25),
        ],
        (91, 174, 207),
        shadow_casters,
    );
    draw_vehicle_panel(
        engine,
        position,
        heading,
        [
            Vec3::new(-0.43, 0.17, -0.69),
            Vec3::new(0.43, 0.17, -0.69),
            Vec3::new(0.35, 0.44, -0.49),
            Vec3::new(-0.35, 0.44, -0.49),
        ],
        (72, 132, 157),
        shadow_casters,
    );

    for side in [-1.0, 1.0] {
        draw_vehicle_box(
            engine,
            position,
            heading,
            Vec3::new(side * 0.49, 0.02, 1.285),
            Vec3::new(0.15, 0.055, 0.025),
            (255, 232, 164),
            shadow_casters,
        );
        draw_vehicle_box(
            engine,
            position,
            heading,
            Vec3::new(side * 0.50, 0.02, -1.285),
            Vec3::new(0.14, 0.06, 0.025),
            (210, 32, 24),
            shadow_casters,
        );
    }

    for (offset_x, offset_z) in [(-0.72, -0.78), (0.72, -0.78), (-0.72, 0.78), (0.72, 0.78)] {
        let wheel_position =
            vehicle_local_to_world(position, Vec3::new(offset_x, -0.42, offset_z), heading);
        draw_vehicle_wheel(engine, wheel_position, heading, shadow_casters);
    }
}

fn draw_vehicle_box(
    engine: &mut Engine,
    position: Vec3,
    heading: f32,
    local_center: Vec3,
    half_extents: Vec3,
    color: (u32, u32, u32),
    shadow_casters: &[ShadowCaster],
) {
    draw_box_3d_with_shadowing(
        engine,
        vehicle_local_to_world(position, local_center, heading),
        half_extents,
        heading,
        color,
        shadow_casters,
    );
}

fn draw_vehicle_panel(
    engine: &mut Engine,
    position: Vec3,
    heading: f32,
    local_vertices: [Vec3; 4],
    color: (u32, u32, u32),
    shadow_casters: &[ShadowCaster],
) {
    let vertices = local_vertices.map(|vertex| vehicle_local_to_world(position, vertex, heading));
    let normal = outward_normal(vertices[0], vertices[1], vertices[2], position);
    let camera_position = engine.camera_3d_position();
    engine.draw_filled_quad_3d(
        vertices[0],
        vertices[1],
        vertices[2],
        vertices[3],
        light_color_with_view_and_shadowing(
            color,
            normal,
            face_center(vertices),
            shadow_casters,
            camera_position,
        ),
    );
}

fn draw_vehicle_wheel(
    engine: &mut Engine,
    center: Vec3,
    heading: f32,
    shadow_casters: &[ShadowCaster],
) {
    const SIDES: usize = 12;
    const HALF_WIDTH: f32 = 0.16;
    const RADIUS: f32 = 0.2;
    let left_center = vehicle_local_to_world(center, Vec3::new(-HALF_WIDTH, 0.0, 0.0), heading);
    let right_center = vehicle_local_to_world(center, Vec3::new(HALF_WIDTH, 0.0, 0.0), heading);
    let left_ring: [Vec3; SIDES] = std::array::from_fn(|segment| {
        let angle = segment as f32 * std::f32::consts::TAU / SIDES as f32;
        vehicle_local_to_world(
            center,
            Vec3::new(-HALF_WIDTH, RADIUS * angle.cos(), RADIUS * angle.sin()),
            heading,
        )
    });
    let right_ring: [Vec3; SIDES] = std::array::from_fn(|segment| {
        let angle = segment as f32 * std::f32::consts::TAU / SIDES as f32;
        vehicle_local_to_world(
            center,
            Vec3::new(HALF_WIDTH, RADIUS * angle.cos(), RADIUS * angle.sin()),
            heading,
        )
    });
    let color = (24, 28, 32);
    let camera_position = engine.camera_3d_position();
    for segment in 0..SIDES {
        let next = (segment + 1) % SIDES;
        let left_normal = outward_normal(left_center, left_ring[next], left_ring[segment], center);
        engine.draw_filled_triangle_3d_culled(
            left_center,
            left_ring[next],
            left_ring[segment],
            light_color_with_view_and_shadowing(
                color,
                left_normal,
                triangle_center(left_center, left_ring[next], left_ring[segment]),
                shadow_casters,
                camera_position,
            ),
        );
        let right_normal =
            outward_normal(right_center, right_ring[segment], right_ring[next], center);
        engine.draw_filled_triangle_3d_culled(
            right_center,
            right_ring[segment],
            right_ring[next],
            light_color_with_view_and_shadowing(
                color,
                right_normal,
                triangle_center(right_center, right_ring[segment], right_ring[next]),
                shadow_casters,
                camera_position,
            ),
        );
        let normal = outward_normal(
            left_ring[segment],
            right_ring[segment],
            right_ring[next],
            center,
        );
        let vertices = [
            left_ring[segment],
            right_ring[segment],
            right_ring[next],
            left_ring[next],
        ];
        engine.draw_filled_quad_3d_culled(
            vertices[0],
            vertices[3],
            vertices[2],
            vertices[1],
            light_color_with_view_and_shadowing(
                color,
                normal,
                face_center(vertices),
                shadow_casters,
                camera_position,
            ),
        );
    }
    for side in [-1.0, 1.0] {
        draw_vehicle_wheel_disc(
            engine,
            center,
            heading,
            side,
            HALF_WIDTH + 0.012,
            0.132,
            (148, 158, 164),
            shadow_casters,
        );
        draw_vehicle_wheel_disc(
            engine,
            center,
            heading,
            side,
            HALF_WIDTH + 0.018,
            0.052,
            (42, 48, 54),
            shadow_casters,
        );
    }
}

fn draw_vehicle_wheel_disc(
    engine: &mut Engine,
    center: Vec3,
    heading: f32,
    side: f32,
    offset_x: f32,
    radius: f32,
    color: (u32, u32, u32),
    shadow_casters: &[ShadowCaster],
) {
    const SIDES: usize = 12;
    let local_center = Vec3::new(side * offset_x, 0.0, 0.0);
    let disc_center = vehicle_local_to_world(center, local_center, heading);
    let camera_position = engine.camera_3d_position();
    let normal = Vec3::new(side, 0.0, 0.0);
    let shaded_color = light_color_with_view_and_shadowing(
        color,
        normal,
        disc_center,
        shadow_casters,
        camera_position,
    );
    for segment in 0..SIDES {
        let angle_a = segment as f32 * std::f32::consts::TAU / SIDES as f32;
        let angle_b = (segment + 1) as f32 * std::f32::consts::TAU / SIDES as f32;
        let point = |angle: f32| {
            vehicle_local_to_world(
                center,
                Vec3::new(side * offset_x, radius * angle.cos(), radius * angle.sin()),
                heading,
            )
        };
        engine.draw_filled_triangle_3d(disc_center, point(angle_a), point(angle_b), shaded_color);
    }
}

fn draw_box_3d(
    engine: &mut Engine,
    center: Vec3,
    half_extents: Vec3,
    heading: f32,
    color: (u32, u32, u32),
) {
    draw_box_3d_with_shadowing(engine, center, half_extents, heading, color, &[]);
}

fn draw_box_3d_with_shadowing(
    engine: &mut Engine,
    center: Vec3,
    half_extents: Vec3,
    heading: f32,
    color: (u32, u32, u32),
    shadow_casters: &[ShadowCaster],
) {
    const SUBDIVISIONS: usize = 2;
    let bevel = half_extents.x.min(half_extents.y).min(half_extents.z) * 0.16;
    let camera_position = engine.camera_3d_position();
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            for row in 0..SUBDIVISIONS {
                let v0 = row as f32 * 2.0 / SUBDIVISIONS as f32 - 1.0;
                let v1 = (row + 1) as f32 * 2.0 / SUBDIVISIONS as f32 - 1.0;
                for column in 0..SUBDIVISIONS {
                    let u0 = column as f32 * 2.0 / SUBDIVISIONS as f32 - 1.0;
                    let u1 = (column + 1) as f32 * 2.0 / SUBDIVISIONS as f32 - 1.0;
                    let point = |u, v| {
                        let surface_point = match axis {
                            0 => Vec3::new(
                                sign * half_extents.x,
                                u * half_extents.y,
                                v * half_extents.z,
                            ),
                            1 => Vec3::new(
                                u * half_extents.x,
                                sign * half_extents.y,
                                v * half_extents.z,
                            ),
                            _ => Vec3::new(
                                u * half_extents.x,
                                v * half_extents.y,
                                sign * half_extents.z,
                            ),
                        };
                        vehicle_local_to_world(
                            center,
                            round_box_point(surface_point, half_extents, bevel),
                            heading,
                        )
                    };
                    let vertices = [point(u0, v0), point(u1, v0), point(u1, v1), point(u0, v1)];
                    let normal = outward_normal(vertices[0], vertices[1], vertices[2], center);
                    let reverse_winding = match axis {
                        0 | 2 => sign < 0.0,
                        1 => sign > 0.0,
                        _ => false,
                    };
                    let face = if reverse_winding {
                        [vertices[0], vertices[3], vertices[2], vertices[1]]
                    } else {
                        vertices
                    };
                    engine.draw_filled_quad_3d_culled(
                        face[0],
                        face[1],
                        face[2],
                        face[3],
                        light_color_with_view_and_shadowing(
                            color,
                            normal,
                            face_center(vertices),
                            shadow_casters,
                            camera_position,
                        ),
                    );
                }
            }
        }
    }
}

fn round_box_point(point: Vec3, half_extents: Vec3, bevel: f32) -> Vec3 {
    let inner = Vec3::new(
        (half_extents.x - bevel).max(0.0),
        (half_extents.y - bevel).max(0.0),
        (half_extents.z - bevel).max(0.0),
    );
    let core = Vec3::new(
        point.x.clamp(-inner.x, inner.x),
        point.y.clamp(-inner.y, inner.y),
        point.z.clamp(-inner.z, inner.z),
    );
    let offset = Vec3::new(point.x - core.x, point.y - core.y, point.z - core.z);
    let length = (offset.x * offset.x + offset.y * offset.y + offset.z * offset.z).sqrt();
    if length <= f32::EPSILON {
        return point;
    }
    Vec3::new(
        core.x + offset.x * bevel / length,
        core.y + offset.y * bevel / length,
        core.z + offset.z * bevel / length,
    )
}

pub(crate) fn vehicle_local_to_world(position: Vec3, local: Vec3, heading: f32) -> Vec3 {
    let (sin_heading, cos_heading) = heading.sin_cos();
    Vec3::new(
        position.x + local.x * cos_heading + local.z * sin_heading,
        position.y + local.y,
        position.z - local.x * sin_heading + local.z * cos_heading,
    )
}

fn draw_ground(engine: &mut Engine) -> SceneStats {
    let mut stats = SceneStats::default();
    let camera = engine.camera_3d_position();
    if !camera.x.is_finite() || !camera.z.is_finite() {
        return stats;
    }

    let first_tile_x = ((camera.x - GROUND_RENDER_DISTANCE) / GROUND_TILE_SIZE).floor() as i32;
    let last_tile_x = ((camera.x + GROUND_RENDER_DISTANCE) / GROUND_TILE_SIZE).ceil() as i32;
    let first_tile_z = ((camera.z - GROUND_RENDER_DISTANCE) / GROUND_TILE_SIZE).floor() as i32;
    let last_tile_z = ((camera.z + GROUND_RENDER_DISTANCE) / GROUND_TILE_SIZE).ceil() as i32;
    let max_distance_squared = GROUND_RENDER_DISTANCE * GROUND_RENDER_DISTANCE;

    for tile_x in first_tile_x..=last_tile_x {
        let left = tile_x as f32 * GROUND_TILE_SIZE;
        let right = left + GROUND_TILE_SIZE;
        let closest_x = camera.x.clamp(left, right);
        let distance_x = camera.x - closest_x;

        for tile_z in first_tile_z..=last_tile_z {
            let near = tile_z as f32 * GROUND_TILE_SIZE;
            let far = near + GROUND_TILE_SIZE;
            let closest_z = camera.z.clamp(near, far);
            let distance_z = camera.z - closest_z;
            if distance_x * distance_x + distance_z * distance_z > max_distance_squared {
                continue;
            }

            let color = if (tile_x ^ tile_z) & 1 == 0 {
                GROUND_COLOR
            } else {
                GROUND_TILE_ALT_COLOR
            };
            for subdivision_x in 0..GROUND_TILE_SUBDIVISIONS {
                let cell_left =
                    left + (right - left) * subdivision_x as f32 / GROUND_TILE_SUBDIVISIONS as f32;
                let cell_right = left
                    + (right - left) * (subdivision_x + 1) as f32 / GROUND_TILE_SUBDIVISIONS as f32;
                for subdivision_z in 0..GROUND_TILE_SUBDIVISIONS {
                    let cell_near = near
                        + (far - near) * subdivision_z as f32 / GROUND_TILE_SUBDIVISIONS as f32;
                    let cell_far = near
                        + (far - near) * (subdivision_z + 1) as f32
                            / GROUND_TILE_SUBDIVISIONS as f32;
                    let near_left = terrain_point(cell_left, cell_near);
                    let near_right = terrain_point(cell_right, cell_near);
                    let far_left = terrain_point(cell_left, cell_far);
                    let far_right = terrain_point(cell_right, cell_far);
                    let normal = terrain_normal_at(
                        (cell_left + cell_right) * 0.5,
                        (cell_near + cell_far) * 0.5,
                    );
                    engine.draw_filled_quad_3d(
                        near_left,
                        far_left,
                        far_right,
                        near_right,
                        light_color(color, normal),
                    );
                }
            }
            stats.ground_tiles += 1;

            if distance_x * distance_x + distance_z * distance_z
                <= GROUND_TEXTURE_DISTANCE * GROUND_TEXTURE_DISTANCE
            {
                draw_ground_texture(engine, tile_x, tile_z, &mut stats);
            }
        }
    }

    stats
}

fn terrain_point(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, terrain_height_at(x, z), z)
}

fn terrain_normal_at(x: f32, z: f32) -> Vec3 {
    const SAMPLE_DISTANCE: f32 = 0.25;
    let slope_x = (terrain_height_at(x + SAMPLE_DISTANCE, z)
        - terrain_height_at(x - SAMPLE_DISTANCE, z))
        / (2.0 * SAMPLE_DISTANCE);
    let slope_z = (terrain_height_at(x, z + SAMPLE_DISTANCE)
        - terrain_height_at(x, z - SAMPLE_DISTANCE))
        / (2.0 * SAMPLE_DISTANCE);
    let length = (slope_x * slope_x + 1.0 + slope_z * slope_z).sqrt();
    Vec3::new(-slope_x / length, 1.0 / length, -slope_z / length)
}

fn draw_ground_texture(engine: &mut Engine, tile_x: i32, tile_z: i32, stats: &mut SceneStats) {
    const PATCHES_PER_TILE: u32 = 6;
    const PATCH_COLORS: [(u32, u32, u32); 5] = [
        (58, 118, 62),
        (45, 99, 51),
        (72, 128, 67),
        (91, 112, 58),
        (112, 100, 64),
    ];
    let tile_left = tile_x as f32 * GROUND_TILE_SIZE;
    let tile_near = tile_z as f32 * GROUND_TILE_SIZE;
    for patch in 0..PATCHES_PER_TILE {
        let seed = scene_hash(tile_x, tile_z, patch + 1);
        let center_x = tile_left + 0.6 + (seed % 680) as f32 / 100.0;
        let center_z = tile_near + 0.6 + ((seed >> 10) % 680) as f32 / 100.0;
        if center_x.abs() < 3.8 {
            continue;
        }

        let angle = ((seed >> 20) % 628) as f32 / 100.0;
        let (sin, cos) = angle.sin_cos();
        let half_length = 0.18 + ((seed >> 5) % 22) as f32 / 100.0;
        let half_width = 0.08 + ((seed >> 15) % 12) as f32 / 100.0;
        let along = (cos * half_length, sin * half_length);
        let across = (-sin * half_width, cos * half_width);
        let point = |along_scale: f32, across_scale: f32| {
            let x = center_x + along.0 * along_scale + across.0 * across_scale;
            let z = center_z + along.1 * along_scale + across.1 * across_scale;
            Vec3::new(x, terrain_height_at(x, z) + 0.01, z)
        };
        let color = light_color(
            PATCH_COLORS[(seed as usize >> 24) % PATCH_COLORS.len()],
            terrain_normal_at(center_x, center_z),
        );
        engine.draw_filled_quad_3d(
            point(-1.0, -0.75),
            point(0.7, -1.0),
            point(1.0, 0.6),
            point(-0.65, 1.0),
            color,
        );
        stats.texture_patches += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CLOUD_DIRECTIONS, GROUND_HEIGHT, SHADOW_SURFACE_HEIGHT, SUN_LIGHT_DIRECTION, ShadowCaster,
        draw_box_3d, draw_box_3d_with_shadowing, draw_capsule, draw_player_shadow,
        draw_profile_shadow, draw_race_car, draw_scene, light_color, light_color_with_shadowing,
        light_color_with_view_and_shadowing, player_shadow_opacity, projected_shadow_footprint,
        ray_intersects_shadow_caster, sky_direction_screen_position, sun_screen_position,
        sun_visibility, tree_shadow_outline, vehicle_shadow_caster,
    };
    use engine::{Engine, PhysicsBody};
    use renderer::{Camera3D, Vec3, rgb_to_rgb332};

    #[test]
    fn projected_sun_tracks_camera_rotation_and_disappears_behind_camera() {
        let mut engine = Engine::new(320, 240);
        let initial_position = sun_screen_position(&engine).unwrap();
        assert!(initial_position.0 > 160);
        assert!(initial_position.1 < engine.camera_3d_horizon_y() as i32);

        engine.rotate_camera_3d_by(Vec3::new(0.0, 0.4, 0.0));
        let rotated_position = sun_screen_position(&engine).unwrap();
        assert!(rotated_position.0 < initial_position.0);

        let mut facing_away = Engine::new(320, 240);
        facing_away.rotate_camera_3d_by(Vec3::new(0.0, std::f32::consts::PI, 0.0));
        assert!(sun_screen_position(&facing_away).is_none());
    }

    #[test]
    fn projected_clouds_track_camera_yaw_and_pitch() {
        let mut engine = Engine::new(320, 240);
        let initial_position = sky_direction_screen_position(&engine, CLOUD_DIRECTIONS[0]).unwrap();
        assert!(initial_position.0 < 160);
        assert!(initial_position.1 < 120);

        engine.rotate_camera_3d_by(Vec3::new(0.12, 0.2, 0.0));
        let rotated_position = sky_direction_screen_position(&engine, CLOUD_DIRECTIONS[0]).unwrap();
        assert!(rotated_position.0 < initial_position.0);
        assert!(rotated_position.1 < initial_position.1);
    }

    #[test]
    fn directional_shadow_darkens_its_projected_ground_contact() {
        let camera_position = Vec3::new(0.0, 0.0, -5.0);
        let camera_rotation = Vec3::new(0.3, 0.0, 0.0);
        let mut engine = Engine::new(160, 120);
        engine.move_camera_3d_by(camera_position);
        engine.rotate_camera_3d_by(camera_rotation);
        engine.draw_filled_quad_3d(
            Vec3::new(-20.0, GROUND_HEIGHT, 0.0),
            Vec3::new(-20.0, GROUND_HEIGHT, 30.0),
            Vec3::new(20.0, GROUND_HEIGHT, 30.0),
            Vec3::new(20.0, GROUND_HEIGHT, 0.0),
            (80, 120, 72),
        );
        let ground = rgb_to_rgb332((80, 120, 72));

        let center = Vec3::new(0.0, GROUND_HEIGHT, 10.0);
        let object_height = 3.0;
        let shadow_length =
            object_height * super::SUN_HORIZONTAL_LENGTH / super::SUN_LIGHT_DIRECTION.y;
        let shadow_distance = shadow_length * 0.45;
        let shadow_direction = Vec3::new(
            -super::SUN_LIGHT_DIRECTION.x / super::SUN_HORIZONTAL_LENGTH,
            0.0,
            -super::SUN_LIGHT_DIRECTION.z / super::SUN_HORIZONTAL_LENGTH,
        );
        let ground_sample = Vec3::new(
            center.x + shadow_direction.x * shadow_distance,
            SHADOW_SURFACE_HEIGHT,
            center.z + shadow_direction.z * shadow_distance,
        );
        let perpendicular = Vec3::new(-shadow_direction.z, 0.0, shadow_direction.x);
        let outer_edge_sample = Vec3::new(
            center.x + shadow_direction.x * shadow_length * 0.8 + perpendicular.x * 0.26,
            SHADOW_SURFACE_HEIGHT,
            center.z + shadow_direction.z * shadow_length * 0.8 + perpendicular.z * 0.26,
        );
        let mut camera = Camera3D::new();
        camera.move_by(camera_position);
        camera.rotate_by(camera_rotation);
        let ((sample_x, sample_y), _) = camera.project_with_depth(ground_sample, 160, 120).unwrap();
        let ((edge_x, edge_y), _) = camera
            .project_with_depth(outer_edge_sample, 160, 120)
            .unwrap();
        assert_eq!(
            engine
                .framebuffer()
                .get_pixel(sample_x as usize, sample_y as usize),
            Some(ground)
        );
        assert_eq!(
            engine
                .framebuffer()
                .get_pixel(edge_x as usize, edge_y as usize),
            Some(ground)
        );

        let footprint = [(-0.2, -0.25), (0.2, -0.25), (0.2, 0.25), (-0.2, 0.25)];
        let outline = projected_shadow_footprint(
            &footprint,
            center,
            0.0,
            Vec3::new(1.0, 1.0, 1.0),
            object_height,
        );
        draw_profile_shadow(&mut engine, &outline);

        assert_ne!(
            engine
                .framebuffer()
                .get_pixel(sample_x as usize, sample_y as usize),
            Some(ground),
            "the projected ground point inside the shadow should be darkened"
        );
        assert_ne!(
            engine
                .framebuffer()
                .get_pixel(edge_x as usize, edge_y as usize),
            Some(ground),
            "the soft outer edge should remain visible after RGB332 quantization"
        );
    }

    #[test]
    fn player_shadow_moves_when_the_player_jumps() {
        let render_shadow = |player_y| {
            let mut engine = Engine::new(160, 120);
            engine.move_camera_3d_by(Vec3::new(0.0, 0.0, -5.0));
            engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));
            engine.draw_filled_quad_3d(
                Vec3::new(-20.0, GROUND_HEIGHT, 0.0),
                Vec3::new(-20.0, GROUND_HEIGHT, 30.0),
                Vec3::new(20.0, GROUND_HEIGHT, 30.0),
                Vec3::new(20.0, GROUND_HEIGHT, 0.0),
                (80, 120, 72),
            );
            draw_player_shadow(&mut engine, Vec3::new(0.0, player_y, 10.0));
            engine.framebuffer().pixels().to_vec()
        };

        let grounded_shadow = render_shadow(GROUND_HEIGHT + super::PLAYER_HALF_HEIGHT);
        let airborne_shadow = render_shadow(GROUND_HEIGHT + super::PLAYER_HALF_HEIGHT + 1.0);

        assert!(
            grounded_shadow
                .iter()
                .any(|pixel| *pixel == rgb_to_rgb332((80, 120, 72)))
        );
        assert_ne!(
            grounded_shadow, airborne_shadow,
            "the player's ground shadow should move and soften as the player rises"
        );
        assert!(
            player_shadow_opacity(1.0) < player_shadow_opacity(0.0),
            "an airborne shadow should fade with distance from the ground"
        );
    }

    #[test]
    fn tree_shadow_uses_the_rendered_canopy_width_and_sun_direction() {
        let base = Vec3::new(1.5, GROUND_HEIGHT, 8.0);
        let seed = 0x5EED;
        let lower_radius = 1.05 + ((seed >> 5) % 35) as f32 / 100.0;
        let outline = tree_shadow_outline(base, seed);
        let horizontal_sun_length = (SUN_LIGHT_DIRECTION.x * SUN_LIGHT_DIRECTION.x
            + SUN_LIGHT_DIRECTION.z * SUN_LIGHT_DIRECTION.z)
            .sqrt();
        let shadow_direction = Vec3::new(
            -SUN_LIGHT_DIRECTION.x / horizontal_sun_length,
            0.0,
            -SUN_LIGHT_DIRECTION.z / horizontal_sun_length,
        );
        let perpendicular = Vec3::new(-shadow_direction.z, 0.0, shadow_direction.x);
        let across_shadow = |point: &Vec3| {
            (point.x - base.x) * perpendicular.x + (point.z - base.z) * perpendicular.z
        };
        let shadow_width = outline
            .iter()
            .map(across_shadow)
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), value| {
                (min.min(value), max.max(value))
            });
        let shadow_length = outline
            .iter()
            .map(|point| {
                (point.x - base.x) * shadow_direction.x + (point.z - base.z) * shadow_direction.z
            })
            .fold(f32::NEG_INFINITY, f32::max);
        let trunk_height = 1.15 + (seed % 35) as f32 / 100.0;
        let tree_height = (trunk_height + lower_radius * 1.5)
            .max(trunk_height + lower_radius * 0.45 + lower_radius * 0.72 * 1.55);

        assert!(shadow_width.1 - shadow_width.0 > lower_radius * 1.6);
        assert!(shadow_length > tree_height * horizontal_sun_length / SUN_LIGHT_DIRECTION.y * 0.9);
        assert!(
            outline
                .iter()
                .all(|point| (point.y - SHADOW_SURFACE_HEIGHT).abs() < f32::EPSILON)
        );
    }

    #[test]
    fn first_person_scene_keeps_the_players_ground_shadow() {
        let player_position = Vec3::new(5.5, GROUND_HEIGHT + 0.9, 0.0);
        let vehicle = PhysicsBody::new(Vec3::new(80.0, -0.35, 80.0), Vec3::new(0.9, 0.65, 1.2));
        let mut engine = Engine::new(160, 120);
        let camera_position = Vec3::new(5.5, 0.7, -3.0);
        let camera_rotation = Vec3::new(0.35, 0.0, 0.0);
        engine.move_camera_3d_by(camera_position);
        engine.rotate_camera_3d_by(camera_rotation);
        let shadow_direction = Vec3::new(
            -super::SUN_LIGHT_DIRECTION.x / super::SUN_HORIZONTAL_LENGTH,
            0.0,
            -super::SUN_LIGHT_DIRECTION.z / super::SUN_HORIZONTAL_LENGTH,
        );
        let sample = Vec3::new(
            player_position.x + shadow_direction.x * 0.2,
            SHADOW_SURFACE_HEIGHT,
            player_position.z + shadow_direction.z * 0.2,
        );
        let mut camera = Camera3D::new();
        camera.move_by(camera_position);
        camera.rotate_by(camera_rotation);
        let ((sample_x, sample_y), _) = camera
            .project_with_depth(sample, 160, 120)
            .expect("the expected player shadow sample should be visible");

        let nearby_player = PhysicsBody::new(player_position, Vec3::new(0.3, 0.9, 0.3));
        draw_scene(&mut engine, &nearby_player, &vehicle, 0.0, false, false);
        let pixel_with_player = engine
            .framebuffer()
            .get_pixel(sample_x as usize, sample_y as usize)
            .unwrap();

        let distant_player = PhysicsBody::new(
            Vec3::new(-80.0, GROUND_HEIGHT + 0.9, -80.0),
            Vec3::new(0.3, 0.9, 0.3),
        );
        draw_scene(&mut engine, &distant_player, &vehicle, 0.0, false, false);
        let pixel_without_player = engine
            .framebuffer()
            .get_pixel(sample_x as usize, sample_y as usize)
            .unwrap();

        assert_ne!(
            pixel_with_player, pixel_without_player,
            "first-person roaming should still cast the player's shadow onto the ground"
        );
    }

    #[test]
    fn player_model_changes_orientation_with_heading() {
        let render_player = |heading| {
            let mut engine = Engine::new(160, 120);
            engine.move_camera_3d_by(Vec3::new(0.0, 0.0, -5.0));
            engine.rotate_camera_3d_by(Vec3::new(0.25, 0.0, 0.0));
            draw_capsule(&mut engine, Vec3::default(), heading, &[]);
            engine
        };

        let facing_forward = render_player(0.0);
        let facing_right = render_player(std::f32::consts::FRAC_PI_2);

        assert_ne!(
            facing_forward.framebuffer().pixels(),
            facing_right.framebuffer().pixels(),
            "the rotated player mesh and heading marker should change the rendered silhouette"
        );
    }

    #[test]
    fn object_surface_behind_a_blocker_receives_directional_shadow() {
        let camera_position = Vec3::new(0.0, -0.47, 2.0);
        let camera_rotation = Vec3::new(0.0, std::f32::consts::PI, 0.0);
        let receiver_center = Vec3::new(0.0, -0.47, 0.0);
        let receiver_extents = Vec3::new(0.82, 0.22, 1.15);
        let receiver_surface = Vec3::new(0.0, -0.47, 1.15);
        let blocker = ShadowCaster::new(Vec3::new(0.0, 0.0, 4.0), Vec3::new(1.0, 1.0, 1.0));
        assert!(ray_intersects_shadow_caster(
            receiver_surface,
            super::SUN_LIGHT_DIRECTION,
            blocker,
        ));
        assert!(!ray_intersects_shadow_caster(
            Vec3::new(0.0, 0.0, 6.0),
            super::SUN_LIGHT_DIRECTION,
            blocker,
        ));

        let mut lit_engine = Engine::new(160, 120);
        let mut shadowed_engine = Engine::new(160, 120);
        for engine in [&mut lit_engine, &mut shadowed_engine] {
            engine.move_camera_3d_by(camera_position);
            engine.rotate_camera_3d_by(camera_rotation);
        }
        draw_box_3d_with_shadowing(
            &mut lit_engine,
            receiver_center,
            receiver_extents,
            0.0,
            (220, 150, 100),
            &[],
        );
        draw_box_3d_with_shadowing(
            &mut shadowed_engine,
            receiver_center,
            receiver_extents,
            0.0,
            (220, 150, 100),
            &[blocker],
        );

        let mut camera = Camera3D::new();
        camera.move_by(camera_position);
        camera.rotate_by(camera_rotation);
        let ((sample_x, sample_y), _) = camera
            .project_with_depth(receiver_surface, 160, 120)
            .unwrap();
        let lit_pixel = lit_engine
            .framebuffer()
            .get_pixel(sample_x as usize, sample_y as usize)
            .unwrap();
        let shadowed_pixel = shadowed_engine
            .framebuffer()
            .get_pixel(sample_x as usize, sample_y as usize)
            .unwrap();
        assert_ne!(lit_pixel, shadowed_pixel);
        let (lit_red, lit_green, lit_blue) = lit_pixel.to_rgb888();
        let (shadow_red, shadow_green, shadow_blue) = shadowed_pixel.to_rgb888();
        assert!(
            u16::from(shadow_red) + u16::from(shadow_green) + u16::from(shadow_blue)
                < u16::from(lit_red) + u16::from(lit_green) + u16::from(lit_blue),
            "sun-facing surfaces behind a blocker should receive less direct light"
        );
    }

    #[test]
    fn sun_disk_rays_produce_partial_visibility_and_soften_shadows() {
        let sun_center = Vec3::new(
            SUN_LIGHT_DIRECTION.x / super::SUN_LIGHT_DIRECTION_LENGTH * 5.0,
            SUN_LIGHT_DIRECTION.y / super::SUN_LIGHT_DIRECTION_LENGTH * 5.0,
            SUN_LIGHT_DIRECTION.z / super::SUN_LIGHT_DIRECTION_LENGTH * 5.0,
        );
        let small_blocker = ShadowCaster::new(sun_center, Vec3::new(0.05, 0.05, 0.05));
        let large_blocker = ShadowCaster::new(sun_center, Vec3::new(1.0, 1.0, 1.0));
        let unoccluded_visibility = sun_visibility(Vec3::default(), &[]);
        let partial_visibility = sun_visibility(Vec3::default(), &[small_blocker]);
        let blocked_visibility = sun_visibility(Vec3::default(), &[large_blocker]);

        assert_eq!(unoccluded_visibility, 1.0);
        assert!(partial_visibility > 0.0 && partial_visibility < 1.0);
        assert_eq!(blocked_visibility, 0.0);

        let surface_normal = Vec3::new(0.0, 1.0, 0.0);
        let lit = light_color_with_shadowing((240, 200, 160), surface_normal, Vec3::default(), &[]);
        let penumbra = light_color_with_shadowing(
            (240, 200, 160),
            surface_normal,
            Vec3::default(),
            &[small_blocker],
        );
        let umbra = light_color_with_shadowing(
            (240, 200, 160),
            surface_normal,
            Vec3::default(),
            &[large_blocker],
        );
        let brightness = |(red, green, blue): (u32, u32, u32)| red + green + blue;
        assert!(brightness(umbra) < brightness(penumbra));
        assert!(brightness(penumbra) < brightness(lit));
    }

    #[test]
    fn surfaces_inside_a_shadow_caster_do_not_self_shadow() {
        let caster = ShadowCaster::new(Vec3::default(), Vec3::new(0.8, 0.6, 1.0));

        assert_eq!(sun_visibility(Vec3::default(), &[caster]), 1.0);
    }

    #[test]
    fn vehicle_caster_shadows_surfaces_in_its_sunward_path() {
        let vehicle_position = Vec3::new(0.0, -0.35, 5.0);
        let caster = vehicle_shadow_caster(vehicle_position, 0.0);
        let surface = Vec3::new(0.0, -0.95, 2.0);
        let normal = super::normalized(SUN_LIGHT_DIRECTION);
        let lit = light_color_with_shadowing((180, 160, 140), normal, surface, &[]);
        let shadowed = light_color_with_shadowing((180, 160, 140), normal, surface, &[caster]);
        let brightness = |(red, green, blue): (u32, u32, u32)| red + green + blue;

        assert!(sun_visibility(surface, &[caster]) < 1.0);
        assert_eq!(sun_visibility(vehicle_position, &[caster]), 1.0);
        assert!(brightness(shadowed) < brightness(lit));
    }

    #[test]
    fn hemispheric_light_tints_upward_faces_from_the_sky_and_downward_faces_from_ground() {
        let upward = light_color((120, 120, 120), Vec3::new(0.0, 1.0, 0.0));
        let downward = light_color((120, 120, 120), Vec3::new(0.0, -1.0, 0.0));

        assert!(upward.2 > upward.0, "sky fill should be blue-tinted");
        assert!(
            downward.0 > downward.2,
            "ground bounce should be warm-tinted"
        );
    }

    #[test]
    fn sun_facing_surfaces_receive_more_light_than_back_faces() {
        let sun_direction = super::normalized(SUN_LIGHT_DIRECTION);
        let back_facing = Vec3::new(-sun_direction.x, -sun_direction.y, -sun_direction.z);
        let front = light_color((160, 160, 160), sun_direction);
        let back = light_color((160, 160, 160), back_facing);
        let brightness = |(red, green, blue): (u32, u32, u32)| red + green + blue;

        assert!(
            brightness(front) > brightness(back) * 2,
            "sun-facing surfaces should receive visibly stronger direct illumination"
        );
    }

    #[test]
    fn specular_sunlight_highlight_increases_with_camera_alignment() {
        let normal = super::normalized(SUN_LIGHT_DIRECTION);
        let point = Vec3::default();
        let diffuse_only = light_color_with_shadowing((64, 64, 64), normal, point, &[]);
        let aligned_view =
            light_color_with_view_and_shadowing((64, 64, 64), normal, point, &[], normal);

        assert!(aligned_view.0 > diffuse_only.0);
        assert!(aligned_view.1 > diffuse_only.1);
        assert!(aligned_view.2 > diffuse_only.2);
    }

    #[test]
    fn vehicle_behind_showcase_cube_is_occluded_by_its_front_face() {
        let mut engine = Engine::new(320, 240);
        let cube_center = Vec3::new(0.0, 0.0, 4.0);
        let vehicle_position = Vec3::new(0.0, -0.35, 7.0);
        let cube_front_color = light_color((255, 80, 80), Vec3::new(0.0, 0.0, -1.0));

        engine.clear((0, 0, 0));
        draw_race_car(
            &mut engine,
            Vec3::new(0.0, -1.0, 7.0),
            vehicle_position,
            0.0,
            &[],
        );
        let car_pixel = engine.framebuffer().get_pixel(160, 128);
        assert_ne!(
            car_pixel,
            Some(rgb_to_rgb332((0, 0, 0))),
            "the sample pixel must be visibly covered by the car before adding the cube"
        );

        engine.clear((0, 0, 0));
        draw_box_3d(
            &mut engine,
            cube_center,
            Vec3::new(1.0, 1.0, 1.0),
            0.0,
            (255, 80, 80),
        );
        draw_race_car(
            &mut engine,
            Vec3::new(0.0, -1.0, 7.0),
            vehicle_position,
            0.0,
            &[],
        );

        assert_eq!(
            engine.framebuffer().get_pixel(160, 128),
            Some(rgb_to_rgb332(cube_front_color)),
            "the nearer cube face should remain visible where the car overlaps it"
        );
    }

    #[test]
    fn vehicle_model_has_detail_beyond_the_body_blocks_and_wheels() {
        let mut engine = Engine::new(320, 240);
        draw_race_car(
            &mut engine,
            Vec3::new(0.0, -1.0, 7.0),
            Vec3::new(0.0, -0.35, 7.0),
            0.0,
            &[],
        );

        assert!(
            engine.geometry_stats().triangles > 5_000,
            "the imported car mesh should render its textured triangles"
        );
    }

    #[test]
    fn airborne_vehicle_model_is_rendered_above_the_ground() {
        let mut engine = Engine::new(320, 240);
        let body_center = Vec3::new(0.0, -0.35, 7.0);
        draw_race_car(
            &mut engine,
            Vec3::new(0.0, -1.0, 7.0),
            body_center,
            0.0,
            &[],
        );
        let grounded_pixels = engine.framebuffer().pixels().to_vec();

        engine.clear((0, 0, 0));
        draw_race_car(
            &mut engine,
            Vec3::new(0.0, 0.0, 7.0),
            Vec3::new(0.0, 0.65, 7.0),
            0.0,
            &[],
        );

        assert_ne!(engine.framebuffer().pixels(), grounded_pixels);
    }

    #[test]
    fn directional_lighting_adds_warm_sunlight_and_ambient_fill() {
        let lit = light_color((120, 120, 120), Vec3::new(0.0, 1.0, 0.0));
        let unlit = light_color((120, 120, 120), Vec3::new(0.0, -1.0, 0.0));

        assert!(lit.0 > unlit.0);
        assert!(lit.1 > unlit.1);
        assert!(lit.2 > unlit.2);
        assert!(lit.0 <= lit.2 + 2);

        let sky_fill = light_color((120, 120, 120), Vec3::new(-0.9, 0.3, -0.1));
        assert!(sky_fill.2 > sky_fill.0);
    }
}
