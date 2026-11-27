use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use std::sync::{Arc, Mutex};

use crate::math::{Color, Vector2, Vector3, Vector4};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Array<T>(Vec<T>);

impl<T> Array<T> {
    pub const fn new() -> Self {
        Self(Vec::new())
    }
    pub fn with_capacity(capacity: usize) -> Self {
        Self(Vec::with_capacity(capacity))
    }
    pub fn push(&mut self, value: T) {
        self.0.push(value);
    }
    pub fn pop(&mut self) -> Option<T> {
        self.0.pop()
    }
    pub fn get(&self, index: usize) -> Option<&T> {
        self.0.get(index)
    }
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.0.get_mut(index)
    }
    pub fn remove(&mut self, index: usize) -> T {
        self.0.remove(index)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.0.iter_mut()
    }
    pub fn into_vec(self) -> Vec<T> {
        self.0
    }
}

impl<T> From<Vec<T>> for Array<T> {
    fn from(values: Vec<T>) -> Self {
        Self(values)
    }
}
impl<T> From<Array<T>> for Vec<T> {
    fn from(values: Array<T>) -> Self {
        values.0
    }
}
impl<T> std::ops::Deref for Array<T> {
    type Target = [T];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<T> std::ops::DerefMut for Array<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl<T> IntoIterator for Array<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
impl<'a, T> IntoIterator for &'a Array<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dictionary<K: Eq + Hash, V>(HashMap<K, V>);

impl<K: Eq + Hash, V> Dictionary<K, V> {
    pub fn new() -> Self {
        Self(HashMap::new())
    }
    pub fn with_capacity(capacity: usize) -> Self {
        Self(HashMap::with_capacity(capacity))
    }
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.0.insert(key, value)
    }
    pub fn get<Q: ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq,
    {
        self.0.get(key)
    }
    pub fn get_mut<Q: ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq,
    {
        self.0.get_mut(key)
    }
    pub fn remove<Q: ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq,
    {
        self.0.remove(key)
    }
    pub fn contains_key<Q: ?Sized>(&self, key: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq,
    {
        self.0.contains_key(key)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> std::collections::hash_map::Iter<'_, K, V> {
        self.0.iter()
    }
}
impl<K: Eq + Hash, V> Default for Dictionary<K, V> {
    fn default() -> Self {
        Self::new()
    }
}
impl<K: Eq + Hash, V> IntoIterator for Dictionary<K, V> {
    type Item = (K, V);
    type IntoIter = std::collections::hash_map::IntoIter<K, V>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

pub type PackedByteArray = Vec<u8>;
pub type PackedInt32Array = Vec<i32>;
pub type PackedInt64Array = Vec<i64>;
pub type PackedFloat32Array = Vec<f32>;
pub type PackedFloat64Array = Vec<f64>;
pub type PackedStringArray = Vec<String>;
pub type PackedVector2Array = Vec<Vector2>;
pub type PackedVector3Array = Vec<Vector3>;
pub type PackedVector4Array = Vec<Vector4>;
pub type PackedColorArray = Vec<Color>;

pub struct Callable<Args, Output> {
    function: Arc<dyn Fn(Args) -> Output + Send + Sync + 'static>,
}

impl<Args, Output> Callable<Args, Output> {
    pub fn new(function: impl Fn(Args) -> Output + Send + Sync + 'static) -> Self {
        Self {
            function: Arc::new(function),
        }
    }
    pub fn call(&self, args: Args) -> Output {
        (self.function)(args)
    }
}
impl<Args, Output> Clone for Callable<Args, Output> {
    fn clone(&self) -> Self {
        Self {
            function: Arc::clone(&self.function),
        }
    }
}

impl<Args, Output> fmt::Debug for Callable<Args, Output> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Callable(..)")
    }
}

#[derive(Clone)]
pub struct Signal<T: Clone + Send + 'static> {
    listeners: Arc<Mutex<Vec<Arc<dyn Fn(T) + Send + Sync + 'static>>>>,
}

impl<T: Clone + Send + 'static> Signal<T> {
    pub fn new() -> Self {
        Self {
            listeners: Arc::new(Mutex::new(Vec::new())),
        }
    }
    pub fn connect(&self, listener: impl Fn(T) + Send + Sync + 'static) {
        self.listeners
            .lock()
            .expect("signal listener lock poisoned")
            .push(Arc::new(listener));
    }
    pub fn emit(&self, value: T) {
        let listeners = self
            .listeners
            .lock()
            .expect("signal listener lock poisoned")
            .clone();
        for listener in listeners {
            listener(value.clone());
        }
    }
    pub fn listener_count(&self) -> usize {
        self.listeners
            .lock()
            .expect("signal listener lock poisoned")
            .len()
    }
}
impl<T: Clone + Send + 'static> Default for Signal<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{Array, Callable, Dictionary, Signal};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn generic_array_and_dictionary_manage_values() {
        let mut array = Array::new();
        array.push(4);
        array.push(9);
        assert_eq!(array.remove(0), 4);
        let mut dictionary = Dictionary::new();
        dictionary.insert("score", 7);
        assert_eq!(dictionary.get("score"), Some(&7));
    }

    #[test]
    fn callable_and_signal_dispatch_events() {
        let callback = Callable::new(|value: i32| value * 2);
        assert_eq!(callback.call(6), 12);
        let total = Arc::new(AtomicUsize::new(0));
        let signal = Signal::new();
        let listener_total = Arc::clone(&total);
        signal.connect(move |value: usize| {
            listener_total.fetch_add(value, Ordering::Relaxed);
        });
        signal.emit(3);
        signal.emit(4);
        assert_eq!(total.load(Ordering::Relaxed), 7);
        assert_eq!(signal.listener_count(), 1);
    }
}
