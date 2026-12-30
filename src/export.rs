//! The diary as a table for Excel or as JSON, written part by part.

use jiff::civil::Date;
use serde::Serialize;
use serde_json::json;

use crate::barcode::Barcode;
use crate::error::AppError;
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, Origin, Unit, Values, total};
use crate::recipe::Yield;
use crate::store::{About, Entry, EntryPlace, OwnMeal, SharedStore, Trouble, Waist};
use crate::unknown::Unknown;

/// How many entries or troubles are in memory at once.
const PART: u32 = 50;

const HEADER: &str = "Den;Čas;Druh jídla;Jídlo;Položka;Množství;Energie (kcal);\
    Bílkoviny (g);Sacharidy (g);Tuky (g);Tuky – horní odhad (g);Vláknina (g);\
    Potíže;Síla potíží;Potíže po (h);Poznámka k potížím;\
    Jednotka;Zdroj hodnot;Čárový kód;Pas (cm);\
    Nasycené tuky (g);Cukry (g);Sůl (g)\r\n";
/// The cells after that of the waist.
const DETAILS: usize = 3;

/// Their licence wants it wherever their data go.
pub const CREDIT: &str = "Hodnoty se zdrojem open_food_facts jsou z databáze Open Food Facts \
    (https://openfoodfacts.org) pod licencí ODbL 1.0 \
    (https://opendatacommons.org/licenses/odbl/1-0/).";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Json,
}

/// An export on its way: every part is read when the last one is sent.
pub struct Export {
    store: SharedStore,
    user: i64,
    from: Date,
    to: Date,
    format: Format,
    progress: Progress,
}

enum Progress {
    Beginning,
    /// After the entry that was written last.
    After(EntryPlace),
    /// In the troubles without a meal, after the last one that was written.
    Troubles(Option<Trouble>),
    End,
}

#[derive(Serialize)]
struct JsonEntry<'a> {
    date: Date,
    time: Clock,
    meal: Meal,
    title: &'a str,
    note: Option<&'a str>,
    items: &'a [Item],
    /// In it besides the items, with values that nobody knows.
    unknown: &'a Unknown,
    totals: Values,
    /// `null` when nobody knows.
    flags: Option<&'a Flags>,
    trouble: Option<&'a About>,
}

#[derive(Serialize)]
struct JsonTrouble<'a> {
    date: Date,
    time: Clock,
    strength: Option<u8>,
    note: &'a str,
}

#[derive(Serialize)]
struct JsonMeal<'a> {
    title: &'a str,
    flags: Option<&'a Flags>,
    items: &'a [Item],
    unknown: &'a Unknown,
    totals: Values,
    #[serde(flatten)]
    food: Yield,
    per_portion: Values,
    per_100: Option<Values>,
}

impl<'a> From<&'a OwnMeal> for JsonMeal<'a> {
    fn from(meal: &'a OwnMeal) -> Self {
        Self {
            title: &meal.title,
            flags: meal.flags.as_ref(),
            items: &meal.items,
            unknown: &meal.unknown,
            totals: meal.totals,
            food: meal.food,
            per_portion: meal.per_portion,
            per_100: meal.per_100,
        }
    }
}

impl Export {
    pub fn new(store: SharedStore, user: i64, from: Date, to: Date, format: Format) -> Self {
        Self {
            store,
            user,
            from,
            to,
            format,
            progress: Progress::Beginning,
        }
    }

    pub fn is_complete(&self) -> bool {
        matches!(self.progress, Progress::End)
    }

    /// The next part, `None` after the last one.
    pub fn next_part(&mut self) -> Result<Option<String>, AppError> {
        let (mut part, after) = match &self.progress {
            Progress::Beginning => (self.beginning(), None),
            Progress::After(place) => (String::new(), Some(*place)),
            Progress::Troubles(after) => {
                let after = after.clone();
                return self.next_troubles(after.as_ref()).map(Some);
            }
            Progress::End => return Ok(None),
        };
        let mut first = after.is_none();
        let entries = self
            .store
            .lock()?
            .entries(self.user, self.from, self.to, after, PART)?;
        for entry in &entries {
            match self.format {
                Format::Csv => write_rows(&mut part, entry),
                Format::Json => {
                    part.push_str(if first { "\n" } else { ",\n" });
                    part.push_str(&to_json(entry)?);
                }
            }
            first = false;
        }
        let full = entries.len() == PART as usize;
        self.progress = match entries.last() {
            Some(last) if full => Progress::After(last.into()),
            _ => {
                if self.format == Format::Json {
                    part.push_str("\n],\"weights\":[");
                    part.push_str(&self.weights()?);
                    part.push_str("],\"waists\":[");
                    part.push_str(&self.waists()?.join(","));
                    part.push_str("],\"troubles\":[");
                }
                Progress::Troubles(None)
            }
        };
        Ok(Some(part))
    }

    fn next_troubles(&mut self, after: Option<&Trouble>) -> Result<String, AppError> {
        let mut part = String::new();
        let mut first = after.is_none();
        let mut troubles = self
            .store
            .lock()?
            .troubles_without_meal(self.user, self.from, self.to, after, PART)?;
        for trouble in &troubles {
            match self.format {
                Format::Csv => {
                    part.push_str(&format!("{};{};;;;;;;;;;", trouble.date, trouble.time));
                    part.push_str(&trouble_cells(Some(&trouble.about)));
                    part.push_str(&source_cells(None));
                }
                Format::Json => {
                    part.push_str(if first { "\n" } else { ",\n" });
                    let trouble = JsonTrouble {
                        date: trouble.date,
                        time: trouble.time,
                        strength: trouble.about.strength,
                        note: &trouble.about.note,
                    };
                    part.push_str(&serde_json::to_string(&trouble).map_err(AppError::internal)?);
                }
            }
            first = false;
        }
        let full = troubles.len() == PART as usize;
        self.progress = match troubles.pop() {
            Some(last) if full => Progress::Troubles(Some(last)),
            _ => {
                match self.format {
                    Format::Csv => part.extend(self.waists()?),
                    Format::Json => {
                        part.push_str("\n],\"own_meals\":[");
                        part.push_str(&self.own_meals()?);
                        part.push_str("]}\n");
                    }
                }
                Progress::End
            }
        };
        Ok(part)
    }

    /// Of no period. There are only so many of them.
    fn own_meals(&self) -> Result<String, AppError> {
        let meals = self.store.lock()?.meals(self.user)?;
        let meals = meals
            .iter()
            .map(|meal| serde_json::to_string(&JsonMeal::from(meal)));
        let meals = meals.collect::<Result<Vec<_>, _>>();
        Ok(meals.map_err(AppError::internal)?.join(","))
    }

    /// One a day at most, so all of them fit in memory.
    fn weights(&self) -> Result<String, AppError> {
        let store = self.store.lock()?;
        let weights = store.weights(self.user, self.from, self.to)?;
        let weights: Result<Vec<_>, _> = weights.iter().map(serde_json::to_string).collect();
        Ok(weights.map_err(AppError::internal)?.join(","))
    }

    /// Each as an object, or as a row of its own with only the day and its cell.
    /// Also one a day at most.
    fn waists(&self) -> Result<Vec<String>, AppError> {
        let waists = self.store.lock()?.waists(self.user, self.from, self.to)?;
        let empty = ";".repeat(HEADER.matches(';').count() - DETAILS);
        let after = ";".repeat(DETAILS);
        let waists = waists
            .iter()
            .map(|Waist { date, cm, .. }| match self.format {
                Format::Csv => format!("{date}{empty}{}{after}\r\n", decimal(*cm)),
                Format::Json => json!({ "date": date, "cm": cm }).to_string(),
            });
        Ok(waists.collect())
    }

    fn beginning(&self) -> String {
        match self.format {
            // With the byte order mark Excel reads the file as UTF-8.
            Format::Csv => format!("\u{feff}{HEADER}"),
            Format::Json => format!(
                "{{\"from\":{},\"to\":{},\"open_food_facts\":{},\"entries\":[",
                json!(self.from),
                json!(self.to),
                json!(CREDIT)
            ),
        }
    }
}

fn to_json(entry: &Entry) -> Result<String, AppError> {
    let note = entry
        .analysis
        .as_ref()
        .map(|analysis| analysis.note.as_str());
    serde_json::to_string(&JsonEntry {
        date: entry.when.date(),
        time: entry.when.time(),
        meal: entry.when.meal(),
        title: &entry.title,
        note: note.filter(|note| !note.is_empty()),
        items: &entry.items,
        unknown: &entry.unknown,
        totals: total(&entry.items),
        flags: entry.flags.as_ref(),
        trouble: entry.trouble.as_ref().map(|trouble| &trouble.about),
    })
    .map_err(AppError::internal)
}

/// One row for each item; an entry without items has one with empty cells,
/// so that it is not missed, and so has whatever is unknown in it.
fn write_rows(out: &mut String, entry: &Entry) {
    let when = &entry.when;
    let start = [
        when.date().to_string(),
        when.time().to_string(),
        when.meal().czech().to_owned(),
        cell(&entry.title),
    ]
    .join(";");
    let trouble = trouble_cells(entry.trouble.as_ref().map(|trouble| &trouble.about));
    if entry.items.is_empty() {
        out.push_str(&start);
        out.push_str(";;;;;;;;");
        out.push_str(&trouble);
        out.push_str(&source_cells(None));
    }
    for item in &entry.items {
        let values = &item.values;
        out.push_str(&start);
        out.push(';');
        out.push_str(&cell(&item.name));
        for number in [
            item.grams,
            values.kcal,
            values.protein,
            values.carbs,
            values.fat,
            values.fat_high,
            values.fiber,
        ] {
            out.push(';');
            out.push_str(&decimal(number));
        }
        out.push_str(&trouble);
        out.push_str(&source_cells(Some(item)));
    }
    for name in entry.unknown.names() {
        out.push_str(&start);
        out.push(';');
        out.push_str(&cell(name));
        out.push_str(";;;;;;;");
        out.push_str(&trouble);
        out.push_str(&source_cells(None));
    }
}

/// Cells of a row with the separator before them.
fn trouble_cells(trouble: Option<&About>) -> String {
    let Some(about) = trouble else {
        return ";;;;".to_owned();
    };
    let strength = about.strength.map(|n| n.to_string()).unwrap_or_default();
    let hours = about.hours.map(decimal);
    let hours = hours.unwrap_or_default();
    format!(";ano;{strength};{hours};{}", cell(&about.note))
}

/// The last cells of a row that has no waist, with its end.
fn source_cells(item: Option<&Item>) -> String {
    let Some(item) = item else {
        return format!(";;;;{}\r\n", ";".repeat(DETAILS));
    };
    let unit = match item.unit {
        Unit::G => "g",
        Unit::Ml => "ml",
    };
    let source = match item.source {
        None => "",
        Some(Origin::OwnFood) => "vlastní potravina",
        Some(Origin::OpenFoodFacts) => "Open Food Facts (ODbL)",
    };
    let code = item.code.as_ref().map_or("", Barcode::as_str);
    let details = &item.values.details;
    let details: String = [details.saturated_fat, details.sugars, details.salt]
        .into_iter()
        .map(|part| format!(";{}", part.exactly().map(decimal).unwrap_or_default()))
        .collect();
    format!(";{unit};{source};{code};{details}\r\n")
}

/// With a comma, as Czech spreadsheets have it.
fn decimal(number: f64) -> String {
    number.to_string().replace('.', ",")
}

/// A text that no spreadsheet takes for a formula, always in quotes. The
/// quotes alone do not help one that splits the file by something else than the
/// semicolon: then they are in the middle of a cell and the text may be in
/// several. So whatever would begin a cell gets an apostrophe before it.
fn cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    // At the beginning of a cell, whatever the separator is.
    let mut begins = true;
    for (position, c) in text.char_indices() {
        let first = position == 0 && matches!(c, '\t' | '\r');
        if first || begins && matches!(c, '=' | '+' | '-' | '@') {
            out.push('\'');
        }
        begins = matches!(c, ',' | ';' | '|' | '\t' | '\n' | '\r')
            || begins && (c == '"' || c.is_whitespace());
        out.push(c);
        if c == '"' {
            out.push('"');
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_are_neutralised_and_texts_quoted() {
        for (text, expected) in [
            ("", "\"\""),
            ("chléb", "\"chléb\""),
            ("=1+1", "\"'=1+1\""),
            ("+420", "\"'+420\""),
            ("-5", "\"'-5\""),
            ("@SUM(A1)", "\"'@SUM(A1)\""),
            ("\tx", "\"'\tx\""),
            ("\rx", "\"'\rx\""),
            ("maso; příloha", "\"maso; příloha\""),
            ("\"domácí\"", "\"\"\"domácí\"\"\""),
            (
                "=HYPERLINK(\"x\";\"y\")",
                "\"'=HYPERLINK(\"\"x\"\";\"\"y\"\")\"",
            ),
            // For those that split the file by commas, tabs or lines.
            ("chléb,=1+1,x", "\"chléb,'=1+1,x\""),
            ("chléb, @x", "\"chléb, '@x\""),
            ("a;-1|+2\t=3\n=4", "\"a;'-1|'+2\t'=3\n'=4\""),
            ("a,\"=1+1\"", "\"a,\"\"'=1+1\"\"\""),
            (" =1", "\" '=1\""),
            // Usual texts stay as they are.
            (
                "rýže, 1,5 dl + maso - bez kůže",
                "\"rýže, 1,5 dl + maso - bez kůže\"",
            ),
        ] {
            assert_eq!(cell(text), expected);
        }
    }
}
