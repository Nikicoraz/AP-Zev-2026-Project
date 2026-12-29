//! Logging for the admiralty

use conformance::Chart;
use logging::Fields;
use messages::harness_prelude::Action;
use shared::ShipId;
use views::{Rejection, ShipStatus};

pub const EMPTY_FIELDS: Fields = Fields {
    action: None,
    island: None,
    cell: None,
    other_ship: None,
    reason: None,
    rejection: None,
    response: None,
};

fn rejection_to_string(rejection: Rejection) -> &'static str {
    match rejection {
        Rejection::NotANeighbour => "Not a neighbour",
        Rejection::OutsideArchipelago => "Outside archipelago",
        Rejection::CellIsLand => "Cell is land",
        Rejection::CellOccupied => "Cell occupied",
        Rejection::AgainstTheWind => "Against the wind",
        Rejection::NotMoored => "Not moored",
        Rejection::OutOfRange => "Out of range",
        Rejection::NotVisible => "Not visible",
        Rejection::AlreadyAllied { .. } => "Already allied",
        Rejection::NotAllied => "Not allied",
        Rejection::TargetHasSunk => "Target has sunk",
        Rejection::NoBerth => "No berth",
        Rejection::NoSuchProposal => "No such proposal",
        Rejection::IslandRefused => "Island refused",
        Rejection::MailRefused => "Mail refused",
        Rejection::RoundError => "Round error",
    }
}

/// Can panic if the [`ShipId`] does not have a view inside the [`Chart`]
pub fn fields_from_action(action: Action, ship: ShipId, rejection: Rejection, chart: &impl Chart) -> Fields {
    let with_action = Fields {
        action: Some(action.name()),
        rejection: Some(rejection_to_string(rejection)),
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
            other_ship: match chart.view_for(ship).expect("Ship does not have view").ship_status {
                ShipStatus::Afloat { ally, .. } => ally.map(|x| x.0),
                ShipStatus::Sunk { .. } => None,
            },
            ..with_action
        },
        Action::Declare => Fields {
            cell: match chart.view_for(ship).expect("Ship does not have view").ship_status {
                ShipStatus::Afloat { position, .. } => Some((position.q, position.r)),
                ShipStatus::Sunk { .. } => None,
            },
            ..with_action
        },
        // Hold + AskClue
        _ => with_action,
    }
}
