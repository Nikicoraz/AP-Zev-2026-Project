// remove these upon completion
#![allow(dead_code)]
#![allow(clippy::unused_self)]
#![allow(clippy::match_same_arms)]

use clues::Clue;
use geometry::Map;
use islandtrait::island::IslandResponse;
use messages::harness_prelude::{
    Action, AdmiraltyToShip, CommsOutcome, Delivered, EndReason, Letter, Outcome, ShipChannelManager,
    ShipMessageManager, ShipToAdmiralty,
};
use shared::{IslandId, Params, Round, Seed, ShipId, TurnToken};
use shiptrait::ship_trait::ShipTrait;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use views::{Event, Rejection, ShipView};

struct WelcomeInfo<T> {
    ship: ShipId,
    roster: Vec<ShipId>,
    params: Params,
    map: T,
    weather_seed: Seed,
}

#[derive(Debug, Default)]
struct Memory {
    /// Every Clue an Island answered with
    island_clues: BTreeMap<IslandId, BTreeSet<Clue>>,
    /// Clues gathered from sank ships
    ship_clues: BTreeMap<ShipId, BTreeSet<Clue>>,
    /// Letter received
    letters: Vec<Delivered>,
    /// What this Ship was told happened in the last round
    last_events: Vec<Event>,
    /// Why the last submission was refused, if it was
    last_rejection: Option<Rejection>,
}

pub struct Ship<T: Map + Clone + PartialEq + Send> {
    channel_manager: ShipChannelManager<T>,
    memory: Memory,
    welcome: Option<WelcomeInfo<T>>,
}

impl<T: Map + Clone + PartialEq + Send> ShipTrait<T> for Ship<T> {
    fn new(channel: ShipChannelManager<T>) -> Self {
        Self {
            channel_manager: channel,
            memory: Memory::default(),
            welcome: None,
        }
    }

    fn run(&mut self) {
        loop {
            let message = match self.channel_manager.receive_from_admiralty() {
                CommsOutcome::Success(Some(message)) => message,
                CommsOutcome::TimeOut => continue,
                CommsOutcome::Success(None) | CommsOutcome::Full | CommsOutcome::NonExistent => return,
            };
            if self.handle(message).is_break() {
                return;
            }
        }
    }
}

impl<T: Map + Clone + PartialEq + Send> Ship<T> {
    fn handle(&mut self, message: AdmiraltyToShip<T>) -> ControlFlow<()> {
        match message {
            AdmiraltyToShip::Welcome {
                ship,
                roster,
                params,
                map,
                weather_seed,
            } => {
                self.on_welcome(WelcomeInfo {
                    ship,
                    roster,
                    params,
                    map,
                    weather_seed,
                });
                ControlFlow::Continue(())
            }
            AdmiraltyToShip::RoundOpen {
                round,
                deadline_ms,
                view,
                token,
            } => self.on_round_open(round, deadline_ms, &view, token),
            AdmiraltyToShip::RoundResult {
                round,
                events,
                inbox,
                rejected,
            } => {
                self.on_round_result(round, &events, inbox, rejected);
                ControlFlow::Continue(())
            }
            AdmiraltyToShip::GameOver { round, reason, outcome } => {
                self.on_game_over(round, reason, outcome.as_ref());
                ControlFlow::Break(())
            }
        }
    }

    fn on_welcome(&mut self, welcome: WelcomeInfo<T>) {
        self.welcome = Some(welcome);
    }

    fn on_round_open(&mut self, round: Round, deadline_ms: u32, view: &ShipView, token: TurnToken) -> ControlFlow<()> {
        let (action, outbox) = if self.welcome.is_some() {
            self.decide(round, deadline_ms, view)
        } else {
            // round was opened before welcome (???)
            (Action::Hold, Vec::new())
        };

        self.submit(ShipToAdmiralty::Submit {
            round,
            token,
            action,
            outbox,
        })
    }

    fn on_round_result(
        &mut self,
        _round: Round,
        events: &Vec<Event>,
        _inbox: Vec<Delivered>,
        rejected: Option<Rejection>,
    ) {
        if let Some(_rejection) = rejected {
            // yikes
        }
        for event in events {
            self.remember(event);
        }
    }
    fn on_game_over(&mut self, _round: Round, _reason: EndReason, _outcome: Option<&Outcome>) {}

    // Brain of the ship, returns which action to perform and letters to send
    fn decide(&mut self, _round: Round, _deadline_ms: u32, _view: &ShipView) -> (Action, Vec<Letter>) {
        (Action::Hold, Vec::new())
    }

    fn submit(&mut self, submission: ShipToAdmiralty) -> ControlFlow<()> {
        match self.channel_manager.send_to_admiralty(submission) {
            CommsOutcome::Success(_) | CommsOutcome::Full | CommsOutcome::TimeOut => ControlFlow::Continue(()),
            CommsOutcome::NonExistent => ControlFlow::Break(()),
        }
    }

    fn remember(&mut self, event: &Event) {
        let memory = &mut self.memory;

        match event {
            Event::Answered {
                island,
                answer: IslandResponse::Respond(clue),
            } => {
                memory.island_clues.entry(*island).or_default().insert(*clue);
            }
            Event::Inherited { from, clues } => {
                for clue in clues {
                    memory.ship_clues.entry(*from).or_default().insert(*clue);
                }
            }
            Event::AllianceFormed { .. } => {}
            Event::AllianceBroken { .. } => {}
            Event::Declared { .. } => {}
            _ => {}
        }
    }
}
