//! Did the user change the values of an entry? Nothing in the database says
//! so; it follows from other things, and not always.

use super::{Entry, State};

/// Of an entry that was filled by its first estimate and nothing else.
const FILLED_ONCE: (i64, i64) = (1, 2);
/// Of one that was then corrected by a sentence and nothing else.
const CORRECTED_ONCE: (i64, i64) = (2, 4);

impl Entry {
    /// Are there other values than a model gave, by the hand of the user? `None`
    /// when nobody can tell: moving an entry to another day leaves the same
    /// trace as some of the changes of its values, and one that was copied or
    /// written without a photo and a note says nothing about where it came from.
    pub fn changed_by_hand(&self) -> Option<bool> {
        let analysis = self.analysis.as_ref()?;
        if analysis.photo.is_none() && analysis.note.is_empty() {
            return None;
        }
        if analysis.state != State::Done {
            // Values may be there from before; without them there is nothing
            // that could be changed.
            return self.items.is_empty().then_some(false);
        }
        // A model always says how sure it is, and what a correction replaced
        // is forgotten when somebody writes over the result.
        let is_written = self.confidence.is_none();
        let is_written_over = analysis.correction.is_some() && self.before_correction.is_none();
        if is_written || is_written_over || self.added_fat.is_some() || self.portion != 1.0 {
            return Some(true);
        }
        let expected = match &self.before_correction {
            None => FILLED_ONCE,
            Some(_) => CORRECTED_ONCE,
        };
        ((analysis.attempt, self.revision) == expected).then_some(false)
    }
}
