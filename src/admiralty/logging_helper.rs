use crate::admiralty::Admiralty;
use logging::Fields;
use messages::harness_prelude::Action;
use shared::ShipId;
use views::ShipStatus;

pub const EMPTY_FIELDS: Fields = Fields {
    action: None,
    island: None,
    cell: None,
    other_ship: None,
    reason: None,
    rejection: None,
    response: None,
};

// TODO: rejection string is not set
pub fn fields_from_action(action: &Action, ship: ShipId, admiralty: &Admiralty) -> Fields {
    let with_action = Fields {
        action: Some(action.name()),
        ..EMPTY_FIELDS
    };

    match action {
        Action::Move { to } => Fields {
            cell: Some((to.q, to.r)),
            ..with_action
        },
        Action::Moor { island } => Fields {
            island: Some(island.0),
            ..with_action
        },
        Action::AskClue => with_action,
        Action::Bombard { target } => Fields {
            other_ship: Some(target.0),
            ..with_action
        },
        Action::ProposeAlliance { to } => Fields {
            other_ship: Some(to.0),
            ..with_action
        },
        Action::AcceptAlliance { proposer } => Fields {
            other_ship: Some(proposer.0),
            ..with_action
        },
        Action::BreakAlliance => Fields {
            other_ship: match admiralty.statuses.get(&ship).expect("Ship does not exist") {
                ShipStatus::Afloat { ally, .. } => ally.map(|x| x.0),
                ShipStatus::Sunk { .. } => None,
            },
            ..with_action
        },
        Action::Declare => Fields {
            cell: match admiralty.statuses.get(&ship).expect("Ship does not exist") {
                ShipStatus::Afloat { position, .. } => Some((position.q, position.r)),
                _ => None,
            },
            ..with_action
        },
        Action::Hold => with_action,
        _ => with_action,
    }
}
