use super::AppState;

pub enum UiAction {
    NextRound, // needed for debug, TODO delete later
}

impl AppState {
    pub fn apply(&mut self, action: &UiAction) {
        match action {
            UiAction::NextRound => self.advance_round(), // needed for debug, TODO delete later
        }
    }
}
