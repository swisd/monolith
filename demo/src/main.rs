mod gameplay;
mod scene;
mod telemetry;
pub use demo::assets;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
use engine::{DebugOverlay, Engine, NotificationCenter};
#[cfg(not(target_arch = "wasm32"))]
use gameplay::{
    CAMERA_MOUSE_SENSITIVITY, GROUND_HEIGHT, InteractionResult, PLAYER_EYE_HEIGHT,
    PLAYER_HALF_HEIGHT, TrailCacheState, VEHICLE_EYE_HEIGHT, VehicleState,
    adjust_mouse_sensitivity, interact_with_world, new_physics_world, new_player_body,
    new_vehicle_body, process_camera_input, process_mouse_input, update_follow_camera,
    update_vehicle,
};
#[cfg(all(test, not(target_arch = "wasm32")))]
use gameplay::{MAX_MOUSE_SENSITIVITY, MIN_MOUSE_SENSITIVITY, PLAYER_RADIUS, toggle_vehicle};
#[cfg(not(target_arch = "wasm32"))]
use renderer::{ColorMode, Vec3};
#[cfg(all(test, not(target_arch = "wasm32")))]
use scene::{GROUND_TILE_ALT_COLOR, draw_capsule, draw_scene, vehicle_local_to_world};
#[cfg(not(target_arch = "wasm32"))]
use scene::{SCENE_BACKGROUND_COLOR, draw_crosshair, draw_scene_with_caches};
#[cfg(not(target_arch = "wasm32"))]
use sdl2::VideoSubsystem;
#[cfg(not(target_arch = "wasm32"))]
use sdl2::event::{Event, WindowEvent};
#[cfg(not(target_arch = "wasm32"))]
use sdl2::keyboard::Scancode;
#[cfg(not(target_arch = "wasm32"))]
use sdl2::pixels::PixelFormatEnum;
#[cfg(not(target_arch = "wasm32"))]
use sdl2::rect::Rect;
#[cfg(not(target_arch = "wasm32"))]
use sdl2::render::WindowCanvas;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant};
#[cfg(not(target_arch = "wasm32"))]
use telemetry::build_debug_lines;

const RESOLUTIONS: [(usize, usize); 3] = [(1080, 720), (640, 480), (800, 600)];
#[cfg(not(target_arch = "wasm32"))]
const MAX_DISPLAY_WIDTH: usize = 1080;
#[cfg(not(target_arch = "wasm32"))]
const MAX_DISPLAY_HEIGHT: usize = 720;

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let mut resolution_index = 0;
    let sdl_context = sdl2::init().expect("could not initialize SDL");
    let video_subsystem = sdl_context.video().expect("could not initialize SDL video");
    let mut canvas = create_window(&video_subsystem, resolution_index, ColorMode::Rgb332);
    let texture_creator = canvas.texture_creator();
    let mut display_texture = texture_creator
        .create_texture_streaming(
            PixelFormatEnum::RGB24,
            MAX_DISPLAY_WIDTH as u32,
            MAX_DISPLAY_HEIGHT as u32,
        )
        .expect("could not create renderer demo texture");
    let mouse = sdl_context.mouse();
    mouse.set_relative_mouse_mode(true);
    mouse.show_cursor(false);
    let mut event_pump = sdl_context
        .event_pump()
        .expect("could not create SDL event pump");
    let (width, height) = RESOLUTIONS[resolution_index];
    let mut engine = Engine::new(width, height);
    let mut display_pixels = vec![0; MAX_DISPLAY_WIDTH * MAX_DISPLAY_HEIGHT * 3];
    let physics_world = new_physics_world();
    let mut player = new_player_body(Vec3::new(2.5, GROUND_HEIGHT + PLAYER_HALF_HEIGHT, 0.0));
    let mut vehicle_body = new_vehicle_body();
    let mut vehicle = VehicleState::default();
    let mut in_vehicle = false;
    let mut trail_caches = TrailCacheState::default();
    let mut third_person_view = true;
    engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));
    update_follow_camera(&mut engine, &player, third_person_view, PLAYER_EYE_HEIGHT);
    let mut mouse_captured = true;
    let mut mouse_sensitivity = CAMERA_MOUSE_SENSITIVITY;
    let mut debug_overlay = DebugOverlay::new();
    let mut notifications = NotificationCenter::new();
    notifications.info("WASD MOVE, SPACE JUMP, E INTERACT, C COLOR MODE");
    if let Some(error) = scene::race_car_model_error() {
        notifications.error(format!("RACE CAR MODEL FAILED: {error}"));
    }
    let mut previous_frame = Instant::now();
    let mut window_open = true;

    while window_open {
        let frame_start = Instant::now();
        let was_mouse_captured = mouse_captured;
        let mut pressed_keys = Vec::new();
        let mut mouse_clicked = false;
        let mut mouse_delta = (0.0, 0.0);
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => window_open = false,
                Event::KeyDown {
                    scancode: Some(scancode),
                    repeat: false,
                    ..
                } => pressed_keys.push(scancode),
                Event::MouseButtonDown {
                    mouse_btn: sdl2::mouse::MouseButton::Left,
                    ..
                } => mouse_clicked = true,
                Event::MouseMotion { xrel, yrel, .. } => {
                    mouse_delta.0 += xrel as f32;
                    mouse_delta.1 += yrel as f32;
                }
                Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } => mouse_captured = false,
                _ => {}
            }
        }
        if !window_open {
            break;
        }
        if process_mouse_capture_input(
            &mut mouse_captured,
            pressed_keys.contains(&Scancode::Escape),
            mouse_clicked,
        ) {
            break;
        }
        if mouse_captured != was_mouse_captured {
            mouse.set_relative_mouse_mode(mouse_captured);
            mouse.show_cursor(!mouse_captured);
            mouse_delta = (0.0, 0.0);
        }
        if pressed_keys.contains(&Scancode::F3) {
            debug_overlay.toggle();
            notifications.debug(if debug_overlay.is_enabled() {
                "DEBUG OVERLAY ENABLED"
            } else {
                "DEBUG OVERLAY DISABLED"
            });
        }

        if let Some(new_resolution_index) = resolution_index_for_keys(&pressed_keys)
            && new_resolution_index != resolution_index
        {
            resolution_index = new_resolution_index;
            let (width, height) = RESOLUTIONS[resolution_index];
            engine.resize(width, height);
            canvas
                .window_mut()
                .set_size(width as u32, height as u32)
                .expect("could not resize renderer demo window");
            canvas
                .window_mut()
                .set_title(&window_title(resolution_index, engine.color_mode()))
                .expect("could not update renderer demo window title");
            continue;
        }

        if pressed_keys.contains(&Scancode::C) {
            let color_mode = engine.color_mode().next();
            engine.set_color_mode(color_mode);
            notifications.info(format!("COLOR MODE: {}", color_mode.label()));
            canvas
                .window_mut()
                .set_title(&window_title(resolution_index, color_mode))
                .expect("could not update renderer demo window title");
        }

        if pressed_keys.contains(&Scancode::T) || pressed_keys.contains(&Scancode::G) {
            mouse_sensitivity = adjust_mouse_sensitivity(
                mouse_sensitivity,
                pressed_keys.contains(&Scancode::T),
                pressed_keys.contains(&Scancode::G),
            );
        }

        let (movement_velocity, steering, throttle, brake, jump) = {
            let keyboard = event_pump.keyboard_state();
            let movement_velocity = process_camera_input(
                &mut engine,
                !in_vehicle && keyboard.is_scancode_pressed(Scancode::A),
                !in_vehicle && keyboard.is_scancode_pressed(Scancode::D),
                !in_vehicle && keyboard.is_scancode_pressed(Scancode::W),
                !in_vehicle && keyboard.is_scancode_pressed(Scancode::S),
                keyboard.is_scancode_pressed(Scancode::Left),
                keyboard.is_scancode_pressed(Scancode::Right),
                keyboard.is_scancode_pressed(Scancode::Up),
                keyboard.is_scancode_pressed(Scancode::Down),
                keyboard.is_scancode_pressed(Scancode::Q),
                false,
            );
            (
                movement_velocity,
                (i32::from(keyboard.is_scancode_pressed(Scancode::D))
                    - i32::from(keyboard.is_scancode_pressed(Scancode::A))) as f32,
                (i32::from(keyboard.is_scancode_pressed(Scancode::W))
                    - i32::from(keyboard.is_scancode_pressed(Scancode::S))) as f32,
                keyboard.is_scancode_pressed(Scancode::Space),
                keyboard.is_scancode_pressed(Scancode::Space),
            )
        };
        update_camera_look(&mut engine, mouse_captured, mouse_delta, mouse_sensitivity);
        if pressed_keys.contains(&Scancode::V) {
            third_person_view = !third_person_view;
            notifications.info(if third_person_view {
                "THIRD-PERSON VIEW"
            } else {
                "FIRST-PERSON VIEW"
            });
        }
        if pressed_keys.contains(&Scancode::E) {
            match interact_with_world(
                &mut in_vehicle,
                &mut player,
                &vehicle_body,
                &mut vehicle,
                &mut trail_caches,
            ) {
                InteractionResult::EnteredVehicle => notifications.info("ENTERED VEHICLE"),
                InteractionResult::ExitedVehicle => notifications.info("LEFT VEHICLE"),
                InteractionResult::CollectedTrailCache { collected, total } => {
                    notifications.info(format!("TRAIL CACHE FOUND {collected}/{total}"))
                }
                InteractionResult::NothingNearby => {
                    notifications.warning("NOTHING NEARBY TO INTERACT WITH")
                }
            }
        }
        if pressed_keys.contains(&Scancode::R) {
            engine.reset_camera_3d();
            engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));
            player = new_player_body(Vec3::new(2.5, GROUND_HEIGHT + PLAYER_HALF_HEIGHT, 0.0));
            vehicle_body = new_vehicle_body();
            vehicle = VehicleState::default();
            in_vehicle = false;
            trail_caches = TrailCacheState::default();
            notifications.info("SCENE RESET");
        }

        let frame_duration = previous_frame.elapsed();
        let delta_seconds = frame_duration.as_secs_f32().min(0.1);
        notifications.update(delta_seconds);
        previous_frame = Instant::now();
        if in_vehicle {
            let previous_heading = vehicle.heading;
            update_vehicle(
                &mut vehicle,
                &mut vehicle_body,
                &physics_world,
                steering,
                throttle,
                brake,
                delta_seconds,
            );
            engine.rotate_camera_3d_by(Vec3::new(0.0, vehicle.heading - previous_heading, 0.0));
        } else {
            physics_world.step_body(&mut player, movement_velocity, jump, delta_seconds);
        }
        let (followed_body, eye_height) = if in_vehicle {
            (&vehicle_body, VEHICLE_EYE_HEIGHT)
        } else {
            (&player, PLAYER_EYE_HEIGHT)
        };
        update_follow_camera(&mut engine, followed_body, third_person_view, eye_height);

        let scene_stats = draw_scene_with_caches(
            &mut engine,
            &player,
            &vehicle_body,
            vehicle.heading,
            vehicle.pitch,
            vehicle.roll,
            third_person_view,
            in_vehicle,
            &trail_caches,
        );
        draw_crosshair(&mut engine);
        if debug_overlay.is_enabled() {
            let background = renderer::rgb_to_color(SCENE_BACKGROUND_COLOR, engine.color_mode());
            let visible_pixels = engine
                .framebuffer()
                .pixels()
                .iter()
                .filter(|pixel| **pixel != background)
                .count();
            let (engine_debug_lines, demo_debug_lines) = build_debug_lines(
                &engine,
                1.0 / frame_duration.as_secs_f32().max(f32::EPSILON),
                frame_duration.as_secs_f32() * 1000.0,
                if in_vehicle { &vehicle_body } else { &player },
                &vehicle_body,
                vehicle.heading,
                mouse_sensitivity,
                vehicle.speed,
                third_person_view,
                in_vehicle,
                mouse_captured,
                physics_world.collision_boxes().len(),
                scene_stats,
                visible_pixels,
            );
            debug_overlay.draw(&mut engine, &engine_debug_lines, &demo_debug_lines);
        }
        notifications.draw(&mut engine);
        let width = engine.framebuffer().width();
        let height = engine.framebuffer().height();
        for (y, row) in engine
            .framebuffer()
            .pixels()
            .chunks_exact(width)
            .enumerate()
        {
            let display_row_start = y * MAX_DISPLAY_WIDTH * 3;
            for (x, pixel) in row.iter().enumerate() {
                let (red, green, blue) = pixel.to_rgb888();
                let display_index = display_row_start + x * 3;
                display_pixels[display_index] = red;
                display_pixels[display_index + 1] = green;
                display_pixels[display_index + 2] = blue;
            }
        }

        display_texture
            .update(None, &display_pixels, MAX_DISPLAY_WIDTH * 3)
            .expect("could not update renderer demo texture");
        canvas.clear();
        canvas
            .copy(
                &display_texture,
                Some(Rect::new(0, 0, width as u32, height as u32)),
                None,
            )
            .expect("could not draw renderer demo texture");
        canvas.present();

        let frame_budget = Duration::from_secs_f64(1.0 / 60.0);
        if let Some(remaining) = frame_budget.checked_sub(frame_start.elapsed()) {
            std::thread::sleep(remaining);
        }
    }

    mouse.set_relative_mouse_mode(false);
    mouse.show_cursor(true);
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn window_title(resolution_index: usize, color_mode: ColorMode) -> String {
    let (width, height) = RESOLUTIONS[resolution_index];
    format!(
        "{} Engine Demo - Mouse/arrows: look | WASD: roam/drive | Space: jump/brake | E: interact | V: view | C: color mode | F3: debug | T/G: sensitivity | 1-3: resolution ({width}x{height}) | R: reset | Esc: release/quit | Click: recapture",
        color_mode.label()
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn create_window(
    video_subsystem: &VideoSubsystem,
    resolution_index: usize,
    color_mode: ColorMode,
) -> WindowCanvas {
    let (width, height) = RESOLUTIONS[resolution_index];
    video_subsystem
        .window(
            &window_title(resolution_index, color_mode),
            width as u32,
            height as u32,
        )
        .position_centered()
        .build()
        .expect("could not create renderer demo window")
        .into_canvas()
        .software()
        .build()
        .expect("could not create renderer demo canvas")
}

#[cfg(not(target_arch = "wasm32"))]
fn process_mouse_capture_input(
    mouse_captured: &mut bool,
    escape_pressed: bool,
    mouse_clicked: bool,
) -> bool {
    if escape_pressed {
        if *mouse_captured {
            *mouse_captured = false;
            false
        } else {
            true
        }
    } else if !*mouse_captured && mouse_clicked {
        *mouse_captured = true;
        false
    } else {
        false
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn update_camera_look(
    engine: &mut Engine,
    mouse_captured: bool,
    mouse_delta: (f32, f32),
    mouse_sensitivity: f32,
) {
    if mouse_captured {
        process_mouse_input(engine, mouse_delta.0, mouse_delta.1, mouse_sensitivity);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn resolution_index_for_keys(keys: &[Scancode]) -> Option<usize> {
    if keys.contains(&Scancode::Num1) {
        Some(0)
    } else if keys.contains(&Scancode::Num2) {
        Some(1)
    } else if keys.contains(&Scancode::Num3) {
        Some(2)
    } else {
        None
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{
        CAMERA_MOUSE_SENSITIVITY, GROUND_TILE_ALT_COLOR, InteractionResult, MAX_MOUSE_SENSITIVITY,
        MIN_MOUSE_SENSITIVITY, PLAYER_HALF_HEIGHT, PLAYER_RADIUS, RESOLUTIONS, TrailCacheState,
        VEHICLE_EYE_HEIGHT, VehicleState, adjust_mouse_sensitivity, draw_capsule, draw_crosshair,
        draw_scene, draw_scene_with_caches, interact_with_world, new_player_body, new_vehicle_body,
        process_camera_input, process_mouse_capture_input, process_mouse_input,
        resolution_index_for_keys, toggle_vehicle, update_camera_look, update_vehicle,
        vehicle_local_to_world,
    };
    use engine::{CollisionBox, Engine, PhysicsWorld};
    use renderer::Vec3;
    use sdl2::keyboard::Scancode;

    #[test]
    fn demo_scene_renders_pixels_at_default_resolution() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);
        let player = new_player_body(Vec3::new(2.5, -0.1, 0.0));
        let vehicle = new_vehicle_body();

        let stats = draw_scene(&mut engine, &player, &vehicle, 0.0, true, false);

        let background = renderer::rgb_to_rgb332((12, 16, 28));
        assert!(
            engine
                .framebuffer()
                .pixels()
                .iter()
                .any(|pixel| *pixel != background)
        );
        let geometry_stats = engine.geometry_stats();
        let added_surfaces = stats.texture_patches + stats.road_segments + 5 + stats.trees * 47;
        let added_triangles =
            stats.texture_patches * 2 + (stats.road_segments + 5) * 2 + stats.trees * 74;
        assert!(geometry_stats.surfaces > 6);
        assert!(geometry_stats.triangles > stats.ground_tiles * 2 + added_triangles + 600);
        assert!(geometry_stats.surfaces > stats.ground_tiles + added_surfaces + 300);
    }

    #[test]
    fn demo_scene_renders_a_sky_and_procedural_world_features() {
        let mut engine = Engine::new(320, 240);
        engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));
        engine.move_camera_3d_by(Vec3::new(0.0, 0.0, 6.0));
        let player = new_player_body(Vec3::new(2.5, -0.1, 0.0));
        let vehicle = new_vehicle_body();

        let stats = draw_scene(&mut engine, &player, &vehicle, 0.0, true, false);

        let pixels = engine.framebuffer().pixels();
        assert!(pixels.contains(&renderer::rgb_to_rgb332(crate::scene::SKY_HORIZON_COLOR)));
        assert!(pixels.contains(&renderer::rgb_to_rgb332(crate::scene::SKY_TOP_COLOR)));
        assert!(pixels.contains(&renderer::rgb_to_rgb332(crate::scene::SKY_SUN_COLOR)));
        assert!(
            pixels.contains(&renderer::rgb_to_rgb332(crate::scene::light_color(
                (58, 118, 62),
                Vec3::new(0.0, 1.0, 0.0)
            )))
        );
        assert!(
            pixels.contains(&renderer::rgb_to_rgb332(crate::scene::light_color(
                (54, 60, 67),
                Vec3::new(0.0, 1.0, 0.0)
            )))
        );
        assert!(
            pixels.contains(&renderer::rgb_to_rgb332(crate::scene::light_color(
                (245, 196, 72),
                Vec3::new(0.0, 1.0, 0.0)
            )))
        );
        assert!(stats.texture_patches > 0);
        assert!(stats.road_segments > 0);
        assert!(stats.trees > 0);
        assert!(stats.boulders > 0);
        assert_eq!(stats.ponds, 1);
        assert_eq!(stats.trail_caches, 3);
    }

    #[test]
    fn collected_trail_cache_disappears_from_the_scene() {
        let mut engine = Engine::new(320, 240);
        let cache_position = crate::gameplay::TRAIL_CACHE_POSITIONS[0];
        let mut player = new_player_body(Vec3::new(cache_position.x, -0.1, cache_position.z));
        let vehicle_body = new_vehicle_body();
        let mut vehicle = VehicleState::default();
        let mut trail_caches = TrailCacheState::default();
        let mut in_vehicle = false;

        let before = draw_scene_with_caches(
            &mut engine,
            &player,
            &vehicle_body,
            0.0,
            0.0,
            0.0,
            true,
            false,
            &trail_caches,
        );
        assert_eq!(before.trail_caches, 3);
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
                total: crate::gameplay::TRAIL_CACHE_POSITIONS.len(),
            }
        );

        let after = draw_scene_with_caches(
            &mut engine,
            &player,
            &vehicle_body,
            0.0,
            0.0,
            0.0,
            true,
            false,
            &trail_caches,
        );
        assert_eq!(after.trail_caches, 2);
    }

    #[test]
    fn demo_ground_renders_multiple_tile_shades() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);
        let player = new_player_body(Vec3::new(2.5, -0.1, 0.0));
        let vehicle = new_vehicle_body();

        draw_scene(&mut engine, &player, &vehicle, 0.0, true, false);

        let ground = renderer::rgb_to_rgb332(crate::scene::light_color(
            (48, 96, 56),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let alternate_ground = renderer::rgb_to_rgb332(crate::scene::light_color(
            GROUND_TILE_ALT_COLOR,
            Vec3::new(0.0, 1.0, 0.0),
        ));
        assert!(engine.framebuffer().pixels().contains(&ground));
        assert!(engine.framebuffer().pixels().contains(&alternate_ground));
    }

    #[test]
    fn directional_lighting_shades_surfaces_by_normal() {
        let up = crate::scene::light_color((120, 120, 120), Vec3::new(0.0, 1.0, 0.0));
        let down = crate::scene::light_color((120, 120, 120), Vec3::new(0.0, -1.0, 0.0));

        assert!(up.0 > down.0);
        assert!(up.1 > down.1);
        assert!(up.2 > down.2);

        let sun_direction = Vec3::new(0.34, 0.33, 0.90);
        let sun_facing = crate::scene::light_color((120, 120, 120), sun_direction);
        let sun_away = crate::scene::light_color(
            (120, 120, 120),
            Vec3::new(-sun_direction.x, -sun_direction.y, -sun_direction.z),
        );
        assert!(sun_facing.0 > sun_away.0 * 2);
        assert!(sun_facing.1 > sun_away.1 * 2);
        assert!(sun_facing.2 > sun_away.2 * 2);
    }

    #[test]
    fn vehicle_is_rendered_in_first_person_while_roaming_or_driving() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);
        let player = new_player_body(Vec3::new(2.5, -0.1, 0.0));
        let vehicle = new_vehicle_body();

        let roaming = draw_scene(&mut engine, &player, &vehicle, 0.0, false, false);
        let roaming_geometry = engine.geometry_stats();
        let driving = draw_scene(&mut engine, &player, &vehicle, 0.0, false, true);
        let driving_geometry = engine.geometry_stats();

        let added_surfaces =
            roaming.texture_patches + roaming.road_segments + 5 + roaming.trees * 47;
        assert!(roaming_geometry.surfaces > roaming.ground_tiles + added_surfaces + 300);
        assert!(driving_geometry.surfaces > driving.ground_tiles + added_surfaces + 300);
        assert_eq!(roaming, driving);
    }

    #[test]
    fn car_is_visible_in_first_person_outside_and_inside_it() {
        let player = new_player_body(Vec3::new(2.5, -0.1, 0.0));
        let vehicle = new_vehicle_body();
        let mut roaming_engine = Engine::new(320, 240);
        roaming_engine.move_camera_3d_by(Vec3::new(0.0, 0.55, -2.0));
        roaming_engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));

        draw_scene(&mut roaming_engine, &player, &vehicle, 0.0, false, false);

        assert!(roaming_engine.geometry_stats().triangles > 5_000);

        let mut driving_engine = Engine::new(320, 240);
        driving_engine.move_camera_3d_by(Vec3::new(
            0.0,
            vehicle.position().y + VEHICLE_EYE_HEIGHT,
            0.0,
        ));
        driving_engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));

        draw_scene(&mut driving_engine, &player, &vehicle, 0.0, false, true);

        assert!(driving_engine.geometry_stats().triangles > 5_000);
    }

    #[test]
    fn vehicle_wheel_anchors_rotate_and_translate_with_the_car() {
        let position = Vec3::new(3.0, -0.35, 4.0);
        let front_left = vehicle_local_to_world(position, Vec3::new(-0.72, -0.42, 0.78), 0.0);
        let rotated_front_left = vehicle_local_to_world(
            position,
            Vec3::new(-0.72, -0.42, 0.78),
            std::f32::consts::FRAC_PI_2,
        );

        assert!((front_left.x - 2.28).abs() < 1e-6);
        assert!((front_left.y - -0.77).abs() < 1e-6);
        assert!((front_left.z - 4.78).abs() < 1e-6);
        assert!((rotated_front_left.x - 3.78).abs() < 1e-6);
        assert!((rotated_front_left.y - -0.77).abs() < 1e-6);
        assert!((rotated_front_left.z - 4.72).abs() < 1e-6);
    }

    #[test]
    fn crosshair_is_drawn_at_framebuffer_center() {
        let mut engine = Engine::new(64, 48);

        draw_crosshair(&mut engine);

        assert_eq!(
            engine.framebuffer().get_pixel(32, 24),
            Some(renderer::rgb_to_rgb332((80, 255, 160)))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(20, 24),
            Some(renderer::rgb_to_rgb332((240, 248, 255)))
        );
    }

    #[test]
    fn third_person_capsule_is_visible_only_while_roaming() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);
        let player = new_player_body(Vec3::new(2.5, -0.1, 0.0));
        let vehicle = new_vehicle_body();

        let roaming_third_person = draw_scene(&mut engine, &player, &vehicle, 0.0, true, false);
        let roaming_third_person_geometry = engine.geometry_stats();
        let driving_third_person = draw_scene(&mut engine, &player, &vehicle, 0.0, true, true);
        let driving_third_person_geometry = engine.geometry_stats();
        let roaming_first_person = draw_scene(&mut engine, &player, &vehicle, 0.0, false, false);
        let roaming_first_person_geometry = engine.geometry_stats();
        let driving_first_person = draw_scene(&mut engine, &player, &vehicle, 0.0, false, true);
        let driving_first_person_geometry = engine.geometry_stats();

        assert!(
            roaming_third_person_geometry.surfaces > driving_third_person_geometry.surfaces,
            "the roaming third-person view should include the player model and its shadow"
        );
        assert!(
            roaming_third_person_geometry.triangles > driving_third_person_geometry.triangles,
            "the roaming third-person view should submit the player model and shadow triangles"
        );
        assert_eq!(roaming_third_person, driving_third_person);
        assert_eq!(roaming_first_person, driving_first_person);
        assert!(
            roaming_first_person_geometry.surfaces > driving_first_person_geometry.surfaces,
            "first-person roaming should keep the player shadow when the model is hidden"
        );
        assert!(
            roaming_first_person_geometry.triangles > driving_first_person_geometry.triangles,
            "first-person roaming should submit the player shadow triangles"
        );
    }

    #[test]
    fn capsule_mesh_renders_with_player_dimensions() {
        let mut engine = Engine::new(64, 48);
        engine.move_camera_3d_by(Vec3::new(0.0, 0.0, -5.0));
        let center = Vec3::new(0.0, -0.1, 0.0);

        draw_capsule(&mut engine, center, 0.0, &[]);
        let stats = engine.geometry_stats();

        assert_eq!(stats.triangles, 385);
        assert_eq!(stats.surfaces, 209);
        assert!((PLAYER_HALF_HEIGHT - 0.9).abs() < f32::EPSILON);
        assert!((PLAYER_RADIUS - 0.3).abs() < f32::EPSILON);
        assert!(engine.framebuffer().pixels().iter().any(|pixel| {
            let (red, green, blue) = pixel.to_rgb888();
            red < green && green < blue
        }));
    }

    #[test]
    fn player_can_enter_nearby_vehicle_and_exit_beside_it() {
        let mut player = new_player_body(Vec3::new(2.5, -0.1, 0.0));
        let vehicle_body = new_vehicle_body();
        let mut vehicle = VehicleState::default();
        vehicle.speed = 4.0;
        let mut in_vehicle = false;

        assert!(toggle_vehicle(
            &mut in_vehicle,
            &mut player,
            &vehicle_body,
            &mut vehicle
        ));
        assert!(in_vehicle);
        assert!(toggle_vehicle(
            &mut in_vehicle,
            &mut player,
            &vehicle_body,
            &mut vehicle
        ));
        assert!(!in_vehicle);
        assert_eq!(vehicle.speed, 0.0);
        assert!((player.position().x - (0.9 + PLAYER_RADIUS + 0.15)).abs() < 1e-6);
        assert!((player.position().y - (-1.0 + PLAYER_HALF_HEIGHT)).abs() < 1e-6);
    }

    #[test]
    fn player_cannot_enter_vehicle_from_too_far_away() {
        let mut player = new_player_body(Vec3::new(10.0, -0.1, 0.0));
        let vehicle_body = new_vehicle_body();
        let mut vehicle = VehicleState::default();
        let mut in_vehicle = false;

        assert!(!toggle_vehicle(
            &mut in_vehicle,
            &mut player,
            &vehicle_body,
            &mut vehicle
        ));
        assert!(!in_vehicle);
    }

    #[test]
    fn vehicle_accelerates_steers_and_brakes() {
        let mut vehicle = VehicleState::default();
        let mut body = new_vehicle_body();
        let physics_world = PhysicsWorld::new(-1.0, -9.81);

        update_vehicle(
            &mut vehicle,
            &mut body,
            &physics_world,
            0.0,
            1.0,
            false,
            0.1,
        );
        assert!((vehicle.speed - 0.6).abs() < 1e-6);
        assert!(body.position().z > 0.0);

        update_vehicle(
            &mut vehicle,
            &mut body,
            &physics_world,
            1.0,
            0.0,
            false,
            0.1,
        );
        assert!(vehicle.heading > 0.0);

        update_vehicle(&mut vehicle, &mut body, &physics_world, 0.0, 0.0, true, 0.1);
        assert_eq!(vehicle.speed, 0.0);
    }

    #[test]
    fn vehicle_stops_at_the_scene_obstacle() {
        let mut vehicle = VehicleState::default();
        let mut body = new_vehicle_body();
        let mut physics_world = PhysicsWorld::new(-1.0, -9.81);
        physics_world.add_collision_box(CollisionBox::new(
            Vec3::new(-1.0, -1.0, 3.0),
            Vec3::new(1.0, 1.0, 5.0),
        ));

        for _ in 0..40 {
            update_vehicle(
                &mut vehicle,
                &mut body,
                &physics_world,
                0.0,
                1.0,
                false,
                0.1,
            );
        }

        assert!(body.position().z <= 1.8001);
        assert_eq!(vehicle.speed, 0.0);
    }

    #[test]
    fn camera_input_moves_and_rotates_in_3d() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);

        let movement = process_camera_input(
            &mut engine,
            true,
            false,
            false,
            true,
            false,
            true,
            true,
            false,
            false,
            true,
        );
        let expected_diagonal_speed = 3.0 / 2.0_f32.sqrt();
        assert!((movement.x + expected_diagonal_speed).abs() < 1e-6);
        assert_eq!(movement.y, 0.0);
        assert!((movement.z + expected_diagonal_speed).abs() < 1e-6);
        assert_eq!(engine.camera_3d_rotation(), Vec3::new(0.025, 0.025, 0.025));
    }

    #[test]
    fn forward_movement_follows_camera_yaw() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);
        engine.rotate_camera_3d_by(Vec3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0));

        let movement = process_camera_input(
            &mut engine,
            false,
            false,
            true,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
        );

        assert!((movement.x - 3.0).abs() < 1e-6);
        assert!(movement.y.abs() < 1e-6);
        assert!(movement.z.abs() < 1e-6);
    }

    #[test]
    fn moving_mouse_up_rotates_camera_upward() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);
        process_mouse_input(&mut engine, 0.0, -10.0, CAMERA_MOUSE_SENSITIVITY);

        assert!((engine.camera_3d_rotation().x + 0.025).abs() < 1e-6);
    }

    #[test]
    fn camera_look_can_rotate_above_the_horizon() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);
        engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));

        update_camera_look(&mut engine, true, (0.0, -160.0), CAMERA_MOUSE_SENSITIVITY);

        assert!(engine.camera_3d_rotation().x < 0.0);
    }

    #[test]
    fn relative_mouse_right_rotates_camera_right() {
        let mut engine = Engine::new(RESOLUTIONS[0].0, RESOLUTIONS[0].1);
        process_mouse_input(&mut engine, 10.0, 0.0, CAMERA_MOUSE_SENSITIVITY);

        assert!((engine.camera_3d_rotation().y - 0.025).abs() < 1e-6);
    }

    #[test]
    fn mouse_sensitivity_adjustment_is_bounded() {
        assert_eq!(
            adjust_mouse_sensitivity(CAMERA_MOUSE_SENSITIVITY, true, false),
            CAMERA_MOUSE_SENSITIVITY + 0.0005
        );
        assert_eq!(
            adjust_mouse_sensitivity(MAX_MOUSE_SENSITIVITY, true, false),
            MAX_MOUSE_SENSITIVITY
        );
        assert_eq!(
            adjust_mouse_sensitivity(MIN_MOUSE_SENSITIVITY, false, true),
            MIN_MOUSE_SENSITIVITY
        );
    }

    #[test]
    fn escape_releases_mouse_and_click_recaptures_it() {
        let mut mouse_captured = true;

        assert!(!process_mouse_capture_input(
            &mut mouse_captured,
            true,
            false
        ));
        assert!(!mouse_captured);
        assert!(process_mouse_capture_input(
            &mut mouse_captured,
            true,
            false
        ));
        assert!(!process_mouse_capture_input(
            &mut mouse_captured,
            false,
            true
        ));
        assert!(mouse_captured);
    }

    #[test]
    fn resolution_keys_select_the_corresponding_preset() {
        assert_eq!(RESOLUTIONS[0], (1080, 720));
        assert_eq!(resolution_index_for_keys(&[Scancode::Num1]), Some(0));
        assert_eq!(resolution_index_for_keys(&[Scancode::Num2]), Some(1));
        assert_eq!(resolution_index_for_keys(&[Scancode::Num3]), Some(2));
        assert_eq!(resolution_index_for_keys(&[Scancode::Escape]), None);
    }
}
