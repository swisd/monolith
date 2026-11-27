pub mod debug;
pub use debug::DebugOverlay;
pub mod notifications;
pub use notifications::{NotificationCenter, NotificationLevel};
pub mod physics;
pub use physics::{CollisionBox, PhysicsBody, PhysicsWorld};
pub mod vehicle;
pub use vehicle::{VehicleController, VehicleMotion, VehicleTuning};
pub mod math;
pub use math::{
    AABB, Basis, Color, Plane, Projection, Quaternion, RID, Rect2, Rect2i, Transform2D,
    Transform3D, Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i,
};
pub mod containers;
pub use containers::{
    Array, Callable, Dictionary, PackedByteArray, PackedColorArray, PackedFloat32Array,
    PackedFloat64Array, PackedInt32Array, PackedInt64Array, PackedStringArray, PackedVector2Array,
    PackedVector3Array, PackedVector4Array, Signal,
};
pub mod object;
pub use object::{
    Control, MeshInstance3D, Node, Node2D, Node3D, NodeType, Object, RefCounted, Resource,
    SceneTree, Variant,
};
pub mod rendering;
pub use rendering::{Mesh, MeshError, StandardMaterial3D};

use renderer::{Camera2D, Camera3D, ColorMode, Framebuffer, Texture, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeometryStats {
    pub triangles: usize,
    pub surfaces: usize,
}

pub struct Engine {
    framebuffer: Framebuffer,
    camera: Camera2D,
    camera_3d: Camera3D,
    geometry_stats: GeometryStats,
    scene_tree: SceneTree,
}

impl Engine {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            framebuffer: Framebuffer::new(width, height),
            camera: Camera2D::new(),
            camera_3d: Camera3D::new(),
            geometry_stats: GeometryStats::default(),
            scene_tree: SceneTree::new(),
        }
    }

    pub fn framebuffer(&self) -> &Framebuffer {
        &self.framebuffer
    }

    pub const fn geometry_stats(&self) -> GeometryStats {
        self.geometry_stats
    }

    pub fn scene_tree(&self) -> &SceneTree {
        &self.scene_tree
    }

    pub fn scene_tree_mut(&mut self) -> &mut SceneTree {
        &mut self.scene_tree
    }

    pub fn enter_scene_tree(&mut self) {
        self.scene_tree.enter_tree();
    }

    pub fn process(&mut self, delta_seconds: f32) {
        self.scene_tree.process(delta_seconds);
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        let color_mode = self.framebuffer.color_mode();
        self.framebuffer = Framebuffer::new(width, height);
        self.framebuffer.set_color_mode(color_mode);
        self.geometry_stats = GeometryStats::default();
    }

    pub const fn color_mode(&self) -> ColorMode {
        self.framebuffer.color_mode()
    }

    pub fn set_color_mode(&mut self, color_mode: ColorMode) {
        self.framebuffer.set_color_mode(color_mode);
    }

    pub fn camera_position(&self) -> (i32, i32) {
        self.camera.position()
    }

    pub fn move_camera_by(&mut self, dx: i32, dy: i32) {
        self.camera.move_by(dx, dy);
    }

    pub fn reset_camera(&mut self) {
        self.camera = Camera2D::new();
    }

    pub fn camera_3d_position(&self) -> Vec3 {
        self.camera_3d.position()
    }

    pub fn camera_3d_rotation(&self) -> Vec3 {
        self.camera_3d.rotation()
    }

    pub fn camera_3d_focal_length(&self) -> f32 {
        self.camera_3d.focal_length(self.framebuffer.height())
    }

    pub fn camera_3d_horizon_y(&self) -> f32 {
        self.camera_3d.horizon_y(self.framebuffer.height())
    }

    pub fn camera_3d_world_direction(&self, direction: Vec3) -> Vec3 {
        self.camera_3d.world_direction_to_camera(direction)
    }

    pub fn move_camera_3d_by(&mut self, movement: Vec3) {
        self.camera_3d.move_by(movement);
    }

    pub fn rotate_camera_3d_by(&mut self, rotation: Vec3) {
        self.camera_3d.rotate_by(rotation);
    }

    pub fn reset_camera_3d(&mut self) {
        self.camera_3d = Camera3D::new();
    }

    pub fn clear(&mut self, rgb: (u32, u32, u32)) {
        self.framebuffer.clear(rgb);
        self.geometry_stats = GeometryStats::default();
    }

    pub fn render_scene(&mut self, clear_color: (u32, u32, u32)) {
        self.clear(clear_color);
        let mut renderables = Vec::new();
        if let Some(root) = self.scene_tree.root() {
            collect_renderables(root, Transform3D::IDENTITY, &mut renderables);
        }

        for (mesh, transform, material) in renderables {
            let color = material.rgb();
            for triangle in mesh.indices().chunks_exact(3) {
                let a = transform.transform_point(mesh.vertices()[triangle[0] as usize]);
                let b = transform.transform_point(mesh.vertices()[triangle[1] as usize]);
                let c = transform.transform_point(mesh.vertices()[triangle[2] as usize]);
                let a = Vec3::new(a.x, a.y, a.z);
                let b = Vec3::new(b.x, b.y, b.z);
                let c = Vec3::new(c.x, c.y, c.z);
                if material.backface_culling() {
                    self.draw_filled_triangle_3d_culled(a, b, c, color);
                } else {
                    self.draw_filled_triangle_3d(a, b, c, color);
                }
            }
        }
    }

    pub fn fill_screen_row(&mut self, y: usize, rgb: (u32, u32, u32)) {
        self.framebuffer.fill_screen_row(y, rgb);
    }

    pub fn draw_line(&mut self, start: (i32, i32), end: (i32, i32), rgb: (u32, u32, u32)) {
        self.framebuffer.draw_line(
            self.camera.world_to_screen(start),
            self.camera.world_to_screen(end),
            rgb,
        );
    }

    pub fn draw_square(&mut self, top_left: (i32, i32), size: usize, rgb: (u32, u32, u32)) {
        self.framebuffer
            .draw_square(self.camera.world_to_screen(top_left), size, rgb);
    }

    pub fn draw_square_wireframe(
        &mut self,
        top_left: (i32, i32),
        size: usize,
        rgb: (u32, u32, u32),
    ) {
        self.framebuffer
            .draw_square_wireframe(self.camera.world_to_screen(top_left), size, rgb);
    }

    pub fn draw_filled_triangle(
        &mut self,
        a: (i32, i32),
        b: (i32, i32),
        c: (i32, i32),
        rgb: (u32, u32, u32),
    ) {
        self.framebuffer.draw_filled_triangle(
            self.camera.world_to_screen(a),
            self.camera.world_to_screen(b),
            self.camera.world_to_screen(c),
            rgb,
        );
    }

    pub fn draw_triangle_wireframe(
        &mut self,
        a: (i32, i32),
        b: (i32, i32),
        c: (i32, i32),
        rgb: (u32, u32, u32),
    ) {
        self.framebuffer.draw_triangle_wireframe(
            self.camera.world_to_screen(a),
            self.camera.world_to_screen(b),
            self.camera.world_to_screen(c),
            rgb,
        );
    }

    pub fn draw_line_3d(&mut self, start: Vec3, end: Vec3, rgb: (u32, u32, u32)) {
        let width = self.framebuffer.width();
        let height = self.framebuffer.height();
        let (Some(start), Some(end)) = (
            self.camera_3d.project(start, width, height),
            self.camera_3d.project(end, width, height),
        ) else {
            return;
        };

        self.framebuffer.draw_line(start, end, rgb);
    }

    pub fn draw_filled_triangle_3d(&mut self, a: Vec3, b: Vec3, c: Vec3, rgb: (u32, u32, u32)) {
        self.geometry_stats.triangles += 1;
        self.geometry_stats.surfaces += 1;
        self.draw_filled_triangle_3d_internal(a, b, c, rgb, false, None);
    }

    pub fn draw_filled_triangle_3d_culled(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        rgb: (u32, u32, u32),
    ) {
        self.geometry_stats.triangles += 1;
        self.geometry_stats.surfaces += 1;
        self.draw_filled_triangle_3d_internal(a, b, c, rgb, true, None);
    }

    pub fn draw_textured_triangle_3d(
        &mut self,
        positions: [Vec3; 3],
        uvs: [(f32, f32); 3],
        texture: &Texture,
        tint: (u32, u32, u32),
    ) {
        self.geometry_stats.triangles += 1;
        self.geometry_stats.surfaces += 1;
        let width = self.framebuffer.width();
        let height = self.framebuffer.height();
        for triangle in self
            .camera_3d
            .project_clipped_triangle_with_depth_and_uv(positions, uvs, width, height)
            .into_iter()
            .flatten()
        {
            self.framebuffer.draw_textured_triangle_with_depth(
                triangle[0],
                triangle[1],
                triangle[2],
                texture,
                tint,
            );
        }
    }

    pub fn draw_filled_quad_3d(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        rgb: (u32, u32, u32),
    ) {
        self.draw_filled_quad_3d_internal(a, b, c, d, rgb, false);
    }

    pub fn draw_translucent_quad_3d(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        rgb: (u32, u32, u32),
        opacity: u8,
    ) {
        self.geometry_stats.triangles += 2;
        self.geometry_stats.surfaces += 1;
        self.draw_filled_triangle_3d_internal(a, b, c, rgb, false, Some(opacity));
        self.draw_filled_triangle_3d_internal(a, c, d, rgb, false, Some(opacity));
    }

    pub fn draw_translucent_triangle_3d(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        rgb: (u32, u32, u32),
        opacity: u8,
    ) {
        self.geometry_stats.triangles += 1;
        self.geometry_stats.surfaces += 1;
        self.draw_filled_triangle_3d_internal(a, b, c, rgb, false, Some(opacity));
    }

    pub fn draw_filled_quad_3d_culled(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        rgb: (u32, u32, u32),
    ) {
        self.draw_filled_quad_3d_internal(a, b, c, d, rgb, true);
    }

    fn draw_filled_quad_3d_internal(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        rgb: (u32, u32, u32),
        cull_backface: bool,
    ) {
        self.geometry_stats.triangles += 2;
        self.geometry_stats.surfaces += 1;
        self.draw_filled_triangle_3d_internal(a, b, c, rgb, cull_backface, None);
        self.draw_filled_triangle_3d_internal(a, c, d, rgb, cull_backface, None);
    }

    fn draw_filled_triangle_3d_internal(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        rgb: (u32, u32, u32),
        cull_backface: bool,
        opacity: Option<u8>,
    ) {
        if cull_backface && !self.camera_3d.is_front_facing(a, b, c) {
            return;
        }

        let width = self.framebuffer.width();
        let height = self.framebuffer.height();
        for triangle in self
            .camera_3d
            .project_clipped_triangle_with_depth(a, b, c, width, height)
            .into_iter()
            .flatten()
        {
            if let Some(opacity) = opacity {
                self.framebuffer
                    .draw_filled_triangle_with_depth_and_opacity(
                        triangle[0],
                        triangle[1],
                        triangle[2],
                        rgb,
                        opacity,
                    );
            } else {
                self.framebuffer.draw_filled_triangle_with_depth(
                    triangle[0],
                    triangle[1],
                    triangle[2],
                    rgb,
                );
            }
        }
    }

    pub fn draw_triangle_wireframe_3d(&mut self, a: Vec3, b: Vec3, c: Vec3, rgb: (u32, u32, u32)) {
        self.draw_line_3d(a, b, rgb);
        self.draw_line_3d(b, c, rgb);
        self.draw_line_3d(c, a, rgb);
    }
}

fn collect_renderables<'a>(
    node: &'a Node,
    parent_transform: Transform3D,
    renderables: &mut Vec<(&'a Mesh, Transform3D, StandardMaterial3D)>,
) {
    let transform = node
        .transform_3d()
        .map(|local| compose_transforms(parent_transform, local))
        .unwrap_or(parent_transform);
    if let Some((mesh, material)) = node.mesh_instance() {
        renderables.push((mesh, transform, material));
    }
    for child in node.children() {
        collect_renderables(child, transform, renderables);
    }
}

fn compose_transforms(parent: Transform3D, local: Transform3D) -> Transform3D {
    Transform3D::new(
        Basis::new(
            parent.basis.transform(local.basis.x_axis),
            parent.basis.transform(local.basis.y_axis),
            parent.basis.transform(local.basis.z_axis),
        ),
        parent.transform_point(local.origin),
    )
}

#[cfg(test)]
mod tests {
    use super::{CollisionBox, Engine, GeometryStats, PhysicsBody, PhysicsWorld};
    use renderer::ColorMode;
    use renderer::{Texture, Vec3, rgb_to_rgb332};

    #[test]
    fn engine_color_mode_survives_framebuffer_resize() {
        let mut engine = Engine::new(4, 4);
        engine.set_color_mode(ColorMode::Rgb565);

        engine.resize(8, 6);

        assert_eq!(engine.color_mode(), ColorMode::Rgb565);
        engine.draw_square((0, 0), 1, (123, 177, 231));
        assert_eq!(
            engine.framebuffer().get_pixel(0, 0).unwrap().to_rgb888(),
            (123, 178, 230)
        );
    }

    #[test]
    fn camera_transforms_world_space_draws() {
        let mut engine = Engine::new(8, 8);
        engine.move_camera_by(2, 1);

        engine.draw_line((2, 1), (4, 1), (255, 0, 0));

        assert_eq!(engine.camera_position(), (2, 1));
        assert_eq!(
            engine.framebuffer().get_pixel(0, 0),
            Some(rgb_to_rgb332((255, 0, 0)))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(2, 0),
            Some(rgb_to_rgb332((255, 0, 0)))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(3, 0),
            Some(rgb_to_rgb332((0, 0, 0)))
        );

        engine.reset_camera();
        assert_eq!(engine.camera_position(), (0, 0));
    }

    #[test]
    fn three_dimensional_draws_use_perspective_and_resize() {
        let mut engine = Engine::new(100, 80);
        engine.draw_line_3d(
            Vec3::new(0.0, 0.0, 4.0),
            Vec3::new(0.5, 0.0, 4.0),
            (255, 0, 0),
        );

        assert_eq!(
            engine.framebuffer().get_pixel(50, 40),
            Some(rgb_to_rgb332((255, 0, 0)))
        );

        engine.rotate_camera_3d_by(Vec3::new(0.0, 0.2, 0.0));
        assert_ne!(engine.camera_3d_rotation(), Vec3::default());
        engine.resize(64, 48);
        assert_eq!(
            (engine.framebuffer().width(), engine.framebuffer().height()),
            (64, 48)
        );
    }

    #[test]
    fn culled_three_dimensional_triangles_skip_backfaces() {
        let mut engine = Engine::new(32, 32);
        let front = [
            Vec3::new(-1.0, -1.0, 3.0),
            Vec3::new(-1.0, 1.0, 3.0),
            Vec3::new(1.0, 1.0, 3.0),
        ];

        engine.draw_filled_triangle_3d_culled(front[0], front[1], front[2], (255, 0, 0));
        let rendered_front = engine.framebuffer().get_pixel(14, 14);
        engine.clear((0, 0, 0));
        engine.draw_filled_triangle_3d_culled(front[2], front[1], front[0], (255, 0, 0));

        assert_eq!(rendered_front, Some(rgb_to_rgb332((255, 0, 0))));
        assert_eq!(
            engine.framebuffer().get_pixel(14, 14),
            Some(rgb_to_rgb332((0, 0, 0)))
        );
    }

    #[test]
    fn three_dimensional_triangles_use_depth_for_occlusion() {
        let mut engine = Engine::new(32, 32);
        let triangle_at = |z| {
            [
                Vec3::new(-1.0, -1.0, z),
                Vec3::new(1.0, -1.0, z),
                Vec3::new(0.0, 1.0, z),
            ]
        };
        let far = triangle_at(5.0);
        let near = triangle_at(3.0);

        engine.draw_filled_triangle_3d(far[0], far[1], far[2], (255, 0, 0));
        engine.draw_filled_triangle_3d(near[0], near[1], near[2], (0, 255, 0));
        engine.draw_filled_triangle_3d(far[0], far[1], far[2], (0, 0, 255));

        assert_eq!(
            engine.framebuffer().get_pixel(16, 16),
            Some(rgb_to_rgb332((0, 255, 0)))
        );
    }

    #[test]
    fn textured_triangle_renders_through_near_plane_clipping() {
        let mut engine = Engine::new(64, 48);
        let texture = Texture::from_rgb8(1, 1, &[0, 255, 0]).unwrap();
        engine.draw_textured_triangle_3d(
            [
                Vec3::new(-1.0, -1.0, 0.05),
                Vec3::new(1.0, -1.0, 2.0),
                Vec3::new(0.0, 1.0, 2.0),
            ],
            [(0.0, 0.0); 3],
            &texture,
            (255, 255, 255),
        );

        assert_eq!(
            engine.framebuffer().get_pixel(32, 24),
            Some(rgb_to_rgb332((0, 255, 0)))
        );
        assert_eq!(
            engine.geometry_stats(),
            GeometryStats {
                triangles: 1,
                surfaces: 1,
            }
        );
    }

    #[test]
    fn geometry_stats_count_triangles_and_surfaces_and_reset_with_frame() {
        let mut engine = Engine::new(32, 32);
        let a = Vec3::new(-1.0, -1.0, 3.0);
        let b = Vec3::new(1.0, -1.0, 3.0);
        let c = Vec3::new(1.0, 1.0, 3.0);
        let d = Vec3::new(-1.0, 1.0, 3.0);

        engine.draw_filled_triangle_3d(a, b, c, (255, 0, 0));
        engine.draw_filled_quad_3d(a, b, c, d, (0, 255, 0));

        assert_eq!(
            engine.geometry_stats(),
            GeometryStats {
                triangles: 3,
                surfaces: 2,
            }
        );
        engine.clear((0, 0, 0));
        assert_eq!(engine.geometry_stats(), GeometryStats::default());
    }

    #[test]
    fn triangles_crossing_the_near_plane_render_the_visible_ground() {
        let mut engine = Engine::new(64, 48);
        engine.move_camera_3d_by(Vec3::new(0.0, 1.6, 0.0));
        engine.rotate_camera_3d_by(Vec3::new(0.05, 0.0, 0.0));
        let color = rgb_to_rgb332((48, 96, 56));

        engine.draw_filled_triangle_3d(
            Vec3::new(-4.0, 0.0, 0.0),
            Vec3::new(-4.0, 0.0, 8.0),
            Vec3::new(4.0, 0.0, 8.0),
            (48, 96, 56),
        );
        engine.draw_filled_triangle_3d(
            Vec3::new(-4.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 8.0),
            Vec3::new(4.0, 0.0, 0.0),
            (48, 96, 56),
        );

        assert!(engine.framebuffer().pixels().contains(&color));
    }

    #[test]
    fn physics_applies_gravity_lands_on_ground_and_allows_jumping() {
        let world = PhysicsWorld::new(-1.0, -9.81);
        let mut body = PhysicsBody::new(Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.25, 0.5, 0.25));

        for _ in 0..180 {
            world.step_body(&mut body, Vec3::default(), false, 1.0 / 60.0);
        }

        assert!(body.is_grounded());
        assert!((body.position().y + 0.5).abs() < 1e-5);
        world.step_body(&mut body, Vec3::default(), true, 1.0 / 60.0);
        assert!(!body.is_grounded());
        assert!(body.position().y > -0.5);
    }

    #[test]
    fn collision_boxes_stop_horizontal_body_movement() {
        let mut world = PhysicsWorld::new(-10.0, 0.0);
        world.add_collision_box(CollisionBox::new(
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(2.0, 1.0, 1.0),
        ));
        let mut body = PhysicsBody::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.25, 0.25, 0.25));

        for _ in 0..60 {
            world.step_body(&mut body, Vec3::new(3.0, 0.0, 0.0), false, 1.0 / 60.0);
        }

        assert!((body.position().x - 0.75).abs() < 1e-5);
        assert_eq!(body.velocity().x, 0.0);
    }
}
