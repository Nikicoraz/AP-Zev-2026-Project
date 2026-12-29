//! This module handles all things regarding [`Letter`]s between ships

use logging::{LogContext, Source, relayed};
use messages::harness_prelude::{Delivered, Letter, MAX_CHARACTERS, MAX_CLUES, MAX_LETTERS, Relayed};
use shared::{Round, ShipId};
use std::collections::BTreeMap;
use views::MailRefused;

pub struct MailRelay {
    vault: BTreeMap<ShipId, Vec<Delivered>>,

    // A record of all the relayed letters that should be used by the cartographer??
    history: Vec<Relayed>,
}

impl MailRelay {
    pub fn new() -> MailRelay {
        MailRelay {
            vault: BTreeMap::new(),
            history: Vec::new(),
        }
    }

    pub fn add_letter_vec(&mut self, from: ShipId, round: Round, letters: Vec<Letter>) -> Result<(), MailRefused> {
        if letters.len() > MAX_LETTERS {
            return Err(MailRefused::TooMuchMessages);
        }

        for letter in letters {
            self.add_letter(from, round, letter)?;
        }
        Ok(())
    }

    fn add_letter(&mut self, from: ShipId, round: Round, letter: Letter) -> Result<(), MailRefused> {
        if letter.clues.len() > MAX_CLUES {
            return Err(MailRefused::TooMuchClues);
        }

        if letter.text.len() > MAX_CHARACTERS {
            return Err(MailRefused::TooMuchCharacters);
        }

        self.vault
            .entry(letter.to)
            .or_default()
            .push(MailRelay::letter_to_delivered(from, round, letter));

        Ok(())
    }

    pub fn get_letters(&mut self, ship: ShipId) -> Vec<Delivered> {
        let letters = self.vault.remove(&ship);

        // Letters get logged as relayed only once they actually get delivered
        if let Some(letters) = &letters {
            for letter in letters {
                self.record_letter(ship, letter.round, letter.clone());
            }
        }

        letters.unwrap_or_default()
    }

    // Maybe not used??
    pub fn get_history(&self) -> impl Iterator<Item = &Relayed> {
        self.history.iter()
    }

    fn record_letter(&mut self, to: ShipId, round: Round, letter: Delivered) {
        relayed(LogContext::new(Source::Admiralty), letter.from, to, &letter.text);

        self.history.push(Relayed {
            from: letter.from,
            clues: letter.clues,
            text: letter.text,
            round,
            to,
        });
    }

    fn letter_to_delivered(from: ShipId, round: Round, letter: Letter) -> Delivered {
        Delivered {
            clues: letter.clues,
            text: letter.text,
            from,
            round,
        }
    }
}
