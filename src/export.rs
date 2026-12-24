//! The diary as a table for Excel or as JSON, written part by part.

use jiff::civil::Date;
use serde::Serialize;
use serde_json::json;

use crate::error::AppError;
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, Values, total};
use crate::store::{Entry, SharedStore};

/// How many entries are in memory at once.
const PART_ENTRIES: u32 = 50;

const HEADER: &str = "Den;Čas;Druh jídla;Jídlo;Položka;Množství (g);Energie (kcal);\
    Bílkoviny (g);Sacharidy (g);Tuky (g);Tuky – horní odhad (g);Vláknina (g)\r\n";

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
    After(Box<Entry>),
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
    totals: Values,
    /// `null` when nobody knows.
    flags: Option<&'a Flags>,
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
            Progress::After(entry) => (String::new(), Some(&**entry)),
            Progress::End => return Ok(None),
        };
        let mut first = after.is_none();
        let mut entries =
            self.store
                .lock()?
                .entries(self.user, self.from, self.to, after, PART_ENTRIES)?;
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
        let full = entries.len() == PART_ENTRIES as usize;
        self.progress = match entries.pop() {
            Some(last) if full => Progress::After(Box::new(last)),
            _ => {
                if self.format == Format::Json {
                    part.push_str("\n]}\n");
                }
                Progress::End
            }
        };
        Ok(Some(part))
    }

    fn beginning(&self) -> String {
        match self.format {
            // With the byte order mark Excel reads the file as UTF-8.
            Format::Csv => format!("\u{feff}{HEADER}"),
            Format::Json => format!(
                "{{\"from\":{},\"to\":{},\"entries\":[",
                json!(self.from),
                json!(self.to)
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
        totals: total(&entry.items),
        flags: entry.flags.as_ref(),
    })
    .map_err(AppError::internal)
}

/// One row for each item; an entry without items has one with empty cells,
/// so that it is not missed.
fn write_rows(out: &mut String, entry: &Entry) {
    let when = &entry.when;
    let start = [
        when.date().to_string(),
        when.time().to_string(),
        when.meal().czech().to_owned(),
        cell(&entry.title),
    ]
    .join(";");
    if entry.items.is_empty() {
        out.push_str(&start);
        out.push_str(";;;;;;;;\r\n");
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
            out.push_str(&number.to_string().replace('.', ","));
        }
        out.push_str("\r\n");
    }
}

/// A text that no spreadsheet takes for a formula.
fn cell(text: &str) -> String {
    let guard = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        "'"
    } else {
        ""
    };
    if guard.is_empty() && !text.contains([';', '"', '\n', '\r']) {
        return text.to_owned();
    }
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_are_neutralised_and_separators_quoted() {
        for (text, expected) in [
            ("chléb", "chléb"),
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
        ] {
            assert_eq!(cell(text), expected);
        }
    }
}
