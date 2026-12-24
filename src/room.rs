//! How much memory one question about a period may take. Whoever has to keep
//! what the diary says, and not only its sums, counts it here: the container is
//! small, and a year can hold 600,000 different names.

use crate::error::AppError;

/// With the rest of the app and somebody's login it stays well under the
/// 64 MB of the container. An ordinary year, of 11,000 items with some thousand
/// names, takes 3 MB.
const MOST: usize = 20_000_000;

pub struct Room {
    /// `None` once something did not fit.
    left: Option<usize>,
}

impl Default for Room {
    fn default() -> Self {
        Self { left: Some(MOST) }
    }
}

impl Room {
    /// Is there room for so many bytes more? Once there is not, there is none
    /// for anything, and whoever asks keeps no more.
    pub fn take(&mut self, bytes: usize) -> bool {
        self.left = self.left.and_then(|left| left.checked_sub(bytes));
        self.left.is_some()
    }

    /// To be asked before anything is said about what was kept: it may not be
    /// all of it.
    pub fn check(&self) -> Result<(), AppError> {
        self.left.map(|_| ()).ok_or_else(|| {
            AppError::invalid("V tomhle období je moc různých jídel najednou. Zvol kratší.")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_did_not_fit_once_is_never_forgotten() {
        let mut room = Room::default();
        assert!(room.take(MOST - 1) && room.take(1) && room.check().is_ok());
        assert!(!room.take(1) && !room.take(0) && room.check().is_err());
    }
}
