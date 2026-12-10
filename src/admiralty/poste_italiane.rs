use logging::{LogContext, Source, relayed};
use messages::harness_prelude::{Delivered, Letter, Relayed};
use shared::{Round, ShipId};
use std::collections::BTreeMap;

pub struct PosteItaliane {
    vault: BTreeMap<ShipId, Vec<Delivered>>,

    // A record of all the relayed letters that should be used by the cartographer??
    history: Vec<Relayed>,
}

impl PosteItaliane {
    pub fn new() -> PosteItaliane {
        PosteItaliane {
            vault: BTreeMap::new(),
            history: Vec::new(),
        }
    }
    pub fn add_letter(&mut self, from: ShipId, round: Round, letter: Letter) {
        self.record_letter(from, round, letter.clone());

        self.vault
            .entry(letter.to)
            .or_insert(Vec::new())
            .push(PosteItaliane::letter_to_delivered(from, round, letter));
    }

    pub fn get_letters(&mut self, ship: ShipId) -> Vec<Delivered> {
        self.vault.remove(&ship).unwrap_or(Vec::new())
    }

    pub fn get_history(&self) -> impl Iterator<Item = &Relayed> {
        self.history.iter()
    }

    fn record_letter(&mut self, from: ShipId, round: Round, letter: Letter) {
        relayed(LogContext::new(Source::Admiralty), from, letter.to, &letter.text);

        self.history.push(Relayed {
            round,
            from,
            clues: letter.clues,
            to: letter.to,
            text: letter.text,
        })
    }

    fn letter_to_delivered(from: ShipId, round: Round, letter: Letter) -> Delivered {
        Delivered {
            from,
            round,
            clues: letter.clues,
            text: letter.text,
        }
    }
}
