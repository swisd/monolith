use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use engine::{DebugOverlay, Engine, NotificationCenter, PhysicsBody, PhysicsWorld};
use renderer::Vec3;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, Document, HtmlCanvasElement, KeyboardEvent, MouseEvent};

use crate::gameplay::{
    CAMERA_MOUSE_SENSITIVITY, GROUND_HEIGHT, InteractionResult, PLAYER_EYE_HEIGHT,
    PLAYER_HALF_HEIGHT, TrailCacheState, VEHICLE_EYE_HEIGHT, VehicleState,
    adjust_mouse_sensitivity, interact_with_world, new_physics_world, new_player_body,
    new_vehicle_body, process_camera_input, process_mouse_input, update_follow_camera,
    update_vehicle,
};
use crate::scene::{SCENE_BACKGROUND_COLOR, draw_crosshair, draw_scene_with_caches};
use crate::telemetry::build_debug_lines;

struct WebDemo {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    engine: Engine,
    physics_world: PhysicsWorld,
    player: PhysicsBody,
    vehicle_body: PhysicsBody,
    vehicle: VehicleState,
    in_vehicle: bool,
    trail_caches: TrailCacheState,
    third_person_view: bool,
    mouse_sensitivity: f32,
    mouse_captured: bool,
    debug_overlay: DebugOverlay,
    notifications: NotificationCenter,
    keys: HashSet<String>,
    just_pressed: HashSet<String>,
    mouse_delta: (f32, f32),
    previous_frame_ms: Option<f64>,
    display_pixels: Vec<u8>,
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("window is unavailable"))?;
    let document = window
        .document()
        .ok_or_else(|| JsValue::from_str("document is unavailable"))?;
    let canvas = document
        .get_element_by_id("screen")
        .ok_or_else(|| JsValue::from_str("canvas element #screen was not found"))?
        .dyn_into::<HtmlCanvasElement>()?;
    canvas.set_width(crate::RESOLUTIONS[1].0 as u32);
    canvas.set_height(crate::RESOLUTIONS[1].1 as u32);
    canvas.set_attribute("tabindex", "0")?;
    let context = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("2D canvas context is unavailable"))?
        .dyn_into::<CanvasRenderingContext2d>()?;
    context.set_image_smoothing_enabled(false);

    let (width, height) = crate::RESOLUTIONS[1];
    let mut engine = Engine::new(width, height);
    let physics_world = new_physics_world();
    let player = new_player_body(Vec3::new(2.5, GROUND_HEIGHT + PLAYER_HALF_HEIGHT, 0.0));
    let vehicle_body = new_vehicle_body();
    let mut notifications = NotificationCenter::new();
    notifications.info("WASD MOVE, SPACE JUMP, E INTERACT, C COLOR MODE");
    if let Some(error) = crate::scene::race_car_model_error() {
        notifications.error(format!("RACE CAR MODEL FAILED: {error}"));
    }
    engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));
    update_follow_camera(&mut engine, &player, true, PLAYER_EYE_HEIGHT);

    let state = Rc::new(RefCell::new(WebDemo {
        canvas: canvas.clone(),
        context,
        engine,
        physics_world,
        player,
        vehicle_body,
        vehicle: VehicleState::default(),
        in_vehicle: false,
        trail_caches: TrailCacheState::default(),
        third_person_view: true,
        mouse_sensitivity: CAMERA_MOUSE_SENSITIVITY,
        mouse_captured: false,
        debug_overlay: DebugOverlay::new(),
        notifications,
        keys: HashSet::new(),
        just_pressed: HashSet::new(),
        mouse_delta: (0.0, 0.0),
        previous_frame_ms: None,
        display_pixels: vec![0; width * height * 4],
    }));

    install_keyboard_handlers(&document, &state)?;
    install_mouse_handlers(&document, &canvas, &state)?;
    start_animation_loop(&window, state)?;
    Ok(())
}

fn install_keyboard_handlers(
    document: &Document,
    state: &Rc<RefCell<WebDemo>>,
) -> Result<(), JsValue> {
    let keydown_state = Rc::clone(state);
    let keydown = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
        if matches!(
            event.code().as_str(),
            "Space" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight"
        ) {
            event.prevent_default();
        }
        let mut demo = keydown_state.borrow_mut();
        let code = event.code();
        if !event.repeat() {
            demo.just_pressed.insert(code.clone());
        }
        demo.keys.insert(code);
    });
    document.add_event_listener_with_callback("keydown", keydown.as_ref().unchecked_ref())?;
    keydown.forget();

    let keyup_state = Rc::clone(state);
    let keyup = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
        keyup_state.borrow_mut().keys.remove(&event.code());
    });
    document.add_event_listener_with_callback("keyup", keyup.as_ref().unchecked_ref())?;
    keyup.forget();
    Ok(())
}

fn install_mouse_handlers(
    document: &Document,
    canvas: &HtmlCanvasElement,
    state: &Rc<RefCell<WebDemo>>,
) -> Result<(), JsValue> {
    let click_canvas = canvas.clone();
    let click = Closure::<dyn FnMut(MouseEvent)>::new(move |_event: MouseEvent| {
        click_canvas.request_pointer_lock();
    });
    canvas.add_event_listener_with_callback("click", click.as_ref().unchecked_ref())?;
    click.forget();

    let pointer_state = Rc::clone(state);
    let pointer_document = document.clone();
    let pointer_change =
        Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            let mut demo = pointer_state.borrow_mut();
            demo.mouse_captured = pointer_document.pointer_lock_element().is_some();
            demo.mouse_delta = (0.0, 0.0);
        });
    document.add_event_listener_with_callback(
        "pointerlockchange",
        pointer_change.as_ref().unchecked_ref(),
    )?;
    pointer_change.forget();

    let mouse_state = Rc::clone(state);
    let mouse_move = Closure::<dyn FnMut(MouseEvent)>::new(move |event: MouseEvent| {
        let mut demo = mouse_state.borrow_mut();
        if demo.mouse_captured {
            demo.mouse_delta.0 += event.movement_x() as f32;
            demo.mouse_delta.1 += event.movement_y() as f32;
        }
    });
    document.add_event_listener_with_callback("mousemove", mouse_move.as_ref().unchecked_ref())?;
    mouse_move.forget();
    Ok(())
}

fn start_animation_loop(
    window: &web_sys::Window,
    state: Rc<RefCell<WebDemo>>,
) -> Result<(), JsValue> {
    let callback = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let callback_for_frame = Rc::clone(&callback);
    *callback.borrow_mut() = Some(Closure::new(move |timestamp_ms| {
        render_frame(&mut state.borrow_mut(), timestamp_ms);
        if let Some(window) = web_sys::window()
            && let Some(callback) = callback_for_frame.borrow().as_ref()
        {
            let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
        }
    }));

    if let Some(callback) = callback.borrow().as_ref() {
        window.request_animation_frame(callback.as_ref().unchecked_ref())?;
    }
    Ok(())
}

fn render_frame(demo: &mut WebDemo, timestamp_ms: f64) {
    let frame_time_seconds = demo
        .previous_frame_ms
        .map(|previous| ((timestamp_ms - previous) / 1000.0).max(0.0) as f32)
        .unwrap_or(1.0 / 60.0);
    let delta_seconds = frame_time_seconds.min(0.1);
    demo.previous_frame_ms = Some(timestamp_ms);
    let just_pressed = std::mem::take(&mut demo.just_pressed);
    let keys = demo.keys.clone();
    let key = |code: &str| keys.contains(code);

    if just_pressed.contains("F3") {
        demo.debug_overlay.toggle();
        demo.notifications
            .debug(if demo.debug_overlay.is_enabled() {
                "DEBUG OVERLAY ENABLED"
            } else {
                "DEBUG OVERLAY DISABLED"
            });
    }
    if just_pressed.contains("KeyT") || just_pressed.contains("KeyG") {
        demo.mouse_sensitivity = adjust_mouse_sensitivity(
            demo.mouse_sensitivity,
            just_pressed.contains("KeyT"),
            just_pressed.contains("KeyG"),
        );
    }
    if let Some(index) = ["Digit1", "Digit2", "Digit3"]
        .iter()
        .position(|code| just_pressed.contains(*code))
    {
        let (width, height) = crate::RESOLUTIONS[index];
        demo.engine.resize(width, height);
        demo.canvas.set_width(width as u32);
        demo.canvas.set_height(height as u32);
        demo.display_pixels.resize(width * height * 4, 0);
    }

    let movement_velocity = process_camera_input(
        &mut demo.engine,
        !demo.in_vehicle && key("KeyA"),
        !demo.in_vehicle && key("KeyD"),
        !demo.in_vehicle && key("KeyW"),
        !demo.in_vehicle && key("KeyS"),
        key("ArrowLeft"),
        key("ArrowRight"),
        key("ArrowUp"),
        key("ArrowDown"),
        key("KeyQ"),
        false,
    );
    let mouse_delta = std::mem::replace(&mut demo.mouse_delta, (0.0, 0.0));
    if demo.mouse_captured {
        process_mouse_input(
            &mut demo.engine,
            mouse_delta.0,
            mouse_delta.1,
            demo.mouse_sensitivity,
        );
    }

    if just_pressed.contains("KeyV") {
        demo.third_person_view = !demo.third_person_view;
        demo.notifications.info(if demo.third_person_view {
            "THIRD-PERSON VIEW"
        } else {
            "FIRST-PERSON VIEW"
        });
    }
    if just_pressed.contains("KeyC") {
        let color_mode = demo.engine.color_mode().next();
        demo.engine.set_color_mode(color_mode);
        demo.notifications
            .info(format!("COLOR MODE: {}", color_mode.label()));
    }
    if just_pressed.contains("KeyE") {
        match interact_with_world(
            &mut demo.in_vehicle,
            &mut demo.player,
            &demo.vehicle_body,
            &mut demo.vehicle,
            &mut demo.trail_caches,
        ) {
            InteractionResult::EnteredVehicle => demo.notifications.info("ENTERED VEHICLE"),
            InteractionResult::ExitedVehicle => demo.notifications.info("LEFT VEHICLE"),
            InteractionResult::CollectedTrailCache { collected, total } => demo
                .notifications
                .info(format!("TRAIL CACHE FOUND {collected}/{total}")),
            InteractionResult::NothingNearby => demo
                .notifications
                .warning("NOTHING NEARBY TO INTERACT WITH"),
        }
    }
    if just_pressed.contains("KeyR") {
        demo.engine.reset_camera_3d();
        demo.engine.rotate_camera_3d_by(Vec3::new(0.3, 0.0, 0.0));
        demo.player = new_player_body(Vec3::new(2.5, GROUND_HEIGHT + PLAYER_HALF_HEIGHT, 0.0));
        demo.vehicle_body = new_vehicle_body();
        demo.vehicle = VehicleState::default();
        demo.in_vehicle = false;
        demo.trail_caches = TrailCacheState::default();
        demo.notifications.info("SCENE RESET");
    }
    demo.notifications.update(delta_seconds);

    let steering = (i32::from(key("KeyD")) - i32::from(key("KeyA"))) as f32;
    let throttle = (i32::from(key("KeyW")) - i32::from(key("KeyS"))) as f32;
    let brake_or_jump = key("Space");
    if demo.in_vehicle {
        let previous_heading = demo.vehicle.heading;
        update_vehicle(
            &mut demo.vehicle,
            &mut demo.vehicle_body,
            &demo.physics_world,
            steering,
            throttle,
            brake_or_jump,
            delta_seconds,
        );
        demo.engine.rotate_camera_3d_by(Vec3::new(
            0.0,
            demo.vehicle.heading - previous_heading,
            0.0,
        ));
    } else {
        demo.physics_world.step_body(
            &mut demo.player,
            movement_velocity,
            brake_or_jump,
            delta_seconds,
        );
    }
    let (followed_body, eye_height) = if demo.in_vehicle {
        (&demo.vehicle_body, VEHICLE_EYE_HEIGHT)
    } else {
        (&demo.player, PLAYER_EYE_HEIGHT)
    };
    update_follow_camera(
        &mut demo.engine,
        followed_body,
        demo.third_person_view,
        eye_height,
    );

    let scene_stats = draw_scene_with_caches(
        &mut demo.engine,
        &demo.player,
        &demo.vehicle_body,
        demo.vehicle.heading,
        demo.vehicle.pitch,
        demo.vehicle.roll,
        demo.third_person_view,
        demo.in_vehicle,
        &demo.trail_caches,
    );
    draw_crosshair(&mut demo.engine);
    if demo.debug_overlay.is_enabled() {
        let background = renderer::rgb_to_color(SCENE_BACKGROUND_COLOR, demo.engine.color_mode());
        let visible_pixels = demo
            .engine
            .framebuffer()
            .pixels()
            .iter()
            .filter(|pixel| **pixel != background)
            .count();
        let (engine_debug_lines, demo_debug_lines) = build_debug_lines(
            &demo.engine,
            1.0 / frame_time_seconds.max(f32::EPSILON),
            frame_time_seconds * 1000.0,
            if demo.in_vehicle {
                &demo.vehicle_body
            } else {
                &demo.player
            },
            &demo.vehicle_body,
            demo.vehicle.heading,
            demo.mouse_sensitivity,
            demo.vehicle.speed,
            demo.third_person_view,
            demo.in_vehicle,
            demo.mouse_captured,
            demo.physics_world.collision_boxes().len(),
            scene_stats,
            visible_pixels,
        );
        demo.debug_overlay
            .draw(&mut demo.engine, &engine_debug_lines, &demo_debug_lines);
    }
    demo.notifications.draw(&mut demo.engine);

    let width = demo.engine.framebuffer().width();
    for (index, pixel) in demo.engine.framebuffer().pixels().iter().enumerate() {
        let (red, green, blue) = pixel.to_rgb888();
        let display_index = index * 4;
        demo.display_pixels[display_index] = red;
        demo.display_pixels[display_index + 1] = green;
        demo.display_pixels[display_index + 2] = blue;
        demo.display_pixels[display_index + 3] = 255;
    }
    let image = match web_sys::ImageData::new_with_u8_clamped_array_and_sh(
        wasm_bindgen::Clamped(&demo.display_pixels),
        width as u32,
        demo.engine.framebuffer().height() as u32,
    ) {
        Ok(image) => image,
        Err(error) => {
            web_sys::console::error_1(&error);
            return;
        }
    };
    if let Err(error) = demo.context.put_image_data(&image, 0.0, 0.0) {
        web_sys::console::error_1(&error);
    }
}
