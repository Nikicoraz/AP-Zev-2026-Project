use geometry::Cell;
use std::cmp::Ordering;

#[derive(Debug, Clone)]
pub(super) struct ScoredCell {
    pub inner: Cell,
    pub value: usize,
    pub from: Option<Box<ScoredCell>>,
}

impl Eq for ScoredCell {}

impl PartialEq<Self> for ScoredCell {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}

impl PartialOrd<Self> for ScoredCell {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScoredCell {
    fn cmp(&self, other: &Self) -> Ordering {
        self.value.cmp(&other.value)
    }
}
