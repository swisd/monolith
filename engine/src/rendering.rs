use crate::math::{Color, Vector3};

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    vertices: Vec<Vector3>,
    indices: Vec<u32>,
}

impl Mesh {
    pub fn new(vertices: Vec<Vector3>, indices: Vec<u32>) -> Result<Self, MeshError> {
        if vertices.is_empty() {
            return Err(MeshError::EmptyVertices);
        }
        if indices.is_empty() {
            return Err(MeshError::EmptyIndices);
        }
        if indices.len() % 3 != 0 {
            return Err(MeshError::IndexCountNotMultipleOfThree);
        }
        if vertices.iter().any(|vertex| {
            !vertex.x.is_finite() || !vertex.y.is_finite() || !vertex.z.is_finite()
        }) {
            return Err(MeshError::NonFiniteVertex);
        }
        if let Some(&index) = indices.iter().find(|&&index| index as usize >= vertices.len()) {
            return Err(MeshError::IndexOutOfBounds {
                index,
                vertex_count: vertices.len(),
            });
        }

        Ok(Self { vertices, indices })
    }

    pub fn vertices(&self) -> &[Vector3] {
        &self.vertices
    }

    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshError {
    EmptyVertices,
    EmptyIndices,
    IndexCountNotMultipleOfThree,
    IndexOutOfBounds { index: u32, vertex_count: usize },
    NonFiniteVertex,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandardMaterial3D {
    albedo: Color,
    backface_culling: bool,
}

impl StandardMaterial3D {
    pub const fn new(albedo: Color) -> Self {
        Self {
            albedo,
            backface_culling: false,
        }
    }

    pub const fn albedo(self) -> Color {
        self.albedo
    }

    pub const fn backface_culling(self) -> bool {
        self.backface_culling
    }

    pub fn set_backface_culling(&mut self, enabled: bool) {
        self.backface_culling = enabled;
    }

    pub(crate) fn rgb(self) -> (u32, u32, u32) {
        let channel = |value: f32| {
            if value.is_finite() {
                (value.clamp(0.0, 1.0) * 255.0).round() as u32
            } else {
                0
            }
        };
        (
            channel(self.albedo.r),
            channel(self.albedo.g),
            channel(self.albedo.b),
        )
    }
}

impl Default for StandardMaterial3D {
    fn default() -> Self {
        Self::new(Color::WHITE)
    }
}

#[cfg(test)]
mod tests {
    use super::{Mesh, MeshError};
    use crate::math::Vector3;

    #[test]
    fn mesh_rejects_malformed_triangle_data() {
        let vertices = vec![Vector3::ZERO, Vector3::RIGHT, Vector3::UP];
        assert_eq!(
            Mesh::new(vertices.clone(), vec![0, 1]),
            Err(MeshError::IndexCountNotMultipleOfThree)
        );
        assert_eq!(
            Mesh::new(vertices, vec![0, 1, 3]),
            Err(MeshError::IndexOutOfBounds {
                index: 3,
                vertex_count: 3,
            })
        );
    }
}