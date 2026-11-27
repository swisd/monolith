#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb332(u32);

impl Rgb332 {
    pub const BLACK: Self = Self(0);
    pub const WHITE: Self = Self(0xFFFFFF);

    pub const fn from_packed(value: u8) -> Self {
        let red = (value >> 5) & 0b111;
        let green = (value >> 2) & 0b111;
        let blue = value & 0b11;
        Self::from_rgb888((
            red as u32 * 255 / 7,
            green as u32 * 255 / 7,
            blue as u32 * 85,
        ))
    }

    pub const fn packed(self) -> u8 {
        let (red, green, blue) = self.to_rgb888();
        ((red >> 5) << 5) | ((green >> 5) << 2) | (blue >> 6)
    }

    pub const fn from_rgb888((red, green, blue): (u32, u32, u32)) -> Self {
        let red = if red > 255 { 255 } else { red };
        let green = if green > 255 { 255 } else { green };
        let blue = if blue > 255 { 255 } else { blue };
        Self((red << 16) | (green << 8) | blue)
    }

    pub const fn to_rgb888(self) -> (u8, u8, u8) {
        ((self.0 >> 16) as u8, (self.0 >> 8) as u8, self.0 as u8)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorMode {
    #[default]
    Rgb332,
    Rgb565,
    Rgb888,
}

impl ColorMode {
    pub const fn next(self) -> Self {
        match self {
            Self::Rgb332 => Self::Rgb565,
            Self::Rgb565 => Self::Rgb888,
            Self::Rgb888 => Self::Rgb332,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Rgb332 => "RGB332",
            Self::Rgb565 => "RGB565",
            Self::Rgb888 => "RGB888",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture {
    width: usize,
    height: usize,
    pixels: Vec<Rgb332>,
}

impl Texture {
    pub fn from_rgb8(width: usize, height: usize, pixels: &[u8]) -> Result<Self, &'static str> {
        let expected_length = width
            .checked_mul(height)
            .and_then(|pixel_count| pixel_count.checked_mul(3))
            .ok_or("texture dimensions are too large")?;
        if width == 0 || height == 0 || pixels.len() != expected_length {
            return Err("texture dimensions do not match the RGB data length");
        }

        let pixels = pixels
            .chunks_exact(3)
            .map(|pixel| {
                Rgb332::from_rgb888((
                    u32::from(pixel[0]),
                    u32::from(pixel[1]),
                    u32::from(pixel[2]),
                ))
            })
            .collect();
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub const fn width(&self) -> usize {
        self.width
    }

    pub const fn height(&self) -> usize {
        self.height
    }

    fn sample(&self, u: f64, v: f64) -> (u32, u32, u32) {
        let u = if (0.0..1.0).contains(&u) {
            u
        } else {
            u.rem_euclid(1.0)
        };
        let flipped_v = 1.0 - v;
        let flipped_v = if (0.0..1.0).contains(&flipped_v) {
            flipped_v
        } else {
            flipped_v.rem_euclid(1.0)
        };
        let x = (u * self.width as f64) as usize;
        let y = (flipped_v * self.height as f64) as usize;
        let x = x.min(self.width - 1);
        let y = y.min(self.height - 1);
        let (red, green, blue) = self.pixels[y * self.width + x].to_rgb888();
        (u32::from(red), u32::from(green), u32::from(blue))
    }
}

pub type ProjectedTexturedVertex = ((i32, i32), f32, (f32, f32));

pub const fn rgb_to_rgb332((red, green, blue): (u32, u32, u32)) -> Rgb332 {
    rgb_to_color((red, green, blue), ColorMode::Rgb332)
}

pub const fn rgb_to_color((red, green, blue): (u32, u32, u32), mode: ColorMode) -> Rgb332 {
    let red = if red > 255 { 255 } else { red } as u8;
    let green = if green > 255 { 255 } else { green } as u8;
    let blue = if blue > 255 { 255 } else { blue } as u8;

    match mode {
        ColorMode::Rgb332 => Rgb332::from_rgb888((
            (red >> 5) as u32 * 255 / 7,
            (green >> 5) as u32 * 255 / 7,
            (blue >> 6) as u32 * 85,
        )),
        ColorMode::Rgb565 => Rgb332::from_rgb888((
            (red >> 3) as u32 * 255 / 31,
            (green >> 2) as u32 * 255 / 63,
            (blue >> 3) as u32 * 255 / 31,
        )),
        ColorMode::Rgb888 => Rgb332::from_rgb888((red as u32, green as u32, blue as u32)),
    }
}

pub struct Framebuffer {
    width: usize,
    height: usize,
    pixels: Vec<Rgb332>,
    depth_buffer: Vec<f32>,
    color_mode: ColorMode,
}

impl Framebuffer {
    pub fn new(width: usize, height: usize) -> Self {
        let pixel_count = width
            .checked_mul(height)
            .expect("framebuffer dimensions are too large");

        Self {
            width,
            height,
            pixels: vec![Rgb332::BLACK; pixel_count],
            depth_buffer: vec![0.0; pixel_count],
            color_mode: ColorMode::default(),
        }
    }

    pub const fn color_mode(&self) -> ColorMode {
        self.color_mode
    }

    pub fn set_color_mode(&mut self, color_mode: ColorMode) {
        if self.color_mode == color_mode {
            return;
        }

        for pixel in &mut self.pixels {
            let (red, green, blue) = pixel.to_rgb888();
            *pixel = rgb_to_color(
                (u32::from(red), u32::from(green), u32::from(blue)),
                color_mode,
            );
        }
        self.color_mode = color_mode;
    }

    pub const fn width(&self) -> usize {
        self.width
    }

    pub const fn height(&self) -> usize {
        self.height
    }

    pub fn draw_pixel(&mut self, x: usize, y: usize, rgb: (u32, u32, u32)) -> bool {
        let Some(index) = self.pixel_index(x, y) else {
            return false;
        };

        self.pixels[index] = rgb_to_color(rgb, self.color_mode);
        true
    }

    pub fn draw_line(&mut self, start: (i32, i32), end: (i32, i32), rgb: (u32, u32, u32)) {
        let Some(((mut x0, mut y0), (x1, y1))) = clip_line(start, end, self.width, self.height)
        else {
            return;
        };

        let dx = (x1 - x0).abs();
        let step_x = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let step_y = if y0 < y1 { 1 } else { -1 };
        let mut error = dx + dy;
        let color = rgb_to_color(rgb, self.color_mode);

        loop {
            let index = y0 as usize * self.width + x0 as usize;
            self.pixels[index] = color;

            if x0 == x1 && y0 == y1 {
                break;
            }

            let doubled_error = 2 * error;
            if doubled_error >= dy {
                error += dy;
                x0 += step_x;
            }
            if doubled_error <= dx {
                error += dx;
                y0 += step_y;
            }
        }
    }

    pub fn draw_square(&mut self, top_left: (i32, i32), size: usize, rgb: (u32, u32, u32)) {
        self.draw_square_area(top_left, size, rgb);
    }

    pub fn draw_square_wireframe(
        &mut self,
        top_left: (i32, i32),
        size: usize,
        rgb: (u32, u32, u32),
    ) {
        if size == 0 {
            return;
        }

        let right = (i128::from(top_left.0) + size as i128 - 1)
            .clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
        let bottom = (i128::from(top_left.1) + size as i128 - 1)
            .clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
        let (left, top) = top_left;

        self.draw_line((left, top), (right, top), rgb);
        self.draw_line((right, top), (right, bottom), rgb);
        self.draw_line((right, bottom), (left, bottom), rgb);
        self.draw_line((left, bottom), (left, top), rgb);
    }

    pub fn draw_filled_triangle(
        &mut self,
        a: (i32, i32),
        b: (i32, i32),
        c: (i32, i32),
        rgb: (u32, u32, u32),
    ) {
        if self.width == 0 || self.height == 0 {
            return;
        }

        let area = edge(a, b, c);
        if area == 0 {
            return;
        }

        let max_screen_x = i32::try_from(self.width - 1).unwrap_or(i32::MAX);
        let max_screen_y = i32::try_from(self.height - 1).unwrap_or(i32::MAX);
        let min_x = a.0.min(b.0).min(c.0).max(0);
        let max_x = a.0.max(b.0).max(c.0).min(max_screen_x);
        let min_y = a.1.min(b.1).min(c.1).max(0);
        let max_y = a.1.max(b.1).max(c.1).min(max_screen_y);
        if min_x > max_x || min_y > max_y {
            return;
        }

        let edge_x_steps = [
            -(i128::from(c.1) - i128::from(b.1)),
            -(i128::from(a.1) - i128::from(c.1)),
            -(i128::from(b.1) - i128::from(a.1)),
        ];
        let edge_y_steps = [
            i128::from(c.0) - i128::from(b.0),
            i128::from(a.0) - i128::from(c.0),
            i128::from(b.0) - i128::from(a.0),
        ];
        let first_point = (min_x, min_y);
        let mut row_edges = [
            edge(b, c, first_point),
            edge(c, a, first_point),
            edge(a, b, first_point),
        ];
        let positive_area = area > 0;
        let color = rgb_to_color(rgb, self.color_mode);
        for y in min_y..=max_y {
            if let Some((start_x, end_x)) = triangle_span(
                row_edges,
                edge_x_steps,
                [true; 3],
                positive_area,
                min_x,
                max_x,
            ) {
                let mut index = y as usize * self.width + start_x as usize;
                for _ in start_x..=end_x {
                    self.pixels[index] = color;
                    index += 1;
                }
            }
            for (value, step) in row_edges.iter_mut().zip(edge_y_steps) {
                *value += step;
            }
        }
    }

    pub fn draw_filled_triangle_with_depth(
        &mut self,
        a: ((i32, i32), f32),
        b: ((i32, i32), f32),
        c: ((i32, i32), f32),
        rgb: (u32, u32, u32),
    ) {
        self.draw_filled_triangle_with_depth_impl(a, b, c, rgb, None);
    }

    pub fn draw_filled_triangle_with_depth_and_opacity(
        &mut self,
        a: ((i32, i32), f32),
        b: ((i32, i32), f32),
        c: ((i32, i32), f32),
        rgb: (u32, u32, u32),
        opacity: u8,
    ) {
        if opacity == 0 {
            return;
        }

        self.draw_filled_triangle_with_depth_impl(a, b, c, rgb, Some(opacity));
    }

    fn draw_filled_triangle_with_depth_impl(
        &mut self,
        a: ((i32, i32), f32),
        b: ((i32, i32), f32),
        c: ((i32, i32), f32),
        rgb: (u32, u32, u32),
        opacity: Option<u8>,
    ) {
        if self.width == 0 || self.height == 0 {
            return;
        }

        let area = edge(a.0, b.0, c.0);
        if area == 0
            || [a.1, b.1, c.1]
                .iter()
                .any(|depth| !depth.is_finite() || *depth <= 0.0)
        {
            return;
        }

        let max_screen_x = i32::try_from(self.width - 1).unwrap_or(i32::MAX);
        let max_screen_y = i32::try_from(self.height - 1).unwrap_or(i32::MAX);
        let min_x = a.0.0.min(b.0.0).min(c.0.0).max(0);
        let max_x = a.0.0.max(b.0.0).max(c.0.0).min(max_screen_x);
        let min_y = a.0.1.min(b.0.1).min(c.0.1).max(0);
        let max_y = a.0.1.max(b.0.1).max(c.0.1).min(max_screen_y);
        if min_x > max_x || min_y > max_y {
            return;
        }

        let signed_area = area as f64;
        let inverse_depths = [
            1.0 / f64::from(a.1),
            1.0 / f64::from(b.1),
            1.0 / f64::from(c.1),
        ];
        let inverse_area = 1.0 / signed_area;
        let edge_x_steps = [
            -(i128::from(c.0.1) - i128::from(b.0.1)),
            -(i128::from(a.0.1) - i128::from(c.0.1)),
            -(i128::from(b.0.1) - i128::from(a.0.1)),
        ];
        let edge_y_steps = [
            i128::from(c.0.0) - i128::from(b.0.0),
            i128::from(a.0.0) - i128::from(c.0.0),
            i128::from(b.0.0) - i128::from(a.0.0),
        ];
        let first_point = (min_x, min_y);
        let first_edges = [
            edge(b.0, c.0, first_point),
            edge(c.0, a.0, first_point),
            edge(a.0, b.0, first_point),
        ];
        let inverse_depth_x_step = edge_x_steps
            .iter()
            .zip(inverse_depths)
            .map(|(step, depth)| *step as f64 * depth)
            .sum::<f64>()
            * inverse_area;
        let inverse_depth_y_step = edge_y_steps
            .iter()
            .zip(inverse_depths)
            .map(|(step, depth)| *step as f64 * depth)
            .sum::<f64>()
            * inverse_area;
        let mut row_edges = first_edges;
        let mut row_inverse_depth = first_edges
            .iter()
            .zip(inverse_depths)
            .map(|(weight, depth)| *weight as f64 * depth)
            .sum::<f64>()
            * inverse_area;
        let positive_area = area > 0;
        let inclusive_edges = if opacity.is_some() {
            [
                is_top_left_edge(b.0, c.0, positive_area),
                is_top_left_edge(c.0, a.0, positive_area),
                is_top_left_edge(a.0, b.0, positive_area),
            ]
        } else {
            [true; 3]
        };
        let color = rgb_to_color(rgb, self.color_mode);
        for y in min_y..=max_y {
            if let Some((start_x, end_x)) = triangle_span(
                row_edges,
                edge_x_steps,
                inclusive_edges,
                positive_area,
                min_x,
                max_x,
            ) {
                let x_offset = f64::from(start_x - min_x);
                let mut inverse_depth = row_inverse_depth + inverse_depth_x_step * x_offset;
                let mut index = y as usize * self.width + start_x as usize;
                for _ in start_x..=end_x {
                    if inverse_depth.is_finite() && inverse_depth > 0.0 {
                        let depth = inverse_depth as f32;
                        let depth_test_value = if opacity.is_some() {
                            depth + depth * 0.001
                        } else {
                            depth
                        };
                        if depth_test_value > self.depth_buffer[index] {
                            if let Some(opacity) = opacity {
                                let (background_red, background_green, background_blue) =
                                    self.pixels[index].to_rgb888();
                                let opacity = u32::from(opacity);
                                let transparency = 255 - opacity;
                                let blend = |foreground: u32, background: u8| {
                                    (foreground.min(255) * opacity
                                        + u32::from(background) * transparency
                                        + 127)
                                        / 255
                                };
                                self.pixels[index] = rgb_to_color(
                                    (
                                        blend(rgb.0, background_red),
                                        blend(rgb.1, background_green),
                                        blend(rgb.2, background_blue),
                                    ),
                                    self.color_mode,
                                );
                            } else {
                                self.depth_buffer[index] = depth;
                                self.pixels[index] = color;
                            }
                        }
                    }
                    inverse_depth += inverse_depth_x_step;
                    index += 1;
                }
            }
            for (weight, step) in row_edges.iter_mut().zip(edge_y_steps) {
                *weight += step;
            }
            row_inverse_depth += inverse_depth_y_step;
        }
    }

    pub fn draw_textured_triangle_with_depth(
        &mut self,
        a: ProjectedTexturedVertex,
        b: ProjectedTexturedVertex,
        c: ProjectedTexturedVertex,
        texture: &Texture,
        tint: (u32, u32, u32),
    ) {
        if self.width == 0 || self.height == 0 {
            return;
        }

        let area = edge(a.0, b.0, c.0);
        if area == 0
            || [a.1, b.1, c.1]
                .iter()
                .any(|depth| !depth.is_finite() || *depth <= 0.0)
        {
            return;
        }

        let max_screen_x = i32::try_from(self.width - 1).unwrap_or(i32::MAX);
        let max_screen_y = i32::try_from(self.height - 1).unwrap_or(i32::MAX);
        let min_x = a.0.0.min(b.0.0).min(c.0.0).max(0);
        let max_x = a.0.0.max(b.0.0).max(c.0.0).min(max_screen_x);
        let min_y = a.0.1.min(b.0.1).min(c.0.1).max(0);
        let max_y = a.0.1.max(b.0.1).max(c.0.1).min(max_screen_y);
        if min_x > max_x || min_y > max_y {
            return;
        }

        let inverse_area = 1.0 / area as f64;
        let inverse_depths = [
            1.0 / f64::from(a.1),
            1.0 / f64::from(b.1),
            1.0 / f64::from(c.1),
        ];
        let edge_x_steps = [
            -(i128::from(c.0.1) - i128::from(b.0.1)),
            -(i128::from(a.0.1) - i128::from(c.0.1)),
            -(i128::from(b.0.1) - i128::from(a.0.1)),
        ];
        let edge_y_steps = [
            i128::from(c.0.0) - i128::from(b.0.0),
            i128::from(a.0.0) - i128::from(c.0.0),
            i128::from(b.0.0) - i128::from(a.0.0),
        ];
        let first_edges = [
            edge(b.0, c.0, (min_x, min_y)),
            edge(c.0, a.0, (min_x, min_y)),
            edge(a.0, b.0, (min_x, min_y)),
        ];
        let uv_over_depth = [
            (
                f64::from(a.2.0) * inverse_depths[0],
                f64::from(a.2.1) * inverse_depths[0],
            ),
            (
                f64::from(b.2.0) * inverse_depths[1],
                f64::from(b.2.1) * inverse_depths[1],
            ),
            (
                f64::from(c.2.0) * inverse_depths[2],
                f64::from(c.2.1) * inverse_depths[2],
            ),
        ];
        let interpolate = |weights: [i128; 3], values: [f64; 3]| {
            (weights[0] as f64 * values[0]
                + weights[1] as f64 * values[1]
                + weights[2] as f64 * values[2])
                * inverse_area
        };
        let inverse_depth_x_step = interpolate(edge_x_steps, inverse_depths);
        let inverse_depth_y_step = interpolate(edge_y_steps, inverse_depths);
        let u_x_step = interpolate(
            edge_x_steps,
            [uv_over_depth[0].0, uv_over_depth[1].0, uv_over_depth[2].0],
        );
        let u_y_step = interpolate(
            edge_y_steps,
            [uv_over_depth[0].0, uv_over_depth[1].0, uv_over_depth[2].0],
        );
        let v_x_step = interpolate(
            edge_x_steps,
            [uv_over_depth[0].1, uv_over_depth[1].1, uv_over_depth[2].1],
        );
        let v_y_step = interpolate(
            edge_y_steps,
            [uv_over_depth[0].1, uv_over_depth[1].1, uv_over_depth[2].1],
        );
        let mut row_edges = first_edges;
        let mut row_inverse_depth = interpolate(first_edges, inverse_depths);
        let mut row_u_over_depth = interpolate(
            first_edges,
            [uv_over_depth[0].0, uv_over_depth[1].0, uv_over_depth[2].0],
        );
        let mut row_v_over_depth = interpolate(
            first_edges,
            [uv_over_depth[0].1, uv_over_depth[1].1, uv_over_depth[2].1],
        );
        let positive_area = area > 0;
        let tint = (tint.0.min(255), tint.1.min(255), tint.2.min(255));
        for y in min_y..=max_y {
            if let Some((start_x, end_x)) = triangle_span(
                row_edges,
                edge_x_steps,
                [true; 3],
                positive_area,
                min_x,
                max_x,
            ) {
                let x_offset = f64::from(start_x - min_x);
                let mut inverse_depth = row_inverse_depth + inverse_depth_x_step * x_offset;
                let mut u_over_depth = row_u_over_depth + u_x_step * x_offset;
                let mut v_over_depth = row_v_over_depth + v_x_step * x_offset;
                let mut index = y as usize * self.width + start_x as usize;
                for _ in start_x..=end_x {
                    if inverse_depth.is_finite() && inverse_depth > 0.0 {
                        let depth = inverse_depth as f32;
                        if depth > self.depth_buffer[index] {
                            let sampled = texture
                                .sample(u_over_depth / inverse_depth, v_over_depth / inverse_depth);
                            self.pixels[index] = rgb_to_color(
                                (
                                    sampled.0 * tint.0 / 255,
                                    sampled.1 * tint.1 / 255,
                                    sampled.2 * tint.2 / 255,
                                ),
                                self.color_mode,
                            );
                            self.depth_buffer[index] = depth;
                        }
                    }
                    inverse_depth += inverse_depth_x_step;
                    u_over_depth += u_x_step;
                    v_over_depth += v_x_step;
                    index += 1;
                }
            }
            for (weight, step) in row_edges.iter_mut().zip(edge_y_steps) {
                *weight += step;
            }
            row_inverse_depth += inverse_depth_y_step;
            row_u_over_depth += u_y_step;
            row_v_over_depth += v_y_step;
        }
    }

    pub fn draw_triangle_wireframe(
        &mut self,
        a: (i32, i32),
        b: (i32, i32),
        c: (i32, i32),
        rgb: (u32, u32, u32),
    ) {
        self.draw_line(a, b, rgb);
        self.draw_line(b, c, rgb);
        self.draw_line(c, a, rgb);
    }

    fn draw_square_area(&mut self, top_left: (i32, i32), size: usize, rgb: (u32, u32, u32)) {
        if size == 0 || self.width == 0 || self.height == 0 {
            return;
        }

        let left = i128::from(top_left.0).max(0).min(self.width as i128) as usize;
        let top = i128::from(top_left.1).max(0).min(self.height as i128) as usize;
        let right = (i128::from(top_left.0) + size as i128)
            .max(0)
            .min(self.width as i128) as usize;
        let bottom = (i128::from(top_left.1) + size as i128)
            .max(0)
            .min(self.height as i128) as usize;
        let color = rgb_to_color(rgb, self.color_mode);

        for y in top..bottom {
            let row_start = y * self.width;
            self.pixels[row_start + left..row_start + right].fill(color);
        }
    }

    pub fn clear(&mut self, rgb: (u32, u32, u32)) {
        self.pixels.fill(rgb_to_color(rgb, self.color_mode));
        self.depth_buffer.fill(0.0);
    }

    pub fn fill_screen_row(&mut self, y: usize, rgb: (u32, u32, u32)) {
        if y >= self.height {
            return;
        }

        let row_start = y * self.width;
        self.pixels[row_start..row_start + self.width].fill(rgb_to_color(rgb, self.color_mode));
    }

    pub fn get_pixel(&self, x: usize, y: usize) -> Option<Rgb332> {
        self.pixel_index(x, y).map(|index| self.pixels[index])
    }

    pub fn pixels(&self) -> &[Rgb332] {
        &self.pixels
    }

    fn pixel_index(&self, x: usize, y: usize) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }

        Some(y * self.width + x)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Camera2D {
    position: (i32, i32),
}

impl Camera2D {
    pub const fn new() -> Self {
        Self { position: (0, 0) }
    }

    pub const fn position(&self) -> (i32, i32) {
        self.position
    }

    pub fn move_by(&mut self, dx: i32, dy: i32) {
        self.position.0 = self.position.0.saturating_add(dx);
        self.position.1 = self.position.1.saturating_add(dy);
    }

    pub fn world_to_screen(&self, world_position: (i32, i32)) -> (i32, i32) {
        (
            world_position.0.saturating_sub(self.position.0),
            world_position.1.saturating_sub(self.position.1),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera3D {
    position: Vec3,
    rotation: Vec3,
    rotation_sin_cos: [(f32, f32); 3],
    field_of_view_radians: f32,
    near_plane: f32,
}

#[derive(Clone, Copy, Default)]
struct CameraTexturedVertex {
    position: Vec3,
    uv: (f32, f32),
}

impl Camera3D {
    pub const fn new() -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, 0.0),
            rotation: Vec3::new(0.0, 0.0, 0.0),
            rotation_sin_cos: [(0.0, 1.0); 3],
            field_of_view_radians: 1.2217305,
            near_plane: 0.1,
        }
    }

    pub const fn position(&self) -> Vec3 {
        self.position
    }

    pub const fn rotation(&self) -> Vec3 {
        self.rotation
    }

    pub fn world_direction_to_camera(&self, world_direction: Vec3) -> Vec3 {
        let mut x = world_direction.x;
        let mut y = world_direction.y;
        let mut z = world_direction.z;

        let (sin, cos) = self.rotation_sin_cos[0];
        (x, y) = (x * cos - y * sin, x * sin + y * cos);

        let (sin, cos) = self.rotation_sin_cos[1];
        (x, z) = (x * cos + z * sin, -x * sin + z * cos);

        let (sin, cos) = self.rotation_sin_cos[2];
        (y, z) = (y * cos - z * sin, y * sin + z * cos);

        Vec3::new(x, y, z)
    }

    pub fn move_by(&mut self, movement: Vec3) {
        self.position.x += movement.x;
        self.position.y += movement.y;
        self.position.z += movement.z;
    }

    pub fn rotate_by(&mut self, rotation: Vec3) {
        self.rotation.x = (self.rotation.x + rotation.x)
            .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
        self.rotation.y += rotation.y;
        self.rotation.z += rotation.z;
        self.rotation_sin_cos = [
            (-self.rotation.z).sin_cos(),
            (-self.rotation.y).sin_cos(),
            (-self.rotation.x).sin_cos(),
        ];
    }

    pub fn focal_length(&self, height: usize) -> f32 {
        (height as f32 * 0.5) / (self.field_of_view_radians * 0.5).tan()
    }

    pub fn horizon_y(&self, height: usize) -> f32 {
        height as f32 * 0.5 - self.focal_length(height) * self.rotation.x.tan()
    }

    pub fn project(&self, world_position: Vec3, width: usize, height: usize) -> Option<(i32, i32)> {
        self.project_with_depth(world_position, width, height)
            .map(|(screen_position, _)| screen_position)
    }

    pub fn project_with_depth(
        &self,
        world_position: Vec3,
        width: usize,
        height: usize,
    ) -> Option<((i32, i32), f32)> {
        if width == 0 || height == 0 {
            return None;
        }

        self.project_camera_position(self.world_to_camera(world_position), width, height)
    }

    pub fn project_clipped_triangle_with_depth(
        &self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        width: usize,
        height: usize,
    ) -> [Option<[((i32, i32), f32); 3]>; 2] {
        if width == 0 || height == 0 {
            return [None, None];
        }

        let camera_vertices = [
            self.world_to_camera(a),
            self.world_to_camera(b),
            self.world_to_camera(c),
        ];
        let mut clipped_vertices = [Vec3::default(); 4];
        let mut clipped_count = 0;

        for index in 0..camera_vertices.len() {
            let current = camera_vertices[index];
            let next = camera_vertices[(index + 1) % camera_vertices.len()];
            let current_inside = current.z >= self.near_plane;
            let next_inside = next.z >= self.near_plane;

            if current_inside != next_inside {
                let interpolation = (self.near_plane - current.z) / (next.z - current.z);
                clipped_vertices[clipped_count] = Vec3::new(
                    current.x + (next.x - current.x) * interpolation,
                    current.y + (next.y - current.y) * interpolation,
                    self.near_plane,
                );
                clipped_count += 1;
            }
            if next_inside {
                clipped_vertices[clipped_count] = next;
                clipped_count += 1;
            }
        }

        if clipped_count < 3 {
            return [None, None];
        }

        let mut projected_vertices = [None; 4];
        for index in 0..clipped_count {
            let Some(projected) =
                self.project_camera_position(clipped_vertices[index], width, height)
            else {
                return [None, None];
            };
            projected_vertices[index] = Some(projected);
        }

        let mut triangles = [None, None];
        for index in 1..clipped_count - 1 {
            triangles[index - 1] = Some([
                projected_vertices[0].unwrap(),
                projected_vertices[index].unwrap(),
                projected_vertices[index + 1].unwrap(),
            ]);
        }
        triangles
    }

    pub fn project_clipped_triangle_with_depth_and_uv(
        &self,
        positions: [Vec3; 3],
        uvs: [(f32, f32); 3],
        width: usize,
        height: usize,
    ) -> [Option<[ProjectedTexturedVertex; 3]>; 2] {
        if width == 0 || height == 0 {
            return [None, None];
        }

        let camera_vertices: [CameraTexturedVertex; 3] =
            std::array::from_fn(|index| CameraTexturedVertex {
                position: self.world_to_camera(positions[index]),
                uv: uvs[index],
            });
        let mut clipped_vertices = [CameraTexturedVertex::default(); 4];
        let mut clipped_count = 0;
        for index in 0..camera_vertices.len() {
            let current = camera_vertices[index];
            let next = camera_vertices[(index + 1) % camera_vertices.len()];
            let current_inside = current.position.z >= self.near_plane;
            let next_inside = next.position.z >= self.near_plane;

            if current_inside != next_inside {
                let interpolation =
                    (self.near_plane - current.position.z) / (next.position.z - current.position.z);
                clipped_vertices[clipped_count] = CameraTexturedVertex {
                    position: Vec3::new(
                        current.position.x + (next.position.x - current.position.x) * interpolation,
                        current.position.y + (next.position.y - current.position.y) * interpolation,
                        self.near_plane,
                    ),
                    uv: (
                        current.uv.0 + (next.uv.0 - current.uv.0) * interpolation,
                        current.uv.1 + (next.uv.1 - current.uv.1) * interpolation,
                    ),
                };
                clipped_count += 1;
            }
            if next_inside {
                clipped_vertices[clipped_count] = next;
                clipped_count += 1;
            }
        }

        if clipped_count < 3 {
            return [None, None];
        }

        let mut projected_vertices = [None; 4];
        for index in 0..clipped_count {
            let vertex = clipped_vertices[index];
            let Some((screen_position, depth)) =
                self.project_camera_position(vertex.position, width, height)
            else {
                return [None, None];
            };
            projected_vertices[index] = Some((screen_position, depth, vertex.uv));
        }

        let mut triangles = [None, None];
        for index in 1..clipped_count - 1 {
            triangles[index - 1] = Some([
                projected_vertices[0].unwrap(),
                projected_vertices[index].unwrap(),
                projected_vertices[index + 1].unwrap(),
            ]);
        }
        triangles
    }

    fn project_camera_position(
        &self,
        camera_position: Vec3,
        width: usize,
        height: usize,
    ) -> Option<((i32, i32), f32)> {
        let Vec3 { x, y, z } = camera_position;

        if z < self.near_plane || !z.is_finite() {
            return None;
        }

        let focal_length = self.focal_length(height);
        let screen_x = width as f32 * 0.5 + x * focal_length / z;
        let screen_y = height as f32 * 0.5 - y * focal_length / z;
        if !screen_x.is_finite() || !screen_y.is_finite() {
            return None;
        }

        Some(((screen_x as i32, screen_y as i32), z))
    }

    pub fn is_front_facing(&self, a: Vec3, b: Vec3, c: Vec3) -> bool {
        let a = self.world_to_camera(a);
        let b = self.world_to_camera(b);
        let c = self.world_to_camera(c);
        let ab = Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z);
        let ac = Vec3::new(c.x - a.x, c.y - a.y, c.z - a.z);
        let normal = Vec3::new(
            ab.y * ac.z - ab.z * ac.y,
            ab.z * ac.x - ab.x * ac.z,
            ab.x * ac.y - ab.y * ac.x,
        );
        let facing = -(normal.x * a.x + normal.y * a.y + normal.z * a.z);
        facing.is_finite() && facing > 0.0
    }

    fn world_to_camera(&self, world_position: Vec3) -> Vec3 {
        self.world_direction_to_camera(Vec3::new(
            world_position.x - self.position.x,
            world_position.y - self.position.y,
            world_position.z - self.position.z,
        ))
    }
}

impl Default for Camera3D {
    fn default() -> Self {
        Self::new()
    }
}

fn clip_line(
    start: (i32, i32),
    end: (i32, i32),
    width: usize,
    height: usize,
) -> Option<((i64, i64), (i64, i64))> {
    if width == 0 || height == 0 {
        return None;
    }

    let right = i64::try_from(width - 1).unwrap_or(i64::MAX);
    let bottom = i64::try_from(height - 1).unwrap_or(i64::MAX);
    let (mut x0, mut y0) = (i64::from(start.0), i64::from(start.1));
    let (mut x1, mut y1) = (i64::from(end.0), i64::from(end.1));

    loop {
        let code0 = out_code(x0, y0, right, bottom);
        let code1 = out_code(x1, y1, right, bottom);
        if code0 | code1 == 0 {
            return Some(((x0, y0), (x1, y1)));
        }
        if code0 & code1 != 0 {
            return None;
        }

        let code = if code0 != 0 { code0 } else { code1 };
        let (x, y) = if code & 8 != 0 {
            let y = bottom;
            let x = x0 + (i128::from(x1 - x0) * i128::from(y - y0) / i128::from(y1 - y0)) as i64;
            (x, y)
        } else if code & 4 != 0 {
            let y = 0;
            let x = x0 + (i128::from(x1 - x0) * i128::from(y - y0) / i128::from(y1 - y0)) as i64;
            (x, y)
        } else if code & 2 != 0 {
            let x = right;
            let y = y0 + (i128::from(y1 - y0) * i128::from(x - x0) / i128::from(x1 - x0)) as i64;
            (x, y)
        } else {
            let x = 0;
            let y = y0 + (i128::from(y1 - y0) * i128::from(x - x0) / i128::from(x1 - x0)) as i64;
            (x, y)
        };

        if code == code0 {
            x0 = x;
            y0 = y;
        } else {
            x1 = x;
            y1 = y;
        }
    }
}

fn out_code(x: i64, y: i64, right: i64, bottom: i64) -> u8 {
    let mut code = 0;
    if x < 0 {
        code |= 1;
    } else if x > right {
        code |= 2;
    }
    if y < 0 {
        code |= 4;
    } else if y > bottom {
        code |= 8;
    }
    code
}

fn edge(a: (i32, i32), b: (i32, i32), point: (i32, i32)) -> i128 {
    (i128::from(b.0) - i128::from(a.0)) * (i128::from(point.1) - i128::from(a.1))
        - (i128::from(b.1) - i128::from(a.1)) * (i128::from(point.0) - i128::from(a.0))
}

fn is_top_left_edge(a: (i32, i32), b: (i32, i32), positive_area: bool) -> bool {
    let (start, end) = if positive_area { (a, b) } else { (b, a) };
    let delta_x = i64::from(end.0) - i64::from(start.0);
    let delta_y = i64::from(end.1) - i64::from(start.1);
    delta_y < 0 || (delta_y == 0 && delta_x > 0)
}

fn triangle_span(
    row_edges: [i128; 3],
    edge_x_steps: [i128; 3],
    inclusive_edges: [bool; 3],
    positive_area: bool,
    min_x: i32,
    max_x: i32,
) -> Option<(i32, i32)> {
    let mut min_offset = 0_i128;
    let mut max_offset = i128::from(max_x) - i128::from(min_x);
    for ((weight, step), inclusive) in row_edges.into_iter().zip(edge_x_steps).zip(inclusive_edges)
    {
        let (weight, step) = if positive_area {
            (weight, step)
        } else {
            (-weight, -step)
        };
        if step > 0 {
            let numerator = -weight;
            let quotient = numerator.div_euclid(step);
            let offset = if inclusive {
                quotient + i128::from(numerator.rem_euclid(step) != 0)
            } else {
                quotient + 1
            };
            min_offset = min_offset.max(offset);
        } else if step < 0 {
            let divisor = -step;
            let quotient = weight.div_euclid(divisor);
            let offset = quotient - i128::from(!inclusive && weight.rem_euclid(divisor) == 0);
            max_offset = max_offset.min(offset);
        } else if weight < 0 || (!inclusive && weight == 0) {
            return None;
        }

        if min_offset > max_offset {
            return None;
        }
    }

    Some((
        (i128::from(min_x) + min_offset) as i32,
        (i128::from(min_x) + max_offset) as i32,
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        Camera2D, Camera3D, ColorMode, Framebuffer, Rgb332, Texture, Vec3, rgb_to_color,
        rgb_to_rgb332,
    };

    #[test]
    fn rgb_conversion_packs_channels_into_rgb332() {
        assert_eq!(rgb_to_rgb332((255, 0, 0)).packed(), 0b111_000_00);
        assert_eq!(rgb_to_rgb332((0, 255, 0)).packed(), 0b000_111_00);
        assert_eq!(rgb_to_rgb332((0, 0, 255)).packed(), 0b000_000_11);
        assert_eq!(rgb_to_rgb332((255, 255, 255)), Rgb332::WHITE);
        assert_eq!(rgb_to_rgb332((0, 0, 0)), Rgb332::BLACK);
    }

    #[test]
    fn rgb_conversion_clamps_channels_above_255() {
        assert_eq!(rgb_to_rgb332((u32::MAX, 300, 256)), Rgb332::WHITE);
    }

    #[test]
    fn rgb332_expands_to_rgb888_for_display() {
        assert_eq!(Rgb332::BLACK.to_rgb888(), (0, 0, 0));
        assert_eq!(Rgb332::WHITE.to_rgb888(), (255, 255, 255));
        assert_eq!(rgb_to_rgb332((255, 0, 0)).to_rgb888(), (255, 0, 0));
    }

    #[test]
    fn color_modes_quantize_channels_at_the_selected_depth() {
        let rgb = (123, 177, 231);

        assert_eq!(
            rgb_to_color(rgb, ColorMode::Rgb332).to_rgb888(),
            (109, 182, 255)
        );
        assert_eq!(
            rgb_to_color(rgb, ColorMode::Rgb565).to_rgb888(),
            (123, 178, 230)
        );
        assert_eq!(
            rgb_to_color(rgb, ColorMode::Rgb888).to_rgb888(),
            (123, 177, 231)
        );
        assert_eq!(ColorMode::Rgb332.next(), ColorMode::Rgb565);
        assert_eq!(ColorMode::Rgb565.next(), ColorMode::Rgb888);
        assert_eq!(ColorMode::Rgb888.next(), ColorMode::Rgb332);
    }

    #[test]
    fn framebuffer_draws_and_reads_rgb_pixels() {
        let mut framebuffer = Framebuffer::new(2, 2);

        assert_eq!(framebuffer.color_mode(), ColorMode::Rgb332);
        assert!(framebuffer.draw_pixel(1, 0, (255, 0, 0)));
        assert_eq!(
            framebuffer.get_pixel(1, 0),
            Some(rgb_to_rgb332((255, 0, 0)))
        );
        assert_eq!(framebuffer.get_pixel(0, 0), Some(Rgb332::BLACK));
        assert_eq!(framebuffer.pixels().len(), 4);
        assert_eq!((framebuffer.width(), framebuffer.height()), (2, 2));
        framebuffer.set_color_mode(ColorMode::Rgb565);
        assert!(framebuffer.draw_pixel(0, 1, (123, 177, 231)));

        assert_eq!(framebuffer.color_mode(), ColorMode::Rgb565);
        assert_eq!(
            framebuffer.get_pixel(0, 1).unwrap().to_rgb888(),
            (123, 178, 230)
        );
    }

    #[test]
    fn framebuffer_rejects_out_of_bounds_pixels() {
        let mut framebuffer = Framebuffer::new(2, 2);

        assert!(!framebuffer.draw_pixel(2, 0, (255, 255, 255)));
        assert!(!framebuffer.draw_pixel(0, 2, (255, 255, 255)));
        assert_eq!(framebuffer.get_pixel(2, 0), None);
    }

    #[test]
    fn framebuffer_clear_fills_all_pixels() {
        let mut framebuffer = Framebuffer::new(2, 2);
        let color = rgb_to_rgb332((24, 132, 250));

        framebuffer.clear((24, 132, 250));

        assert!(framebuffer.pixels().iter().all(|pixel| *pixel == color));
    }

    #[test]
    fn line_draws_clipped_segments() {
        let mut framebuffer = Framebuffer::new(4, 3);

        framebuffer.draw_line((-2, 1), (5, 1), (255, 0, 0));

        for x in 0..4 {
            assert_eq!(
                framebuffer.get_pixel(x, 1),
                Some(rgb_to_rgb332((255, 0, 0)))
            );
        }
        assert_eq!(framebuffer.get_pixel(0, 0), Some(Rgb332::BLACK));
    }

    #[test]
    fn square_can_be_filled_or_wireframe() {
        let mut framebuffer = Framebuffer::new(6, 5);

        framebuffer.draw_square((0, 0), 2, (255, 0, 0));
        framebuffer.draw_square_wireframe((2, 1), 3, (0, 255, 0));

        assert_eq!(
            framebuffer.get_pixel(1, 1),
            Some(rgb_to_rgb332((255, 0, 0)))
        );
        assert_eq!(
            framebuffer.get_pixel(2, 1),
            Some(rgb_to_rgb332((0, 255, 0)))
        );
        assert_eq!(
            framebuffer.get_pixel(4, 3),
            Some(rgb_to_rgb332((0, 255, 0)))
        );
        assert_eq!(framebuffer.get_pixel(3, 2), Some(Rgb332::BLACK));
        assert_eq!(framebuffer.get_pixel(5, 3), Some(Rgb332::BLACK));
    }

    #[test]
    fn filled_triangle_renders_interior_and_respects_bounds() {
        let mut framebuffer = Framebuffer::new(6, 6);

        framebuffer.draw_filled_triangle((1, 1), (4, 1), (1, 4), (0, 0, 255));

        assert_eq!(
            framebuffer.get_pixel(2, 2),
            Some(rgb_to_rgb332((0, 0, 255)))
        );
        assert_eq!(
            framebuffer.get_pixel(1, 1),
            Some(rgb_to_rgb332((0, 0, 255)))
        );
        assert_eq!(framebuffer.get_pixel(4, 4), Some(Rgb332::BLACK));
        assert_eq!(framebuffer.get_pixel(0, 0), Some(Rgb332::BLACK));
    }

    #[test]
    fn scanline_triangle_rasterization_matches_edge_coverage() {
        let points = (-2..=6)
            .step_by(2)
            .flat_map(|y| (-2..=6).step_by(2).map(move |x| (x, y)))
            .collect::<Vec<_>>();
        let color = rgb_to_rgb332((32, 96, 224));
        let mut framebuffer = Framebuffer::new(5, 5);

        for first in 0..points.len() {
            for second in first + 1..points.len() {
                for third in second + 1..points.len() {
                    let a = points[first];
                    let b = points[second];
                    let c = points[third];
                    framebuffer.clear((0, 0, 0));
                    framebuffer.draw_filled_triangle(a, b, c, (32, 96, 224));

                    let area = super::edge(a, b, c);
                    let mut expected = vec![Rgb332::BLACK; 25];
                    if area != 0 {
                        for y in 0..5 {
                            for x in 0..5 {
                                let point = (x, y);
                                let weights = [
                                    super::edge(b, c, point),
                                    super::edge(c, a, point),
                                    super::edge(a, b, point),
                                ];
                                let inside = if area > 0 {
                                    weights.iter().all(|weight| *weight >= 0)
                                } else {
                                    weights.iter().all(|weight| *weight <= 0)
                                };
                                if inside {
                                    expected[y as usize * 5 + x as usize] = color;
                                }
                            }
                        }
                    }

                    assert_eq!(framebuffer.pixels(), expected);
                }
            }
        }
    }

    #[test]
    fn depth_triangle_keeps_the_nearest_surface() {
        let mut framebuffer = Framebuffer::new(5, 5);
        let triangle = [(0, 0), (4, 0), (0, 4)];

        framebuffer.draw_filled_triangle_with_depth(
            (triangle[0], 4.0),
            (triangle[1], 4.0),
            (triangle[2], 4.0),
            (0, 0, 255),
        );
        framebuffer.draw_filled_triangle_with_depth(
            (triangle[0], 2.0),
            (triangle[1], 2.0),
            (triangle[2], 2.0),
            (255, 0, 0),
        );

        assert_eq!(
            framebuffer.get_pixel(1, 1),
            Some(rgb_to_rgb332((255, 0, 0)))
        );
        assert_eq!(framebuffer.get_pixel(4, 4), Some(Rgb332::BLACK));
    }

    #[test]
    fn textured_triangle_interpolates_uvs_and_keeps_nearest_depth() {
        let texture = Texture::from_rgb8(2, 1, &[255, 0, 0, 0, 255, 0]).unwrap();
        let mut framebuffer = Framebuffer::new(5, 5);
        let a = ((0, 0), 4.0, (0.0, 0.0));
        let b = ((4, 0), 4.0, (1.0, 0.0));
        let c = ((0, 4), 4.0, (0.0, 1.0));

        framebuffer.draw_textured_triangle_with_depth(a, b, c, &texture, (255, 255, 255));
        assert_eq!(
            framebuffer.get_pixel(0, 0),
            Some(rgb_to_rgb332((255, 0, 0)))
        );
        assert_eq!(
            framebuffer.get_pixel(3, 0),
            Some(rgb_to_rgb332((0, 255, 0)))
        );

        let nearer = [a, b, c].map(|(position, _, uv)| (position, 2.0, uv));
        framebuffer.draw_textured_triangle_with_depth(
            nearer[0],
            nearer[1],
            nearer[2],
            &texture,
            (255, 255, 255),
        );
        framebuffer.draw_textured_triangle_with_depth(
            a,
            b,
            c,
            &Texture::from_rgb8(1, 1, &[0, 0, 255]).unwrap(),
            (255, 255, 255),
        );
        assert_eq!(
            framebuffer.get_pixel(0, 0),
            Some(rgb_to_rgb332((255, 0, 0)))
        );
    }

    #[test]
    fn rgb888_texture_samples_keep_full_color_precision() {
        let texture = Texture::from_rgb8(1, 1, &[123, 177, 231]).unwrap();
        let mut framebuffer = Framebuffer::new(5, 5);
        framebuffer.set_color_mode(ColorMode::Rgb888);

        framebuffer.draw_textured_triangle_with_depth(
            ((0, 0), 2.0, (0.0, 0.0)),
            ((4, 0), 2.0, (0.0, 0.0)),
            ((0, 4), 2.0, (0.0, 0.0)),
            &texture,
            (255, 255, 255),
        );

        assert_eq!(
            framebuffer.get_pixel(0, 0).unwrap().to_rgb888(),
            (123, 177, 231)
        );
    }

    #[test]
    fn texture_sampling_preserves_wrapping_for_in_and_out_of_range_uvs() {
        let texture =
            Texture::from_rgb8(2, 2, &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]).unwrap();

        assert_eq!(texture.sample(0.25, 1.0), (255, 0, 0));
        assert_eq!(texture.sample(0.75, 1.0), (0, 255, 0));
        assert_eq!(texture.sample(0.25, 0.5), (0, 0, 255));
        assert_eq!(texture.sample(1.25, 1.0), (255, 0, 0));
        assert_eq!(texture.sample(-0.25, 1.0), (0, 255, 0));
    }

    #[test]
    fn clipped_textured_triangles_preserve_uvs_at_the_near_plane() {
        let camera = Camera3D::new();
        let triangles = camera.project_clipped_triangle_with_depth_and_uv(
            [
                Vec3::new(-1.0, -1.0, 0.05),
                Vec3::new(1.0, -1.0, 2.0),
                Vec3::new(0.0, 1.0, 2.0),
            ],
            [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)],
            64,
            48,
        );
        let vertices = triangles
            .into_iter()
            .flatten()
            .flatten()
            .collect::<Vec<_>>();

        assert!(
            vertices
                .iter()
                .any(|vertex| (vertex.1 - 0.1).abs() < 0.0001)
        );
        assert!(
            vertices
                .iter()
                .any(|vertex| vertex.1 == 0.1 && vertex.2.0 > 0.0 && vertex.2.0 < 1.0)
        );
    }

    #[test]
    fn translucent_depth_triangle_blends_without_occluding_later_geometry() {
        let mut framebuffer = Framebuffer::new(5, 5);
        let triangle = [(0, 0), (4, 0), (0, 4)];
        framebuffer.draw_filled_triangle_with_depth(
            (triangle[0], 2.0),
            (triangle[1], 2.0),
            (triangle[2], 2.0),
            (255, 255, 255),
        );
        framebuffer.draw_filled_triangle_with_depth_and_opacity(
            (triangle[0], 2.0),
            (triangle[1], 2.0),
            (triangle[2], 2.0),
            (0, 0, 0),
            128,
        );

        let blended_pixel = framebuffer.get_pixel(1, 1).unwrap();
        assert_ne!(blended_pixel, rgb_to_rgb332((255, 255, 255)));
        assert_ne!(blended_pixel, Rgb332::BLACK);

        framebuffer.draw_filled_triangle_with_depth(
            (triangle[0], 1.75),
            (triangle[1], 1.75),
            (triangle[2], 1.75),
            (255, 0, 0),
        );
        assert_eq!(
            framebuffer.get_pixel(1, 1),
            Some(rgb_to_rgb332((255, 0, 0)))
        );

        framebuffer.draw_filled_triangle_with_depth_and_opacity(
            (triangle[0], 2.0),
            (triangle[1], 2.0),
            (triangle[2], 2.0),
            (0, 0, 0),
            128,
        );
        assert_eq!(
            framebuffer.get_pixel(1, 1),
            Some(rgb_to_rgb332((255, 0, 0)))
        );
    }

    #[test]
    fn translucent_quad_does_not_double_blend_its_shared_edge() {
        let mut framebuffer = Framebuffer::new(5, 5);
        framebuffer.clear((255, 255, 255));
        let (top_left, top_right, bottom_right, bottom_left) = ((0, 0), (4, 0), (4, 4), (0, 4));

        framebuffer.draw_filled_triangle_with_depth_and_opacity(
            (top_left, 2.0),
            (top_right, 2.0),
            (bottom_right, 2.0),
            (0, 0, 0),
            128,
        );
        framebuffer.draw_filled_triangle_with_depth_and_opacity(
            (top_left, 2.0),
            (bottom_right, 2.0),
            (bottom_left, 2.0),
            (0, 0, 0),
            128,
        );

        let single_blend = rgb_to_rgb332((127, 127, 127));
        assert!(
            framebuffer
                .pixels()
                .iter()
                .any(|pixel| *pixel == single_blend)
        );
        assert!(
            framebuffer
                .pixels()
                .iter()
                .all(|pixel| *pixel == Rgb332::WHITE || *pixel == single_blend)
        );
    }

    #[test]
    fn triangle_can_be_drawn_as_wireframe() {
        let mut framebuffer = Framebuffer::new(6, 6);

        framebuffer.draw_triangle_wireframe((1, 1), (4, 1), (1, 4), (255, 255, 255));

        assert_eq!(framebuffer.get_pixel(1, 1), Some(Rgb332::WHITE));
        assert_eq!(framebuffer.get_pixel(4, 1), Some(Rgb332::WHITE));
        assert_eq!(framebuffer.get_pixel(1, 4), Some(Rgb332::WHITE));
        assert_eq!(framebuffer.get_pixel(2, 2), Some(Rgb332::BLACK));
    }

    #[test]
    fn camera_translates_world_coordinates_and_moves_safely() {
        let mut camera = Camera2D::new();

        assert_eq!(camera.world_to_screen((10, 20)), (10, 20));
        camera.move_by(4, -7);
        assert_eq!(camera.position(), (4, -7));
        assert_eq!(camera.world_to_screen((10, 20)), (6, 27));
    }

    #[test]
    fn perspective_camera_projects_and_rotates_points() {
        let mut camera = Camera3D::new();

        assert_eq!(
            camera.project(Vec3::new(0.0, 0.0, 4.0), 100, 80),
            Some((50, 40))
        );
        assert_eq!(camera.project(Vec3::new(0.0, 0.0, -1.0), 100, 80), None);

        camera.rotate_by(Vec3::new(0.0, 0.2, 0.0));
        let projected = camera.project(Vec3::new(0.0, 0.0, 4.0), 100, 80).unwrap();
        assert!(projected.0 < 50);
    }

    #[test]
    fn camera_horizon_tracks_pitch_and_projection() {
        let mut camera = Camera3D::new();
        assert_eq!(camera.horizon_y(80), 40.0);

        camera.rotate_by(Vec3::new(0.3, 0.0, 0.0));
        let expected = 40.0 - camera.focal_length(80) * 0.3_f32.tan();
        assert!((camera.horizon_y(80) - expected).abs() < 0.001);
    }

    #[test]
    fn camera_pitch_is_limited_to_vertical_directions() {
        let pitch_limit = std::f32::consts::FRAC_PI_2;
        let mut camera = Camera3D::new();

        camera.rotate_by(Vec3::new(pitch_limit, 0.0, 0.0));
        assert_eq!(camera.rotation().x, pitch_limit);

        camera.rotate_by(Vec3::new(pitch_limit, 0.0, 0.0));
        assert_eq!(camera.rotation().x, pitch_limit);

        camera.rotate_by(Vec3::new(-2.0 * pitch_limit, 0.0, 0.0));
        assert_eq!(camera.rotation().x, -pitch_limit);

        camera.rotate_by(Vec3::new(-pitch_limit, 0.0, 0.0));
        assert_eq!(camera.rotation().x, -pitch_limit);
    }

    #[test]
    fn camera_transforms_global_directions_into_view_space() {
        let mut camera = Camera3D::new();
        camera.rotate_by(Vec3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0));

        let positive_z = camera.world_direction_to_camera(Vec3::new(0.0, 0.0, 1.0));
        assert!((positive_z.x + 1.0).abs() < 0.0001);
        assert!(positive_z.y.abs() < 0.0001);
        assert!(positive_z.z.abs() < 0.0001);
    }
}
