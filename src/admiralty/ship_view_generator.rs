use crate::admiralty::Admiralty;
use crate::admiralty::keyed_btree_map::KeyedBTreeMap;
use geometry::Cell;
use shared::ShipId;
use views::ShipView;

impl Admiralty {
    pub(super) fn generate_ship_view(&self, id: ShipId) -> ShipView {
        // TODO: Add logic to check which ships are visible from the ship
        let mut position = KeyedBTreeMap::new();
        position.get_map_mut().insert(id, Some(Cell { q: 0, r: 0 }));

        ShipView {
            ship_status: self.statuses.get(&id).expect("Ship status was lost").clone(),
            ship_position: Box::new(position),
        }
    }
}
