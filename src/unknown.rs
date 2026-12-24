//! What is in food though nobody knows its values. It is in no sum, so
//! whatever has some must say that it is not complete.

use serde::{Deserialize, Serialize};

use crate::nutrition::{Item, MAX_ITEMS, MAX_NAME_CHARS, checked_name};
use crate::text::{food_key, tidy_within};

/// For what a model names beyond the most names.
const THE_REST: &str = "další suroviny";

/// Names, nearly the same ones only once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Unknown(Vec<String>);

impl Unknown {
    /// As the user gives them. The error is a Czech sentence.
    pub fn checked(names: &[String]) -> Result<Self, String> {
        if names.len() > MAX_ITEMS {
            return Err(format!("Neznámých surovin může být nejvýš {MAX_ITEMS}."));
        }
        let names = names.iter().map(|name| checked_name(name));
        Ok(Self::of(names.collect::<Result<Vec<_>, _>>()?))
    }

    /// As a model gives them: nothing is refused, and nothing gets lost
    /// without a word.
    pub fn read(names: impl IntoIterator<Item = String>) -> Self {
        let names = names.into_iter();
        let names = names.map(|name| tidy_within(&name, MAX_NAME_CHARS));
        let Self(mut names) = Self::of(names.filter(|name| !name.is_empty()));
        if names.len() > MAX_ITEMS {
            names.truncate(MAX_ITEMS - 1);
            names.push(THE_REST.to_owned());
        }
        Self(names)
    }

    fn of(names: impl IntoIterator<Item = String>) -> Self {
        let mut different: Vec<String> = Vec::new();
        for name in names {
            if !different.iter().any(|known| is_same(known, &name)) {
                different.push(name);
            }
        }
        Self(different)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn names(&self) -> &[String] {
        &self.0
    }

    /// What is left when `old` items became `new`: whatever is among them now
    /// is known.
    pub fn after(&self, old: &[Item], new: &[Item]) -> Self {
        let has = |items: &[Item], name: &str| items.iter().any(|item| is_same(&item.name, name));
        let left = self
            .0
            .iter()
            .filter(|name| has(old, name) || !has(new, name));
        Self(left.cloned().collect())
    }
}

fn is_same(a: &str, b: &str) -> bool {
    let key = food_key(a);
    a == b || (!key.is_empty() && key == food_key(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nutrition::{RawValues, Values};

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn names_of_people_are_checked_and_those_of_a_model_kept() {
        let checked = Unknown::checked(&names(&[" chilli  olej ", "Chilli olej", "pasta"]));
        assert_eq!(checked, Ok(Unknown(names(&["chilli olej", "pasta"]))));
        assert!(Unknown::checked(&names(&[""])).is_err());
        assert!(Unknown::checked(&names(&[&"a".repeat(101)])).is_err());
        assert!(Unknown::checked(&vec!["a".to_owned(); 31]).is_err());

        let many = (0..40).map(|n| format!("pasta číslo {n}"));
        let read = Unknown::read(many.chain([String::new(), "a".repeat(200)]));
        assert_eq!(read.names().len(), MAX_ITEMS);
        assert_eq!(read.names().last().map(String::as_str), Some(THE_REST));
        assert_eq!(
            Unknown::read(["a".repeat(200)]).names()[0].chars().count(),
            100
        );
    }

    #[test]
    fn what_became_an_item_is_not_unknown() {
        let item = |name: &str| {
            let values: RawValues = Values::default().of_grams(100.0);
            Item::checked(name, 10.0, &values).expect("an item")
        };
        let unknown = Unknown(names(&["chilli olej", "pasta"]));
        let (rice, oil) = (item("rýže"), item("Chilli olej"));
        let old = [rice.clone()];
        assert_eq!(unknown.after(&old, &old), unknown);
        let left = unknown.after(&old, &[rice.clone(), oil.clone()]);
        assert_eq!(left.names(), ["pasta"]);
        // There were both before: the other one is still unknown.
        let old = [rice, oil];
        assert_eq!(unknown.after(&old, &old), unknown);
    }
}
