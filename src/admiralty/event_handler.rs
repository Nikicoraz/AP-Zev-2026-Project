use crate::admiralty::Admiralty;
use crate::admiralty::logging_helper::EMPTY_FIELDS;
use logging::{Fields, LogContext, Source, warn};
use messages::harness_prelude::Action;
use shared::ShipId;
use std::collections::BTreeMap;
use views::{Event, ShipStatus};

impl Admiralty {
    // TODO: Change to ValidatedAction
    pub(super) fn generate_events_from_actions(&mut self, id: ShipId, action: Action) -> BTreeMap<ShipId, Vec<Event>> {
        let mut ret: BTreeMap<ShipId, Vec<Event>> = BTreeMap::new();

        match action {
            Action::Move { to } => {
                if let ShipStatus::Afloat { position, moored, .. } = self.get_status_mut_or_panic(id) {
                    *position = to;
                    *moored = false; // If a moored ship moves it's not moored anymore
                }
                // No event for moving
            }

            Action::Moor { island } => {
                if let ShipStatus::Afloat { moored, .. } = self.get_status_mut_or_panic(id) {
                    *moored = true;
                }
                ret.entry(id).or_default().push(Event::Moored { island })
            }
            Action::AskClue => {
                // TODO: Ask the island for the clue, also save the clues in the ShipStatus and need to save the island-ship tuple. Maybe returned in advance_round
            }
            Action::Bombard { target } => {
                // TODO: find where the result of the action is stored??
                // TODO: Update the target health and maybe kill him
                let fired = Event::Fired { by: id, target };

                ret.entry(id).or_default().push(fired.clone());
                ret.entry(target).or_default().push(fired);
            }
            Action::ProposeAlliance { to } => {
                //TODO: Event of the proposal missing
            }
            Action::AcceptAlliance { proposer } => {
                // An alliance being formed is communicated to everyone
                ShipId::ALL.iter().for_each(|ship| {
                    ret.entry(*ship)
                        .or_default()
                        .push(Event::AllianceFormed { proposer, accepter: id })
                });
            }
            Action::BreakAlliance => {
                if let ShipStatus::Afloat { ally, .. } = self.get_status_or_panic(id) {
                    if let Some(ally) = ally {
                        // An alliance breaking is communicated to everyone
                        ShipId::ALL.iter().for_each(|ship| {
                            ret.entry(*ship)
                                .or_default()
                                .push(Event::AllianceBroken { by: id, with: *ally })
                        });
                    } else {
                        warn(
                            LogContext {
                                round: Some(self.round),
                                dir: None,
                                ship: Some(id),
                                source: Source::Admiralty,
                            },
                            Fields {
                                action: Some(Action::BreakAlliance.name()),
                                ..EMPTY_FIELDS
                            },
                            format!("Break alliance action validated but ship has no ally for ship {:?}", id),
                        );
                    }
                }
            }
            Action::Declare => {
                if let ShipStatus::Afloat { position, .. } = self.get_status_or_panic(id) {
                    ShipId::ALL.iter().for_each(|ship| {
                        ret.entry(*ship).or_default().push(Event::Declared {
                            ship: id,
                            cell: *position,
                        })
                    });
                }
            }
            Action::Hold => {}
            _ => {}
        }

        ret
    }
}
