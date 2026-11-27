use std::collections::HashMap;

use engine::Engine;
use renderer::{Texture, Vec3};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetError(String);

impl AssetError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for AssetError {}

#[derive(Clone, Debug)]
pub struct Model {
    triangles: Vec<ModelTriangle>,
    materials: Vec<Material>,
    textures: Vec<Texture>,
    footprint: Vec<(f32, f32)>,
    maximum_y: f32,
}

#[derive(Clone, Debug)]
struct ModelTriangle {
    positions: [Vec3; 3],
    uvs: [(f32, f32); 3],
    material: usize,
    center: Vec3,
    normal: Vec3,
}

#[derive(Clone, Debug)]
struct Material {
    diffuse: (u32, u32, u32),
    texture: Option<usize>,
}

impl Model {
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    pub fn shadow_footprint(&self) -> &[(f32, f32)] {
        &self.footprint
    }

    pub fn maximum_y(&self) -> f32 {
        self.maximum_y
    }

    pub fn draw<F>(&self, engine: &mut Engine, center: Vec3, heading: f32, scale: f32, mut shade: F)
    where
        F: FnMut((u32, u32, u32), Vec3, Vec3) -> (u32, u32, u32),
    {
        self.draw_internal(
            engine,
            center,
            heading,
            Vec3::new(scale, scale, scale),
            false,
            &mut shade,
        );
    }

    pub fn draw_culled<F>(
        &self,
        engine: &mut Engine,
        center: Vec3,
        heading: f32,
        scale: f32,
        mut shade: F,
    ) where
        F: FnMut((u32, u32, u32), Vec3, Vec3) -> (u32, u32, u32),
    {
        self.draw_internal(
            engine,
            center,
            heading,
            Vec3::new(scale, scale, scale),
            true,
            &mut shade,
        );
    }

    pub fn draw_culled_with_scale<F>(
        &self,
        engine: &mut Engine,
        center: Vec3,
        heading: f32,
        scale: Vec3,
        mut shade: F,
    ) where
        F: FnMut((u32, u32, u32), Vec3, Vec3) -> (u32, u32, u32),
    {
        self.draw_internal(engine, center, heading, scale, true, &mut shade);
    }

    pub fn draw_culled_with_ground_normal<F>(
        &self,
        engine: &mut Engine,
        center: Vec3,
        heading: f32,
        ground_normal: Vec3,
        scale: Vec3,
        mut shade: F,
    ) where
        F: FnMut((u32, u32, u32), Vec3, Vec3) -> (u32, u32, u32),
    {
        let (right, up, forward) = model_orientation_basis(heading, ground_normal);
        self.draw_with_basis(engine, center, right, up, forward, scale, true, &mut shade);
    }

    pub fn draw_culled_with_attitude<F>(
        &self,
        engine: &mut Engine,
        center: Vec3,
        heading: f32,
        ground_normal: Option<Vec3>,
        pitch: f32,
        roll: f32,
        scale: Vec3,
        mut shade: F,
    ) where
        F: FnMut((u32, u32, u32), Vec3, Vec3) -> (u32, u32, u32),
    {
        let (right, up, forward) = match ground_normal {
            Some(normal) => {
                let (right, up, forward) = model_orientation_basis(heading, normal);
                let (up, forward) = apply_model_pitch(up, forward, pitch);
                let (right, up) = apply_model_roll(right, up, roll);
                (right, up, forward)
            }
            None => model_orientation_basis_with_pitch_and_roll(heading, pitch, roll),
        };
        self.draw_with_basis(engine, center, right, up, forward, scale, true, &mut shade);
    }

    fn draw_internal<F>(
        &self,
        engine: &mut Engine,
        center: Vec3,
        heading: f32,
        scale: Vec3,
        cull_backfaces: bool,
        shade: &mut F,
    ) where
        F: FnMut((u32, u32, u32), Vec3, Vec3) -> (u32, u32, u32),
    {
        let (sin_heading, cos_heading) = heading.sin_cos();
        self.draw_with_basis(
            engine,
            center,
            Vec3::new(cos_heading, 0.0, -sin_heading),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(sin_heading, 0.0, cos_heading),
            scale,
            cull_backfaces,
            shade,
        );
    }

    fn draw_with_basis<F>(
        &self,
        engine: &mut Engine,
        center: Vec3,
        right: Vec3,
        up: Vec3,
        forward: Vec3,
        scale: Vec3,
        cull_backfaces: bool,
        shade: &mut F,
    ) where
        F: FnMut((u32, u32, u32), Vec3, Vec3) -> (u32, u32, u32),
    {
        let camera_position = engine.camera_3d_position();
        for triangle in &self.triangles {
            let positions = triangle.positions.map(|position| {
                transform_model_position(position, center, scale, right, up, forward)
            });
            let [a, b, c] = positions;
            let scaled_normal = Vec3::new(
                if scale.x.abs() > f32::EPSILON {
                    triangle.normal.x / scale.x
                } else {
                    0.0
                },
                if scale.y.abs() > f32::EPSILON {
                    triangle.normal.y / scale.y
                } else {
                    0.0
                },
                if scale.z.abs() > f32::EPSILON {
                    triangle.normal.z / scale.z
                } else {
                    0.0
                },
            );
            let normal = normalized(add_vectors(
                add_vectors(
                    scale_vector(right, scaled_normal.x),
                    scale_vector(up, scaled_normal.y),
                ),
                scale_vector(forward, scaled_normal.z),
            ));
            let point =
                transform_model_position(triangle.center, center, scale, right, up, forward);
            if cull_backfaces
                && normal.x * (camera_position.x - point.x)
                    + normal.y * (camera_position.y - point.y)
                    + normal.z * (camera_position.z - point.z)
                    <= 0.0
            {
                continue;
            }
            let material = &self.materials[triangle.material];
            let color = shade(material.diffuse, normal, point);
            if let Some(texture_index) = material.texture {
                engine.draw_textured_triangle_3d(
                    positions,
                    triangle.uvs,
                    &self.textures[texture_index],
                    color,
                );
            } else {
                engine.draw_filled_triangle_3d(a, b, c, color);
            }
        }
    }
}

pub fn load_texture_from_bytes(bytes: &[u8]) -> Result<Texture, AssetError> {
    let image = image::load_from_memory(bytes)
        .map_err(|error| AssetError::new(format!("could not decode texture: {error}")))?
        .to_rgb8();
    Texture::from_rgb8(
        image.width() as usize,
        image.height() as usize,
        image.as_raw(),
    )
    .map_err(AssetError::new)
}

pub fn load_obj_from_bytes<F>(bytes: &[u8], mut load_resource: F) -> Result<Model, AssetError>
where
    F: FnMut(&str) -> Result<Vec<u8>, AssetError>,
{
    let source = std::str::from_utf8(bytes)
        .map_err(|error| AssetError::new(format!("OBJ is not valid UTF-8: {error}")))?;
    let mut positions = Vec::new();
    let mut texcoords = Vec::new();
    let mut material_libraries = Vec::new();
    let mut raw_triangles = Vec::new();
    let mut current_material = String::new();

    for (line_index, line) in source.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split_whitespace();
        let Some(command) = fields.next() else {
            continue;
        };
        match command {
            "v" => {
                let values = parse_floats(fields, 3, line_index)?;
                positions.push(Vec3::new(values[0], values[1], values[2]));
            }
            "vt" => {
                let values = parse_floats(fields, 2, line_index)?;
                texcoords.push((values[0], values[1]));
            }
            "mtllib" => material_libraries.extend(fields.map(str::to_owned)),
            "usemtl" => {
                current_material = fields.collect::<Vec<_>>().join(" ");
            }
            "f" => {
                let mut face = Vec::new();
                for field in fields {
                    let mut indices = field.split('/');
                    let position_index = parse_obj_index(
                        indices.next().unwrap_or_default(),
                        positions.len(),
                        line_index,
                    )?;
                    let texture_index = indices
                        .next()
                        .filter(|index| !index.is_empty())
                        .map(|index| parse_obj_index(index, texcoords.len(), line_index))
                        .transpose()?;
                    face.push((position_index, texture_index));
                }
                if face.len() < 3 {
                    return Err(line_error(
                        line_index,
                        "face must have at least three vertices",
                    ));
                }
                for corner in 1..face.len() - 1 {
                    let face_triangle = [face[0], face[corner], face[corner + 1]];
                    raw_triangles.push(RawTriangle {
                        positions: face_triangle.map(|vertex| positions[vertex.0]),
                        uvs: face_triangle.map(|vertex| {
                            vertex.1.map(|index| texcoords[index]).unwrap_or_default()
                        }),
                        material: current_material.clone(),
                    });
                }
            }
            _ => {}
        }
    }

    if raw_triangles.is_empty() {
        return Err(AssetError::new("OBJ contains no faces"));
    }

    let mut material_definitions = HashMap::new();
    for library in material_libraries {
        let library_bytes = load_resource(&library)?;
        let library_source = std::str::from_utf8(&library_bytes).map_err(|error| {
            AssetError::new(format!(
                "MTL resource {library:?} is not valid UTF-8: {error}"
            ))
        })?;
        parse_material_library(library_source, &mut material_definitions)?;
    }

    let mut materials = vec![Material {
        diffuse: (255, 255, 255),
        texture: None,
    }];
    let mut material_indices = HashMap::new();
    material_indices.insert(String::new(), 0);
    let mut textures = Vec::new();
    let mut texture_indices = HashMap::new();
    for (name, definition) in material_definitions {
        let texture = if let Some(path) = definition.texture {
            let index = if let Some(index) = texture_indices.get(&path) {
                *index
            } else {
                let texture_bytes = load_resource(&path)?;
                let texture = load_texture_from_bytes(&texture_bytes).map_err(|error| {
                    AssetError::new(format!("could not load texture {path:?}: {error}"))
                })?;
                let index = textures.len();
                textures.push(texture);
                texture_indices.insert(path, index);
                index
            };
            Some(index)
        } else {
            None
        };
        let index = materials.len();
        materials.push(Material {
            diffuse: definition.diffuse,
            texture,
        });
        material_indices.insert(name, index);
    }

    let triangles: Vec<ModelTriangle> = raw_triangles
        .into_iter()
        .map(|triangle| {
            let material = material_indices
                .get(&triangle.material)
                .copied()
                .unwrap_or(0);
            ModelTriangle {
                positions: triangle.positions,
                uvs: triangle.uvs,
                material,
                center: Vec3::new(
                    (triangle.positions[0].x + triangle.positions[1].x + triangle.positions[2].x)
                        / 3.0,
                    (triangle.positions[0].y + triangle.positions[1].y + triangle.positions[2].y)
                        / 3.0,
                    (triangle.positions[0].z + triangle.positions[1].z + triangle.positions[2].z)
                        / 3.0,
                ),
                normal: normalized(cross(
                    subtract(triangle.positions[1], triangle.positions[0]),
                    subtract(triangle.positions[2], triangle.positions[0]),
                )),
            }
        })
        .collect();
    let footprint = footprint_hull(
        triangles
            .iter()
            .flat_map(|triangle| triangle.positions.map(|position| (position.x, position.z))),
    );
    let maximum_y = triangles
        .iter()
        .flat_map(|triangle| triangle.positions.map(|position| position.y))
        .fold(f32::NEG_INFINITY, f32::max);
    Ok(Model {
        triangles,
        materials,
        textures,
        footprint,
        maximum_y,
    })
}

fn transform_model_position(
    position: Vec3,
    center: Vec3,
    scale: Vec3,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
) -> Vec3 {
    add_vectors(
        center,
        add_vectors(
            add_vectors(
                scale_vector(right, position.x * scale.x),
                scale_vector(up, position.y * scale.y),
            ),
            scale_vector(forward, position.z * scale.z),
        ),
    )
}

fn model_orientation_basis(heading: f32, ground_normal: Vec3) -> (Vec3, Vec3, Vec3) {
    let up = normalized(ground_normal);
    let up = if up == Vec3::default() {
        Vec3::new(0.0, 1.0, 0.0)
    } else {
        up
    };
    let (sin_heading, cos_heading) = heading.sin_cos();
    let heading_forward = Vec3::new(sin_heading, 0.0, cos_heading);
    let projected_forward = subtract(heading_forward, scale_vector(up, dot(heading_forward, up)));
    let forward = normalized(projected_forward);
    let forward = if forward == Vec3::default() {
        let reference = if up.x.abs() < 0.9 {
            Vec3::new(1.0, 0.0, 0.0)
        } else {
            Vec3::new(0.0, 0.0, 1.0)
        };
        normalized(cross(reference, up))
    } else {
        forward
    };
    let right = normalized(cross(up, forward));
    let forward = normalized(cross(right, up));
    (right, up, forward)
}

fn model_orientation_basis_with_pitch_and_roll(
    heading: f32,
    pitch: f32,
    roll: f32,
) -> (Vec3, Vec3, Vec3) {
    let pitch = if pitch.is_finite() { pitch } else { 0.0 };
    let (sin_heading, cos_heading) = heading.sin_cos();
    let (sin_pitch, cos_pitch) = pitch.sin_cos();
    let forward = Vec3::new(sin_heading * cos_pitch, sin_pitch, cos_heading * cos_pitch);
    let right = Vec3::new(cos_heading, 0.0, -sin_heading);
    let up = normalized(cross(forward, right));
    let (right, up) = apply_model_roll(right, up, roll);
    (right, up, forward)
}

fn apply_model_roll(right: Vec3, up: Vec3, roll: f32) -> (Vec3, Vec3) {
    let (sin_roll, cos_roll) = if roll.is_finite() {
        roll.sin_cos()
    } else {
        (0.0, 1.0)
    };
    (
        add_vectors(scale_vector(right, cos_roll), scale_vector(up, sin_roll)),
        add_vectors(scale_vector(up, cos_roll), scale_vector(right, -sin_roll)),
    )
}

fn apply_model_pitch(up: Vec3, forward: Vec3, pitch: f32) -> (Vec3, Vec3) {
    let (sin_pitch, cos_pitch) = if pitch.is_finite() {
        pitch.sin_cos()
    } else {
        (0.0, 1.0)
    };
    (
        add_vectors(
            scale_vector(up, cos_pitch),
            scale_vector(forward, -sin_pitch),
        ),
        add_vectors(
            scale_vector(forward, cos_pitch),
            scale_vector(up, sin_pitch),
        ),
    )
}

fn add_vectors(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(left.x + right.x, left.y + right.y, left.z + right.z)
}

fn dot(left: Vec3, right: Vec3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

fn scale_vector(vector: Vec3, factor: f32) -> Vec3 {
    Vec3::new(vector.x * factor, vector.y * factor, vector.z * factor)
}

fn footprint_hull(points: impl IntoIterator<Item = (f32, f32)>) -> Vec<(f32, f32)> {
    let mut points = points
        .into_iter()
        .filter(|(x, z)| x.is_finite() && z.is_finite())
        .collect::<Vec<_>>();
    points.sort_by(|left, right| left.0.total_cmp(&right.0).then(left.1.total_cmp(&right.1)));
    points.dedup_by(|left, right| left.0 == right.0 && left.1 == right.1);
    if points.len() <= 2 {
        return points;
    }

    let cross = |origin: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.0 - origin.0) * (b.1 - origin.1) - (a.1 - origin.1) * (b.0 - origin.0)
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

#[cfg(not(target_arch = "wasm32"))]
pub fn load_resource(path: impl AsRef<std::path::Path>) -> Result<Vec<u8>, AssetError> {
    std::fs::read(path.as_ref()).map_err(|error| {
        AssetError::new(format!(
            "could not read resource {:?}: {error}",
            path.as_ref()
        ))
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_texture(path: impl AsRef<std::path::Path>) -> Result<Texture, AssetError> {
    let bytes = load_resource(path)?;
    load_texture_from_bytes(&bytes)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_obj(path: impl AsRef<std::path::Path>) -> Result<Model, AssetError> {
    let path = path.as_ref();
    let bytes = load_resource(path)?;
    let base_directory = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    load_obj_from_bytes(&bytes, |resource| {
        load_resource(base_directory.join(resource))
    })
}

struct RawTriangle {
    positions: [Vec3; 3],
    uvs: [(f32, f32); 3],
    material: String,
}

struct MaterialDefinition {
    diffuse: (u32, u32, u32),
    texture: Option<String>,
}

impl Default for MaterialDefinition {
    fn default() -> Self {
        Self {
            diffuse: (255, 255, 255),
            texture: None,
        }
    }
}

fn parse_material_library(
    source: &str,
    materials: &mut HashMap<String, MaterialDefinition>,
) -> Result<(), AssetError> {
    let mut current_material: Option<String> = None;
    for line in source.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("newmtl") => {
                let name = fields.collect::<Vec<_>>().join(" ");
                materials.entry(name.clone()).or_default();
                current_material = Some(name);
            }
            Some("Kd") => {
                let values = parse_floats(fields, 3, 0)?;
                if let Some(name) = &current_material {
                    materials.get_mut(name).unwrap().diffuse = (
                        (values[0].clamp(0.0, 1.0) * 255.0).round() as u32,
                        (values[1].clamp(0.0, 1.0) * 255.0).round() as u32,
                        (values[2].clamp(0.0, 1.0) * 255.0).round() as u32,
                    );
                }
            }
            Some("map_Kd") => {
                let path = fields.last().unwrap_or_default().to_owned();
                if let Some(name) = &current_material {
                    materials.get_mut(name).unwrap().texture = Some(path);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn parse_floats<'a>(
    fields: impl Iterator<Item = &'a str>,
    count: usize,
    line_index: usize,
) -> Result<Vec<f32>, AssetError> {
    let values = fields
        .take(count)
        .map(str::parse::<f32>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| line_error(line_index, format!("invalid number: {error}")))?;
    if values.len() != count || values.iter().any(|value| !value.is_finite()) {
        return Err(line_error(
            line_index,
            "invalid or incomplete numeric values",
        ));
    }
    Ok(values)
}

fn parse_obj_index(value: &str, item_count: usize, line_index: usize) -> Result<usize, AssetError> {
    let index = value
        .parse::<isize>()
        .map_err(|error| line_error(line_index, format!("invalid OBJ index: {error}")))?;
    let resolved = if index > 0 {
        usize::try_from(index - 1).ok()
    } else if index < 0 {
        item_count.checked_sub(index.unsigned_abs())
    } else {
        None
    };
    resolved
        .filter(|resolved| *resolved < item_count)
        .ok_or_else(|| line_error(line_index, "OBJ index is out of range"))
}

fn line_error(line_index: usize, message: impl std::fmt::Display) -> AssetError {
    AssetError::new(format!("OBJ line {}: {message}", line_index + 1))
}

fn subtract(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(left.x - right.x, left.y - right.y, left.z - right.z)
}

fn cross(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(
        left.y * right.z - left.z * right.y,
        left.z * right.x - left.x * right.z,
        left.x * right.y - left.y * right.x,
    )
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
mod tests {
    use super::{
        AssetError, apply_model_pitch, apply_model_roll, dot, load_obj_from_bytes,
        load_texture_from_bytes, model_orientation_basis,
        model_orientation_basis_with_pitch_and_roll, normalized,
    };
    use engine::{Engine, GeometryStats};
    use renderer::{Vec3, rgb_to_rgb332};

    const OBJ_WITH_MATERIAL: &[u8] = b"mtllib model.mtl\nv 0 0 2\nv 1 0 2\nv 1 1 2\nv 0 1 2\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nusemtl painted\nf 1/1 2/2 3/3 4/4\n";
    const MTL: &[u8] = b"newmtl painted\nKd 1.0 0.5 0.25\nmap_Kd checker.ppm\n";
    const PPM: &[u8] = b"P3\n2 1\n255\n255 0 0 0 255 0\n";

    #[test]
    fn model_orientation_basis_aligns_to_ground_and_preserves_heading() {
        let ground_normal = normalized(Vec3::new(-0.3, 1.0, -0.2));
        let heading = 0.7;
        let (right, up, forward) = model_orientation_basis(heading, ground_normal);
        let heading_forward = Vec3::new(heading.sin(), 0.0, heading.cos());

        assert!(dot(up, ground_normal) > 0.999);
        assert!(dot(right, up).abs() < 0.001);
        assert!(dot(forward, up).abs() < 0.001);
        assert!(dot(right, forward).abs() < 0.001);
        assert!(dot(forward, heading_forward) > 0.0);
    }

    #[test]
    fn model_attitude_basis_applies_pitch_and_roll_without_skew() {
        let heading = 0.7;
        let pitch = 0.25;
        let roll = 0.3;
        let (right, up, forward) =
            model_orientation_basis_with_pitch_and_roll(heading, pitch, roll);

        assert!((forward.y - pitch.sin()).abs() < 0.001);
        assert!(
            right.y.abs() > 0.1,
            "roll should tilt the model's right axis"
        );
        assert!(dot(right, up).abs() < 0.001);
        assert!(dot(right, forward).abs() < 0.001);
        assert!(dot(up, forward).abs() < 0.001);
    }

    #[test]
    fn terrain_aligned_model_can_pitch_during_landing_without_skew() {
        let ground_normal = normalized(Vec3::new(-0.3, 1.0, -0.2));
        let (right, up, forward) = model_orientation_basis(0.7, ground_normal);
        let (up, forward) = apply_model_pitch(up, forward, 0.25);
        let (right, up) = apply_model_roll(right, up, 0.1);

        assert!(dot(right, up).abs() < 0.001);
        assert!(dot(right, forward).abs() < 0.001);
        assert!(dot(up, forward).abs() < 0.001);
        assert!(
            (dot(forward, ground_normal)
                - dot(model_orientation_basis(0.7, ground_normal).2, ground_normal))
            .abs()
                > 0.05
        );
    }

    #[test]
    fn imports_obj_faces_materials_and_referenced_texture_resources() {
        let model = load_obj_from_bytes(OBJ_WITH_MATERIAL, |resource| match resource {
            "model.mtl" => Ok(MTL.to_vec()),
            "checker.ppm" => Ok(PPM.to_vec()),
            _ => Err(AssetError::new("missing test resource")),
        })
        .unwrap();

        assert_eq!(model.triangle_count(), 2);
        assert_eq!(model.textures.len(), 1);
        assert_eq!(model.textures[0].width(), 2);
        assert_eq!(model.textures[0].height(), 1);
        assert_eq!(model.materials[1].diffuse, (255, 128, 64));
        assert_eq!(model.materials[1].texture, Some(0));
    }

    #[test]
    fn imports_negative_obj_indices_and_rejects_out_of_range_indices() {
        let source = b"v 0 0 2\nv 1 0 2\nv 0 1 2\nf -3 -2 -1\n";
        let model =
            load_obj_from_bytes(source, |_| Err(AssetError::new("unexpected resource"))).unwrap();
        assert_eq!(model.triangle_count(), 1);

        let invalid = b"v 0 0 2\nv 1 0 2\nv 0 1 2\nf 1 2 4\n";
        assert!(load_obj_from_bytes(invalid, |_| Ok(Vec::new())).is_err());
    }

    #[test]
    fn texture_import_rejects_unsupported_or_corrupt_data() {
        assert!(load_texture_from_bytes(PPM).is_ok());
        assert!(load_texture_from_bytes(b"not an image").is_err());
    }

    #[test]
    fn bundled_showcase_model_imports_and_renders_its_texture() {
        let model =
            load_obj_from_bytes(
                include_bytes!("../assets/showcase.obj"),
                |resource| match resource {
                    "showcase.mtl" => Ok(include_bytes!("../assets/showcase.mtl").to_vec()),
                    "showcase.ppm" => Ok(include_bytes!("../assets/showcase.ppm").to_vec()),
                    _ => Err(AssetError::new("missing bundled showcase resource")),
                },
            )
            .unwrap();
        let mut engine = Engine::new(64, 48);
        engine.move_camera_3d_by(Vec3::new(0.0, 0.0, -5.0));

        assert_eq!(model.triangle_count(), 24);
        model.draw(&mut engine, Vec3::default(), 0.0, 1.0, |color, _, _| color);

        assert_eq!(
            engine.geometry_stats(),
            GeometryStats {
                triangles: 24,
                surfaces: 24,
            }
        );
        assert!(
            engine
                .framebuffer()
                .pixels()
                .contains(&rgb_to_rgb332((228, 154, 52)))
        );
    }

    #[test]
    fn bundled_race_car_model_imports_its_material_and_texture() {
        let model = load_obj_from_bytes(
            include_bytes!("../assets/race-car-obj/race-car.obj"),
            |resource| match resource {
                "race-car.mtl" => {
                    Ok(include_bytes!("../assets/race-car-obj/race-car.mtl").to_vec())
                }
                "race-car_body_basecolor.jpg" => Ok(include_bytes!(
                    "../assets/race-car-obj/race-car_body_basecolor.jpg"
                )
                .to_vec()),
                _ => Err(AssetError::new(format!(
                    "missing bundled race car resource {resource:?}"
                ))),
            },
        )
        .unwrap();
        let minimum = model
            .triangles
            .iter()
            .flat_map(|triangle| triangle.positions)
            .fold(
                Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
                |minimum, position| {
                    Vec3::new(
                        minimum.x.min(position.x),
                        minimum.y.min(position.y),
                        minimum.z.min(position.z),
                    )
                },
            );
        let maximum = model
            .triangles
            .iter()
            .flat_map(|triangle| triangle.positions)
            .fold(
                Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
                |maximum, position| {
                    Vec3::new(
                        maximum.x.max(position.x),
                        maximum.y.max(position.y),
                        maximum.z.max(position.z),
                    )
                },
            );

        assert!(model.triangle_count() > 10_000);
        assert_eq!(model.textures.len(), 1);
        assert!(
            model
                .materials
                .iter()
                .any(|material| material.texture.is_some())
        );
        assert!(minimum.x < -0.95 && maximum.x > 0.95);
        assert_eq!(minimum.y, 0.0);
        assert!(maximum.y > 1.0);
        assert!(minimum.z < -2.6 && maximum.z > 2.6);
        assert!(model.shadow_footprint().len() >= 4);
        assert!((model.maximum_y() - maximum.y).abs() < f32::EPSILON);
    }

    #[test]
    fn culled_showcase_draw_skips_back_faces_without_losing_front_texture() {
        let model =
            load_obj_from_bytes(
                include_bytes!("../assets/showcase.obj"),
                |resource| match resource {
                    "showcase.mtl" => Ok(include_bytes!("../assets/showcase.mtl").to_vec()),
                    "showcase.ppm" => Ok(include_bytes!("../assets/showcase.ppm").to_vec()),
                    _ => Err(AssetError::new("missing bundled showcase resource")),
                },
            )
            .unwrap();
        let mut engine = Engine::new(64, 48);
        engine.move_camera_3d_by(Vec3::new(0.0, 0.0, -5.0));

        model.draw_culled(&mut engine, Vec3::default(), 0.0, 1.0, |color, _, _| color);

        assert!(engine.geometry_stats().triangles < model.triangle_count());
        assert!(
            engine
                .framebuffer()
                .pixels()
                .contains(&rgb_to_rgb332((228, 154, 52)))
        );
    }
}
