//! A number that there is at most one of a day, as another device may have
//! left it meanwhile.

use serde::Deserialize;

/// The number of a day that the page knew when the user changed it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(from = "Option<f64>")]
pub enum Known {
    /// The page did not say.
    #[default]
    Untold,
    Nothing,
    Number(f64),
}

impl From<Option<f64>> for Known {
    fn from(number: Option<f64>) -> Self {
        number.map_or(Self::Nothing, Self::Number)
    }
}

/// Something else is stored than the page knew, and also than it wants.
#[derive(Debug, PartialEq)]
pub(super) struct Changed;

impl Known {
    /// Is there anything to do to have `wanted` where `stored` is? Without the
    /// word of the page always.
    pub(super) fn replaces(
        self,
        stored: Option<f64>,
        wanted: Option<f64>,
    ) -> Result<bool, Changed> {
        let known = match self {
            Self::Untold => return Ok(true),
            Self::Nothing => None,
            Self::Number(number) => Some(crate::nutrition::tenths(number)),
        };
        if stored == wanted {
            Ok(false)
        } else if stored == known {
            Ok(true)
        } else {
            Err(Changed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_page_knew_is_replaced() {
        let (one, other) = (Some(82.5), Some(83.0));
        for (known, stored, wanted, expected) in [
            (Known::Untold, one, other, Ok(true)),
            (Known::Untold, one, one, Ok(true)),
            (Known::Nothing, None, one, Ok(true)),
            (Known::Nothing, one, one, Ok(false)),
            (Known::Nothing, one, None, Err(Changed)),
            (Known::Number(82.52), one, other, Ok(true)),
            (Known::Number(82.5), one, None, Ok(true)),
            (Known::Number(82.5), None, None, Ok(false)),
            (Known::Number(82.5), None, other, Err(Changed)),
            (Known::Number(82.5), Some(81.0), other, Err(Changed)),
        ] {
            let result = known.replaces(stored, wanted);
            assert_eq!(result, expected, "{known:?} {stored:?} {wanted:?}");
        }
    }
}
