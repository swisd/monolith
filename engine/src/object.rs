use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::containers::{Callable, Dictionary};
use crate::math::{Color, RID, Rect2, Transform2D, Transform3D, Vector2, Vector3};
use crate::rendering::{Mesh, StandardMaterial3D};

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn next_rid() -> RID {
    let value = NEXT_OBJECT_ID
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .expect("object identifier space exhausted");
    RID::from_u64(value)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Variant {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Vector2(Vector2),
    Vector3(Vector3),
    Color(Color),
    Object(RID),
}

#[derive(Clone, Debug)]
pub struct Object {
    rid: RID,
    class_name: &'static str,
    metadata: Dictionary<String, Variant>,
}

impl Object {
    pub fn new() -> Self {
        Self::with_class_name("Object")
    }
    fn with_class_name(class_name: &'static str) -> Self {
        Self {
            rid: next_rid(),
            class_name,
            metadata: Dictionary::new(),
        }
    }
    pub const fn instance_id(&self) -> RID {
        self.rid
    }
    pub const fn class_name(&self) -> &'static str {
        self.class_name
    }
    pub fn set_meta(&mut self, key: impl Into<String>, value: Variant) {
        self.metadata.insert(key.into(), value);
    }
    pub fn get_meta(&self, key: &str) -> Option<&Variant> {
        self.metadata.get(key)
    }
    pub fn remove_meta(&mut self, key: &str) -> Option<Variant> {
        self.metadata.remove(key)
    }
}
impl Default for Object {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct RefCounted(Arc<Object>);

impl RefCounted {
    pub fn new() -> Self {
        Self(Arc::new(Object::with_class_name("RefCounted")))
    }
    pub fn instance_id(&self) -> RID {
        self.0.instance_id()
    }
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.0)
    }
}
impl Default for RefCounted {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct Resource {
    reference: RefCounted,
    resource_path: String,
}

impl Resource {
    pub fn new() -> Self {
        Self::with_path(String::new())
    }
    pub fn with_path(path: impl Into<String>) -> Self {
        Self {
            reference: RefCounted(Arc::new(Object::with_class_name("Resource"))),
            resource_path: path.into(),
        }
    }
    pub fn instance_id(&self) -> RID {
        self.reference.instance_id()
    }
    pub fn resource_path(&self) -> &str {
        &self.resource_path
    }
    pub fn set_resource_path(&mut self, path: impl Into<String>) {
        self.resource_path = path.into();
    }
}
impl Default for Resource {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeType {
    Node,
    Node2D,
    Node3D,
    MeshInstance3D,
    Control,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum NodeTransform {
    None,
    TwoD(Transform2D),
    ThreeD(Transform3D),
    Control(Rect2),
}

#[derive(Debug)]
pub struct Node {
    object: Object,
    name: String,
    parent: Option<RID>,
    children: Vec<Node>,
    transform: NodeTransform,
    mesh_instance: Option<MeshInstanceData>,
    ready_callback: Option<Callable<(), ()>>,
    process_callback: Option<Callable<f32, ()>>,
    process_enabled: bool,
    ready: bool,
    inside_tree: bool,
}

impl Node {
    pub fn new(name: impl Into<String>) -> Self {
        Self::with_transform(name, NodeTransform::None, "Node")
    }
    fn with_transform(
        name: impl Into<String>,
        transform: NodeTransform,
        class_name: &'static str,
    ) -> Self {
        Self {
            object: Object::with_class_name(class_name),
            name: name.into(),
            parent: None,
            children: Vec::new(),
            transform,
            mesh_instance: None,
            ready_callback: None,
            process_callback: None,
            process_enabled: true,
            ready: false,
            inside_tree: false,
        }
    }
    pub fn instance_id(&self) -> RID {
        self.object.instance_id()
    }
    pub fn class_name(&self) -> &'static str {
        self.object.class_name()
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }
    pub fn parent_id(&self) -> Option<RID> {
        self.parent
    }
    pub fn children(&self) -> &[Node] {
        &self.children
    }
    pub fn child_count(&self) -> usize {
        self.children.len()
    }
    pub fn is_inside_tree(&self) -> bool {
        self.inside_tree
    }
    pub fn is_ready(&self) -> bool {
        self.ready
    }
    pub fn set_process_enabled(&mut self, enabled: bool) {
        self.process_enabled = enabled;
    }
    pub fn set_ready_callback(&mut self, callback: impl Fn(()) + Send + Sync + 'static) {
        self.ready_callback = Some(Callable::new(callback));
    }
    pub fn set_process_callback(&mut self, callback: impl Fn(f32) + Send + Sync + 'static) {
        self.process_callback = Some(Callable::new(callback));
    }
    pub fn add_child(&mut self, child: impl Into<Node>) -> Result<(), Node> {
        let mut child = child.into();
        if child.parent.is_some() {
            return Err(child);
        }
        child.parent = Some(self.instance_id());
        if self.inside_tree {
            child.enter_tree();
        }
        self.children.push(child);
        Ok(())
    }
    pub fn remove_child(&mut self, index: usize) -> Option<Node> {
        if index >= self.children.len() {
            return None;
        }
        let mut child = self.children.remove(index);
        child.parent = None;
        child.set_tree_ready(false);
        Some(child)
    }
    pub fn find_child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find_map(|child| {
            if child.name == name {
                Some(child)
            } else {
                child.find_child(name)
            }
        })
    }
    pub fn set_meta(&mut self, key: impl Into<String>, value: Variant) {
        self.object.set_meta(key, value);
    }
    pub fn get_meta(&self, key: &str) -> Option<&Variant> {
        self.object.get_meta(key)
    }
    pub fn node_type(&self) -> NodeType {
        if self.mesh_instance.is_some() {
            return NodeType::MeshInstance3D;
        }
        match self.transform {
            NodeTransform::None => NodeType::Node,
            NodeTransform::TwoD(_) => NodeType::Node2D,
            NodeTransform::ThreeD(_) => NodeType::Node3D,
            NodeTransform::Control(_) => NodeType::Control,
        }
    }
    pub fn transform_2d(&self) -> Option<Transform2D> {
        if let NodeTransform::TwoD(t) = self.transform {
            Some(t)
        } else {
            None
        }
    }
    pub fn set_transform_2d(&mut self, transform: Transform2D) -> bool {
        if let NodeTransform::TwoD(current) = &mut self.transform {
            *current = transform;
            true
        } else {
            false
        }
    }
    pub fn transform_3d(&self) -> Option<Transform3D> {
        if let NodeTransform::ThreeD(t) = self.transform {
            Some(t)
        } else {
            None
        }
    }
    pub fn set_transform_3d(&mut self, transform: Transform3D) -> bool {
        if let NodeTransform::ThreeD(current) = &mut self.transform {
            *current = transform;
            true
        } else {
            false
        }
    }
    pub(crate) fn mesh_instance(&self) -> Option<(&Mesh, StandardMaterial3D)> {
        self.mesh_instance
            .as_ref()
            .map(|instance| (instance.mesh.as_ref(), instance.material))
    }
    pub fn control_rect(&self) -> Option<Rect2> {
        if let NodeTransform::Control(rect) = self.transform {
            Some(rect)
        } else {
            None
        }
    }
    pub fn set_control_rect(&mut self, rect: Rect2) -> bool {
        if let NodeTransform::Control(current) = &mut self.transform {
            *current = rect;
            true
        } else {
            false
        }
    }
    fn enter_tree(&mut self) {
        self.inside_tree = true;
        if !self.ready {
            if let Some(callback) = &self.ready_callback {
                callback.call(());
            }
            self.ready = true;
        }
        for child in &mut self.children {
            child.enter_tree();
        }
    }
    fn process_tree(&mut self, delta: f32) {
        if self.inside_tree && self.process_enabled {
            if let Some(callback) = &self.process_callback {
                callback.call(delta);
            }
            for child in &mut self.children {
                child.process_tree(delta);
            }
        }
    }
    fn set_tree_ready(&mut self, ready: bool) {
        self.ready = ready;
        self.inside_tree = ready;
        for child in &mut self.children {
            child.set_tree_ready(ready);
        }
    }
}

#[derive(Clone, Debug)]
struct MeshInstanceData {
    mesh: Arc<Mesh>,
    material: StandardMaterial3D,
}

pub struct MeshInstance3D(Node);
impl MeshInstance3D {
    pub fn new(name: impl Into<String>, mesh: Arc<Mesh>) -> Self {
        Self::with_material(name, mesh, StandardMaterial3D::default())
    }
    pub fn with_material(
        name: impl Into<String>,
        mesh: Arc<Mesh>,
        material: StandardMaterial3D,
    ) -> Self {
        let mut node = Node::with_transform(
            name,
            NodeTransform::ThreeD(Transform3D::IDENTITY),
            "MeshInstance3D",
        );
        node.mesh_instance = Some(MeshInstanceData { mesh, material });
        Self(node)
    }
    pub fn set_mesh(&mut self, mesh: Arc<Mesh>) {
        self.0.mesh_instance.as_mut().unwrap().mesh = mesh;
    }
    pub fn mesh(&self) -> &Arc<Mesh> {
        &self.0.mesh_instance.as_ref().unwrap().mesh
    }
    pub fn set_material(&mut self, material: StandardMaterial3D) {
        self.0.mesh_instance.as_mut().unwrap().material = material;
    }
    pub fn material(&self) -> StandardMaterial3D {
        self.0.mesh_instance.as_ref().unwrap().material
    }
    pub fn base(&self) -> &Node {
        &self.0
    }
    pub fn base_mut(&mut self) -> &mut Node {
        &mut self.0
    }
    pub fn into_node(self) -> Node {
        self.0
    }
}
impl From<MeshInstance3D> for Node {
    fn from(node: MeshInstance3D) -> Self {
        node.0
    }
}

pub struct Node2D(Node);
impl Node2D {
    pub fn new(name: impl Into<String>) -> Self {
        Self(Node::with_transform(
            name,
            NodeTransform::TwoD(Transform2D::IDENTITY),
            "Node2D",
        ))
    }
    pub fn position(&self) -> Vector2 {
        self.0.transform_2d().unwrap().origin
    }
    pub fn set_position(&mut self, position: Vector2) {
        let mut t = self.0.transform_2d().unwrap();
        t.origin = position;
        self.0.set_transform_2d(t);
    }
    pub fn base(&self) -> &Node {
        &self.0
    }
    pub fn base_mut(&mut self) -> &mut Node {
        &mut self.0
    }
    pub fn into_node(self) -> Node {
        self.0
    }
}
impl From<Node2D> for Node {
    fn from(node: Node2D) -> Self {
        node.0
    }
}

pub struct Node3D(Node);
impl Node3D {
    pub fn new(name: impl Into<String>) -> Self {
        Self(Node::with_transform(
            name,
            NodeTransform::ThreeD(Transform3D::IDENTITY),
            "Node3D",
        ))
    }
    pub fn position(&self) -> Vector3 {
        self.0.transform_3d().unwrap().origin
    }
    pub fn set_position(&mut self, position: Vector3) {
        let mut t = self.0.transform_3d().unwrap();
        t.origin = position;
        self.0.set_transform_3d(t);
    }
    pub fn base(&self) -> &Node {
        &self.0
    }
    pub fn base_mut(&mut self) -> &mut Node {
        &mut self.0
    }
    pub fn into_node(self) -> Node {
        self.0
    }
}
impl From<Node3D> for Node {
    fn from(node: Node3D) -> Self {
        node.0
    }
}

pub struct Control(Node);
impl Control {
    pub fn new(name: impl Into<String>, rect: Rect2) -> Self {
        Self(Node::with_transform(
            name,
            NodeTransform::Control(rect),
            "Control",
        ))
    }
    pub fn rect(&self) -> Rect2 {
        self.0.control_rect().unwrap()
    }
    pub fn set_rect(&mut self, rect: Rect2) {
        self.0.set_control_rect(rect);
    }
    pub fn base(&self) -> &Node {
        &self.0
    }
    pub fn base_mut(&mut self) -> &mut Node {
        &mut self.0
    }
    pub fn into_node(self) -> Node {
        self.0
    }
}
impl From<Control> for Node {
    fn from(node: Control) -> Self {
        node.0
    }
}

#[derive(Default)]
pub struct SceneTree {
    root: Option<Node>,
    active: bool,
}
impl SceneTree {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_root(&mut self, mut root: Node) -> Option<Node> {
        if self.active {
            root.enter_tree();
        }
        let mut previous = self.root.replace(root);
        if let Some(previous) = &mut previous {
            previous.set_tree_ready(false);
        }
        previous
    }
    pub fn root(&self) -> Option<&Node> {
        self.root.as_ref()
    }
    pub fn root_mut(&mut self) -> Option<&mut Node> {
        self.root.as_mut()
    }
    pub fn enter_tree(&mut self) {
        self.active = true;
        if let Some(root) = &mut self.root {
            root.enter_tree();
        }
    }
    pub fn process(&mut self, delta_seconds: f32) {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return;
        }
        if !self.active {
            return;
        }
        if let Some(root) = &mut self.root {
            root.process_tree(delta_seconds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Control, Node, Node2D, Node3D, NodeType, SceneTree, Variant};
    use crate::math::{Rect2, Vector2, Vector3};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn objects_have_unique_ids_and_metadata() {
        let mut object = super::Object::new();
        let other = super::Object::new();
        assert_ne!(object.instance_id(), other.instance_id());
        object.set_meta("health", Variant::Int(100));
        assert_eq!(object.get_meta("health"), Some(&Variant::Int(100)));
    }

    #[test]
    fn typed_nodes_keep_transforms_and_can_be_composed() {
        let mut root = Node::new("root");
        let mut actor = Node2D::new("actor");
        actor.set_position(Vector2::new(5.0, 8.0));
        assert_eq!(actor.position(), Vector2::new(5.0, 8.0));
        assert!(root.add_child(actor).is_ok());
        assert!(root.add_child(Node3D::new("mesh")).is_ok());
        assert!(
            root.add_child(Control::new(
                "panel",
                Rect2::new(Vector2::ZERO, Vector2::new(20.0, 10.0))
            ))
            .is_ok()
        );
        assert_eq!(
            root.find_child("actor").unwrap().node_type(),
            NodeType::Node2D
        );
        assert_eq!(
            root.find_child("mesh").unwrap().node_type(),
            NodeType::Node3D
        );
        assert_eq!(
            root.find_child("panel").unwrap().node_type(),
            NodeType::Control
        );
        assert!(root.find_child("actor").unwrap().transform_2d().is_some());
        assert_eq!(Node3D::new("p").position(), Vector3::ZERO);
    }

    #[test]
    fn scene_tree_runs_ready_once_and_processes_enabled_subtree() {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut root = Node::new("root");
        let ready_calls = Arc::clone(&calls);
        root.set_ready_callback(move |_| {
            ready_calls.fetch_add(1, Ordering::Relaxed);
        });
        let process_calls = Arc::clone(&calls);
        root.set_process_callback(move |delta| {
            if delta == 0.25 {
                process_calls.fetch_add(1, Ordering::Relaxed);
            }
        });
        let mut tree = SceneTree::new();
        tree.set_root(root);
        tree.enter_tree();
        tree.enter_tree();
        tree.process(0.25);
        tree.process(f32::NAN);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn engine_drives_scene_tree_ready_and_process_callbacks() {
        let process_calls = Arc::new(AtomicUsize::new(0));
        let ready_calls = Arc::new(AtomicUsize::new(0));
        let mut root = Node::new("root");
        let on_ready = Arc::clone(&ready_calls);
        root.set_ready_callback(move |_| {
            on_ready.fetch_add(1, Ordering::Relaxed);
        });
        let on_process = Arc::clone(&process_calls);
        root.set_process_callback(move |_| {
            on_process.fetch_add(1, Ordering::Relaxed);
        });

        let mut engine = crate::Engine::new(8, 8);
        engine.scene_tree_mut().set_root(root);
        engine.enter_scene_tree();
        engine.process(1.0 / 60.0);

        assert_eq!(ready_calls.load(Ordering::Relaxed), 1);
        assert_eq!(process_calls.load(Ordering::Relaxed), 1);
        assert!(engine.scene_tree().root().unwrap().is_inside_tree());
    }
}
