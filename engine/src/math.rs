use std::ops::{Add, Div, Mul, Neg, Sub};

macro_rules! float_vector {
    ($name:ident { $($field:ident),+ }) => {
        impl $name {
            pub fn dot(self, rhs: Self) -> f32 { 0.0 $(+ self.$field * rhs.$field)+ }
            pub fn length_squared(self) -> f32 { self.dot(self) }
            pub fn length(self) -> f32 { self.length_squared().sqrt() }
            pub fn normalized(self) -> Self {
                let length = self.length();
                if length > 0.0 && length.is_finite() { self / length } else { Self::default() }
            }
            pub fn distance_to(self, rhs: Self) -> f32 { (self - rhs).length() }
            pub fn lerp(self, rhs: Self, weight: f32) -> Self { self + (rhs - self) * weight }
            pub fn is_zero_approx(self) -> bool { self.length_squared() <= 1.0e-12 }
        }
        impl Add for $name {
            type Output = Self;
            fn add(self, rhs: Self) -> Self { Self { $($field: self.$field + rhs.$field),+ } }
        }
        impl Sub for $name {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self { Self { $($field: self.$field - rhs.$field),+ } }
        }
        impl Mul<f32> for $name {
            type Output = Self;
            fn mul(self, rhs: f32) -> Self { Self { $($field: self.$field * rhs),+ } }
        }
        impl Div<f32> for $name {
            type Output = Self;
            fn div(self, rhs: f32) -> Self { Self { $($field: self.$field / rhs),+ } }
        }
        impl Neg for $name {
            type Output = Self;
            fn neg(self) -> Self { Self { $($field: -self.$field),+ } }
        }
    };
}

macro_rules! int_vector {
    ($name:ident { $($field:ident),+ }) => {
        impl Add for $name {
            type Output = Self;
            fn add(self, rhs: Self) -> Self { Self { $($field: self.$field.saturating_add(rhs.$field)),+ } }
        }
        impl Sub for $name {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self { Self { $($field: self.$field.saturating_sub(rhs.$field)),+ } }
        }
        impl Mul<i32> for $name {
            type Output = Self;
            fn mul(self, rhs: i32) -> Self { Self { $($field: self.$field.saturating_mul(rhs)),+ } }
        }
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}
impl Vector2 {
    pub const ZERO: Self = Self::new(0.0, 0.0);
    pub const ONE: Self = Self::new(1.0, 1.0);
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn rotated(self, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self::new(self.x * cos - self.y * sin, self.x * sin + self.y * cos)
    }
}
float_vector!(Vector2 { x, y });

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Vector2i {
    pub x: i32,
    pub y: i32,
}
impl Vector2i {
    pub const ZERO: Self = Self::new(0, 0);
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}
int_vector!(Vector2i { x, y });

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
impl Vector3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const ONE: Self = Self::new(1.0, 1.0, 1.0);
    pub const UP: Self = Self::new(0.0, 1.0, 0.0);
    pub const RIGHT: Self = Self::new(1.0, 0.0, 0.0);
    pub const BACK: Self = Self::new(0.0, 0.0, 1.0);
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    pub fn cross(self, rhs: Self) -> Self {
        Self::new(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }
}
float_vector!(Vector3 { x, y, z });

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Vector3i {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}
impl Vector3i {
    pub const ZERO: Self = Self::new(0, 0, 0);
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}
int_vector!(Vector3i { x, y, z });

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}
impl Vector4 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
}
float_vector!(Vector4 { x, y, z, w });

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Vector4i {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub w: i32,
}
impl Vector4i {
    pub const ZERO: Self = Self::new(0, 0, 0, 0);
    pub const fn new(x: i32, y: i32, z: i32, w: i32) -> Self {
        Self { x, y, z, w }
    }
}
int_vector!(Vector4i { x, y, z, w });

impl From<Vector2i> for Vector2 {
    fn from(v: Vector2i) -> Self {
        Self::new(v.x as f32, v.y as f32)
    }
}
impl From<Vector3i> for Vector3 {
    fn from(v: Vector3i) -> Self {
        Self::new(v.x as f32, v.y as f32, v.z as f32)
    }
}
impl From<Vector4i> for Vector4 {
    fn from(v: Vector4i) -> Self {
        Self::new(v.x as f32, v.y as f32, v.z as f32, v.w as f32)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect2 {
    pub position: Vector2,
    pub size: Vector2,
}
impl Rect2 {
    pub const fn new(position: Vector2, size: Vector2) -> Self {
        Self { position, size }
    }
    pub fn end(self) -> Vector2 {
        self.position + self.size
    }
    pub fn has_point(self, point: Vector2) -> bool {
        let end = self.end();
        point.x >= self.position.x
            && point.y >= self.position.y
            && point.x < end.x
            && point.y < end.y
    }
    pub fn intersects(self, other: Self) -> bool {
        let (a, b) = (self.end(), other.end());
        self.position.x < b.x
            && a.x > other.position.x
            && self.position.y < b.y
            && a.y > other.position.y
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect2i {
    pub position: Vector2i,
    pub size: Vector2i,
}
impl Rect2i {
    pub const fn new(position: Vector2i, size: Vector2i) -> Self {
        Self { position, size }
    }
    pub fn end(self) -> Vector2i {
        self.position + self.size
    }
    pub fn has_point(self, point: Vector2i) -> bool {
        let end = self.end();
        point.x >= self.position.x
            && point.y >= self.position.y
            && point.x < end.x
            && point.y < end.y
    }
    pub fn intersects(self, other: Self) -> bool {
        let (a, b) = (self.end(), other.end());
        self.position.x < b.x
            && a.x > other.position.x
            && self.position.y < b.y
            && a.y > other.position.y
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AABB {
    pub position: Vector3,
    pub size: Vector3,
}
impl AABB {
    pub const fn new(position: Vector3, size: Vector3) -> Self {
        Self { position, size }
    }
    pub fn end(self) -> Vector3 {
        self.position + self.size
    }
    pub fn has_point(self, p: Vector3) -> bool {
        let e = self.end();
        p.x >= self.position.x
            && p.y >= self.position.y
            && p.z >= self.position.z
            && p.x < e.x
            && p.y < e.y
            && p.z < e.z
    }
    pub fn intersects(self, other: Self) -> bool {
        let (a, b) = (self.end(), other.end());
        self.position.x < b.x
            && a.x > other.position.x
            && self.position.y < b.y
            && a.y > other.position.y
            && self.position.z < b.z
            && a.z > other.position.z
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform2D {
    pub x_axis: Vector2,
    pub y_axis: Vector2,
    pub origin: Vector2,
}
impl Transform2D {
    pub const IDENTITY: Self = Self {
        x_axis: Vector2::new(1.0, 0.0),
        y_axis: Vector2::new(0.0, 1.0),
        origin: Vector2::ZERO,
    };
    pub fn from_rotation(position: Vector2, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self {
            x_axis: Vector2::new(cos, sin),
            y_axis: Vector2::new(-sin, cos),
            origin: position,
        }
    }
    pub fn transform_point(self, point: Vector2) -> Vector2 {
        self.x_axis * point.x + self.y_axis * point.y + self.origin
    }
    pub fn inverse(self) -> Option<Self> {
        let determinant = self.x_axis.x * self.y_axis.y - self.y_axis.x * self.x_axis.y;
        if !determinant.is_finite() || determinant.abs() <= f32::EPSILON {
            return None;
        }
        let inv = 1.0 / determinant;
        let x_axis = Vector2::new(self.y_axis.y * inv, -self.x_axis.y * inv);
        let y_axis = Vector2::new(-self.y_axis.x * inv, self.x_axis.x * inv);
        let origin = Vector2::new(
            -(x_axis.x * self.origin.x + y_axis.x * self.origin.y),
            -(x_axis.y * self.origin.x + y_axis.y * self.origin.y),
        );
        Some(Self {
            x_axis,
            y_axis,
            origin,
        })
    }
}
impl Default for Transform2D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis {
    pub x_axis: Vector3,
    pub y_axis: Vector3,
    pub z_axis: Vector3,
}
impl Basis {
    pub const IDENTITY: Self = Self::new(Vector3::RIGHT, Vector3::UP, Vector3::BACK);
    pub const fn new(x_axis: Vector3, y_axis: Vector3, z_axis: Vector3) -> Self {
        Self {
            x_axis,
            y_axis,
            z_axis,
        }
    }
    pub fn from_euler(r: Vector3) -> Self {
        let (sx, cx) = r.x.sin_cos();
        let (sy, cy) = r.y.sin_cos();
        let (sz, cz) = r.z.sin_cos();
        Self::new(
            Vector3::new(cy * cz, cx * sz + sx * sy * cz, sx * sz - cx * sy * cz),
            Vector3::new(-cy * sz, cx * cz - sx * sy * sz, sx * cz + cx * sy * sz),
            Vector3::new(sy, -sx * cy, cx * cy),
        )
    }
    pub fn transform(self, v: Vector3) -> Vector3 {
        self.x_axis * v.x + self.y_axis * v.y + self.z_axis * v.z
    }
    pub fn determinant(self) -> f32 {
        self.x_axis.dot(self.y_axis.cross(self.z_axis))
    }
    pub fn inverse(self) -> Option<Self> {
        let determinant = self.determinant();
        if !determinant.is_finite() || determinant.abs() <= f32::EPSILON {
            return None;
        }
        let (x, y, z) = (
            self.y_axis.cross(self.z_axis) / determinant,
            self.z_axis.cross(self.x_axis) / determinant,
            self.x_axis.cross(self.y_axis) / determinant,
        );
        Some(Self::new(
            Vector3::new(x.x, y.x, z.x),
            Vector3::new(x.y, y.y, z.y),
            Vector3::new(x.z, y.z, z.z),
        ))
    }
}
impl Default for Basis {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform3D {
    pub basis: Basis,
    pub origin: Vector3,
}
impl Transform3D {
    pub const IDENTITY: Self = Self {
        basis: Basis::IDENTITY,
        origin: Vector3::ZERO,
    };
    pub const fn new(basis: Basis, origin: Vector3) -> Self {
        Self { basis, origin }
    }
    pub fn transform_point(self, point: Vector3) -> Vector3 {
        self.basis.transform(point) + self.origin
    }
    pub fn affine_inverse(self) -> Option<Self> {
        let basis = self.basis.inverse()?;
        Some(Self::new(basis, -basis.transform(self.origin)))
    }
}
impl Default for Transform3D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quaternion {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}
impl Quaternion {
    pub const IDENTITY: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
    pub fn from_axis_angle(axis: Vector3, angle: f32) -> Self {
        let axis = axis.normalized();
        let (sin, cos) = (angle * 0.5).sin_cos();
        Self::new(axis.x * sin, axis.y * sin, axis.z * sin, cos).normalized()
    }
    pub fn normalized(self) -> Self {
        let length = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if length > 0.0 && length.is_finite() {
            Self::new(
                self.x / length,
                self.y / length,
                self.z / length,
                self.w / length,
            )
        } else {
            Self::IDENTITY
        }
    }
    pub fn conjugated(self) -> Self {
        Self::new(-self.x, -self.y, -self.z, self.w)
    }
    pub fn rotate_vector(self, v: Vector3) -> Vector3 {
        let q = self.normalized();
        let u = Vector3::new(q.x, q.y, q.z);
        v + u.cross(v) * (2.0 * q.w) + u.cross(u.cross(v)) * 2.0
    }
}
impl Default for Quaternion {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plane {
    pub normal: Vector3,
    pub d: f32,
}
impl Plane {
    pub const fn new(normal: Vector3, d: f32) -> Self {
        Self { normal, d }
    }
    pub fn from_point_normal(point: Vector3, normal: Vector3) -> Self {
        let normal = normal.normalized();
        Self::new(normal, -normal.dot(point))
    }
    pub fn distance_to(self, point: Vector3) -> f32 {
        self.normal.dot(point) + self.d
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    pub matrix: [[f32; 4]; 4],
}
impl Projection {
    pub const IDENTITY: Self = Self {
        matrix: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };
    pub const fn new(matrix: [[f32; 4]; 4]) -> Self {
        Self { matrix }
    }
    pub fn perspective(fov: f32, aspect: f32, near: f32, far: f32) -> Option<Self> {
        if ![fov, aspect, near, far].iter().all(|v| v.is_finite())
            || fov <= 0.0
            || fov >= std::f32::consts::PI
            || aspect <= 0.0
            || near <= 0.0
            || far <= near
        {
            return None;
        }
        let focal = 1.0 / (fov * 0.5).tan();
        Some(Self::new([
            [focal / aspect, 0.0, 0.0, 0.0],
            [0.0, focal, 0.0, 0.0],
            [
                0.0,
                0.0,
                -(far + near) / (far - near),
                -(2.0 * far * near) / (far - near),
            ],
            [0.0, 0.0, -1.0, 0.0],
        ]))
    }
    pub fn transform(self, v: Vector4) -> Vector4 {
        let values = [v.x, v.y, v.z, v.w];
        let mut out = [0.0; 4];
        for (row, value) in out.iter_mut().enumerate() {
            *value = self.matrix[row]
                .iter()
                .zip(values)
                .map(|(a, b)| a * b)
                .sum();
        }
        Vector4::new(out[0], out[1], out[2], out[3])
    }
}
impl Default for Projection {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
impl Color {
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
    pub fn from_rgb8(r: u8, g: u8, b: u8) -> Self {
        Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RID(u64);
impl RID {
    pub const INVALID: Self = Self(0);
    pub const fn from_u64(value: u64) -> Self {
        Self(value)
    }
    pub const fn as_u64(self) -> u64 {
        self.0
    }
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AABB, Basis, Plane, Projection, Quaternion, Rect2, Transform2D, Transform3D, Vector2,
        Vector3, Vector4,
    };

    #[test]
    fn vectors_and_bounds_provide_common_geometry_operations() {
        assert_eq!(Vector2::new(3.0, 4.0).length(), 5.0);
        assert_eq!(Vector3::RIGHT.cross(Vector3::UP), Vector3::BACK);
        assert_eq!(
            Vector4::new(1.0, 2.0, 3.0, 4.0).dot(Vector4::new(1.0, 1.0, 1.0, 1.0)),
            10.0
        );
        assert!(
            Rect2::new(Vector2::ZERO, Vector2::new(2.0, 2.0))
                .intersects(Rect2::new(Vector2::ONE, Vector2::ONE))
        );
        assert!(AABB::new(Vector3::ZERO, Vector3::ONE).has_point(Vector3::new(0.5, 0.5, 0.5)));
    }

    #[test]
    fn transform_inverses_restore_points() {
        let t = Transform2D::from_rotation(Vector2::new(4.0, -2.0), 0.4);
        let p = Vector2::new(3.0, 5.0);
        let restored = t.inverse().unwrap().transform_point(t.transform_point(p));
        assert!((restored - p).length() < 1.0e-5);
        let t = Transform3D::new(
            Basis::from_euler(Vector3::new(0.2, 0.5, -0.3)),
            Vector3::new(3.0, 4.0, 5.0),
        );
        let p = Vector3::new(-1.0, 2.0, 0.5);
        assert!(
            (t.affine_inverse()
                .unwrap()
                .transform_point(t.transform_point(p))
                - p)
                .length()
                < 1.0e-5
        );
    }

    #[test]
    fn quaternions_planes_and_projection_are_usable() {
        let q = Quaternion::from_axis_angle(Vector3::UP, std::f32::consts::FRAC_PI_2);
        assert!((q.rotate_vector(Vector3::BACK).x - 1.0).abs() < 1.0e-5);
        assert_eq!(
            Plane::from_point_normal(Vector3::new(0.0, 2.0, 0.0), Vector3::UP)
                .distance_to(Vector3::new(0.0, 5.0, 0.0)),
            3.0
        );
        assert!(Projection::perspective(1.0, 16.0 / 9.0, 0.1, 100.0).is_some());
    }
}
