use crate::Engine;
use renderer::Vec3;

const PANEL_COLOR: (u32, u32, u32) = (8, 12, 16);
const TEXT_COLOR: (u32, u32, u32) = (240, 248, 255);
const FONT_SCALE: usize = 1;
const LINE_HEIGHT: i32 = 9;
const PANEL_MARGIN: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebugOverlay {
    enabled: bool,
}

impl DebugOverlay {
    pub const fn new() -> Self {
        Self { enabled: false }
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
    }

    pub fn draw(&self, engine: &mut Engine, engine_lines: &[String], demo_lines: &[String]) {
        if !self.enabled {
            return;
        }

        let geometry_stats = engine.geometry_stats();
        let mut engine_lines = engine_lines.to_vec();
        engine_lines.push(format!(
            "GEO TRI {} FACE {}",
            geometry_stats.triangles, geometry_stats.surfaces
        ));
        draw_panel(engine, &engine_lines, PANEL_MARGIN, false);
        draw_panel(engine, demo_lines, PANEL_MARGIN, true);
        draw_camera_gimbal(engine);
    }
}

impl Default for DebugOverlay {
    fn default() -> Self {
        Self::new()
    }
}

fn draw_panel(engine: &mut Engine, lines: &[String], margin: i32, right_aligned: bool) {
    if lines.is_empty() {
        return;
    }

    let panel_width =
        lines.iter().map(String::len).max().unwrap_or_default() as i32 * 6 * FONT_SCALE as i32 + 12;
    let left = if right_aligned {
        engine.framebuffer().width() as i32 - margin - panel_width
    } else {
        margin
    };
    let top = margin;
    let right = left + panel_width;
    let bottom = top + lines.len() as i32 * LINE_HEIGHT + 12;

    engine.draw_filled_triangle((left, top), (right, top), (right, bottom), PANEL_COLOR);
    engine.draw_filled_triangle((left, top), (right, bottom), (left, bottom), PANEL_COLOR);
    for (line_index, line) in lines.iter().enumerate() {
        draw_text(
            engine,
            left + 6,
            top + 6 + line_index as i32 * LINE_HEIGHT,
            line,
            TEXT_COLOR,
        );
    }
}

fn draw_camera_gimbal(engine: &mut Engine) {
    let width = engine.framebuffer().width() as i32;
    let height = engine.framebuffer().height() as i32;
    let origin = (width / 2, height / 2);
    let axes = [
        (Vec3::new(1.0, 0.0, 0.0), (255, 80, 80)),
        (Vec3::new(0.0, 1.0, 0.0), (80, 255, 128)),
        (Vec3::new(0.0, 0.0, 1.0), (80, 160, 255)),
    ];
    for (axis, color) in axes {
        let axis = engine.camera_3d_world_direction(axis);
        let end = (
            origin.0 + (axis.x * 22.0).round() as i32,
            origin.1 - (axis.y * 22.0).round() as i32,
        );
        draw_thick_line(engine, origin, end, color);
    }
}

fn draw_thick_line(
    engine: &mut Engine,
    start: (i32, i32),
    end: (i32, i32),
    color: (u32, u32, u32),
) {
    let dx = (end.0 - start.0) as f32;
    let dy = (end.1 - start.1) as f32;
    let length = (dx * dx + dy * dy).sqrt().max(1.0);
    let offset_x = -dy / length;
    let offset_y = dx / length;
    for offset in -1..=1 {
        let shift_x = (offset_x * offset as f32).round() as i32;
        let shift_y = (offset_y * offset as f32).round() as i32;
        engine.draw_line(
            (start.0 + shift_x, start.1 + shift_y),
            (end.0 + shift_x, end.1 + shift_y),
            color,
        );
    }
}

pub(crate) fn draw_text(engine: &mut Engine, x: i32, y: i32, text: &str, color: (u32, u32, u32)) {
    for (character_index, character) in text.chars().enumerate() {
        let glyph = glyph(character.to_ascii_uppercase());
        for (row, bits) in glyph.iter().enumerate() {
            for column in 0..5 {
                if bits & (1 << (4 - column)) == 0 {
                    continue;
                }

                let pixel_x = x + (character_index as i32 * 6 + column as i32) * FONT_SCALE as i32;
                let pixel_y = y + row as i32 * FONT_SCALE as i32;
                engine.draw_square((pixel_x, pixel_y), FONT_SCALE, color);
            }
        }
    }
}

fn glyph(character: char) -> [u8; 7] {
    match character {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01111, 0b10000, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110,
        ],
        '6' => [
            0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
        ],
        ':' => [
            0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000,
        ],
        '.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00110,
        ],
        ',' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00100, 0b01000,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        '[' => [
            0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110,
        ],
        ']' => [
            0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::{DebugOverlay, PANEL_COLOR, TEXT_COLOR};
    use crate::Engine;
    use renderer::{Rgb332, Vec3, rgb_to_rgb332};

    #[test]
    fn overlay_is_hidden_until_enabled_and_draws_the_panel() {
        let mut engine = Engine::new(320, 240);
        let mut overlay = DebugOverlay::new();
        let engine_lines = ["ENGINE".to_owned(), "FPS 60.0".to_owned()];
        let demo_lines = ["DEMO".to_owned(), "CAR FP".to_owned()];

        overlay.draw(&mut engine, &engine_lines, &demo_lines);
        assert!(
            engine
                .framebuffer()
                .pixels()
                .iter()
                .all(|pixel| *pixel == Rgb332::BLACK)
        );
        overlay.toggle();
        overlay.draw(&mut engine, &engine_lines, &demo_lines);

        assert_eq!(
            engine.framebuffer().get_pixel(9, 9),
            Some(rgb_to_rgb332(PANEL_COLOR))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(14, 14),
            Some(rgb_to_rgb332(TEXT_COLOR))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(15, 32),
            Some(rgb_to_rgb332(TEXT_COLOR))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(270, 14),
            Some(rgb_to_rgb332(TEXT_COLOR))
        );
    }

    #[test]
    fn overlay_draws_thick_unlabeled_gimbal_at_the_crosshair() {
        let mut engine = Engine::new(64, 48);
        let mut overlay = DebugOverlay::new();
        overlay.toggle();
        overlay.draw(&mut engine, &["ENGINE".to_owned()], &["DEMO".to_owned()]);

        assert_eq!(
            engine.framebuffer().get_pixel(42, 23),
            Some(rgb_to_rgb332((255, 80, 80)))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(42, 25),
            Some(rgb_to_rgb332((255, 80, 80)))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(32, 6),
            Some(rgb_to_rgb332((80, 255, 128)))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(32, 24),
            Some(rgb_to_rgb332((80, 160, 255)))
        );
        assert_ne!(
            engine.framebuffer().get_pixel(56, 23),
            Some(rgb_to_rgb332(TEXT_COLOR))
        );
        assert_eq!(engine.camera_3d_rotation(), Vec3::default());
    }

    #[test]
    fn camera_facing_global_axis_has_no_false_screen_direction() {
        let mut engine = Engine::new(64, 48);
        let mut overlay = DebugOverlay::new();
        overlay.toggle();

        overlay.draw(&mut engine, &["ENGINE".to_owned()], &["DEMO".to_owned()]);

        assert_ne!(
            engine.framebuffer().get_pixel(23, 31),
            Some(rgb_to_rgb332((80, 160, 255)))
        );
    }

    #[test]
    fn gimbal_tracks_global_axes_when_camera_rotates() {
        let mut engine = Engine::new(64, 48);
        engine.rotate_camera_3d_by(Vec3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0));
        let mut overlay = DebugOverlay::new();
        overlay.toggle();

        overlay.draw(&mut engine, &["ENGINE".to_owned()], &["DEMO".to_owned()]);

        assert_eq!(
            engine.framebuffer().get_pixel(20, 24),
            Some(rgb_to_rgb332((80, 160, 255)))
        );
    }
}
