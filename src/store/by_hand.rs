//! Whose the values of an entry are: the one place that knows what every change
//! of them means for it.

use serde::{Deserialize, Serialize};

use super::Entry;

/// Who the items, the title and the flags of an entry are from. The portion and
/// the added fat are apart, in values of their own. An entry has none when
/// nobody knows: one that an older version wrote, or that was never estimated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Whose {
    /// As the model found them.
    Found,
    /// The model has changed them since by a sentence of the user.
    Corrected,
    /// The user has changed something in them by hand.
    ByHand,
    /// Changed, by hand or by a sentence: nobody knows which.
    Changed,
}

impl Entry {
    /// Whose they are after a correction by a sentence. `has_lost_fat` when the
    /// fat that the user had added is one of the items now, or in them.
    pub(super) fn whose_after_sentence(&self, has_lost_fat: bool) -> Whose {
        // The part of the user is in the new values, which are a whole portion.
        if self.portion != 1.0 || has_lost_fat {
            return Whose::ByHand;
        }
        match self.whose {
            Some(Whose::Found | Whose::Corrected) => Whose::Corrected,
            Some(Whose::ByHand) => Whose::ByHand,
            Some(Whose::Changed) | None => Whose::Changed,
        }
    }

    /// Are there other values than a model gave, by the hand of the user? `None`
    /// when nobody can tell: some changes in older versions left no trace, and
    /// an entry that was copied or written without a photo and a note says
    /// nothing about where it came from.
    pub fn changed_by_hand(&self) -> Option<bool> {
        let analysis = self.analysis.as_ref()?;
        if analysis.photo.is_none() && analysis.note.is_empty() {
            return None;
        }
        if self.items.is_empty() {
            // There is nothing that could be changed.
            return Some(false);
        }
        if self.added_fat.is_some() || self.portion != 1.0 {
            return Some(true);
        }
        match self.whose? {
            Whose::Found | Whose::Corrected => Some(false),
            Whose::ByHand => Some(true),
            Whose::Changed => None,
        }
    }
}
