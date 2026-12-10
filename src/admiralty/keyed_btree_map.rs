use shared::ShipId;
use std::collections::BTreeMap;
use std::fmt::Debug;
use views::KeyedSource;

#[derive(Debug)]
pub struct KeyedBTreeMap<K, V> {
    inner: BTreeMap<K, V>,
}

impl<K, V> KeyedBTreeMap<K, V> {
    pub fn new() -> Self {
        Self { inner: BTreeMap::new() }
    }

    pub fn get_map(&self) -> &BTreeMap<K, V> {
        &self.inner
    }

    pub fn get_map_mut(&mut self) -> &mut BTreeMap<K, V> {
        &mut self.inner
    }

    pub fn take_map(self) -> BTreeMap<K, V> {
        self.inner
    }
}

impl<V: Send + Debug> KeyedSource for KeyedBTreeMap<ShipId, Option<V>> {
    type Key = ShipId;
    type Value = Option<V>;

    fn iter(&self) -> Box<dyn Iterator<Item = (Self::Key, &Self::Value)> + '_> {
        Box::new(self.inner.iter().map(|(k, v)| (*k, v)))
    }

    fn get(&self, key: Self::Key) -> &Self::Value {
        if let Some(internal) = self.inner.get(&key) {
            internal
        } else {
            &None
        }
    }
}
