//! The answer history as CSV files, one for grammar points and one for word cards: one row per
//! time a card was seen, oldest first, with the metadata logged with it (see `store::LogEntry`).

use crate::clock::civil_date;
use crate::content::Content;
use crate::store::{LogEntry, Progress};
use crate::vocab::{split_card_id, Side, Vocab};

const DAY_MS: i64 = 86_400_000;

/// `ms` (since the Unix epoch) as an ISO 8601 UTC time: 2026-11-29T08:05:03.250Z.
pub fn utc_iso(ms: i64) -> String {
    let (y, m, d) = civil_date(ms.div_euclid(DAY_MS));
    let t = ms.rem_euclid(DAY_MS);
    let (h, min, s, milli) = (t / 3_600_000, t / 60_000 % 60, t / 1000 % 60, t % 1000);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}.{milli:03}Z")
}

/// A CSV field, quoted when it has to be.
fn field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn row(fields: &[String]) -> String {
    let mut line = fields.iter().map(|f| field(f)).collect::<Vec<_>>().join(",");
    line.push_str("\r\n");
    line
}

/// What every row has, after the card's own columns.
const COMMON: [&str; 6] = ["time_utc", "timestamp_ms", "think_ms", "rating", "level", "practice"];

fn common(e: &LogEntry) -> [String; 6] {
    [
        utc_iso(e.ts),
        e.ts.to_string(),
        // 0 means unknown: older entries, or a quiz resumed after the app was closed
        if e.ms > 0 { e.ms.to_string() } else { String::new() },
        if e.rating > 0 { e.rating.to_string() } else { String::new() },
        e.level.clone(),
        if e.practice { "1" } else { "0" }.into(),
    ]
}

/// Grammar answers: point id and title, the sentence asked, whether the answer was right (what
/// the schedule used), what was typed, then [`COMMON`].
pub fn grammar_csv(content: &Content, progress: &Progress) -> String {
    let mut out = row(&["point", "title", "level_jlpt", "sentence", "correct", "answer"]
        .iter()
        .chain(COMMON.iter())
        .map(|s| s.to_string())
        .collect::<Vec<_>>());
    for e in &progress.log {
        let p = content.get(&e.point);
        let mut f = vec![
            e.point.clone(),
            p.map(|p| p.title.clone()).unwrap_or_default(),
            p.map(|p| p.level.clone()).unwrap_or_default(),
            e.sentence.to_string(),
            if e.grade >= 3 { "1" } else { "0" }.into(),
            e.answer.clone(),
        ];
        f.extend(common(e));
        out += &row(&f);
    }
    out
}

/// Word card answers: card id, the word, its reading, the side asked (word → meaning is
/// "forward", meaning → word "reverse"), then [`COMMON`] (the rating is the grade the user gave).
pub fn words_csv(vocab: &Vocab, progress: &Progress) -> String {
    let mut out = row(&["card", "word", "reading", "level_jlpt", "side"]
        .iter()
        .chain(COMMON.iter())
        .map(|s| s.to_string())
        .collect::<Vec<_>>());
    for e in &progress.vocab_log {
        let (word, side) = match split_card_id(&e.point) {
            Some((w, side)) => (vocab.get(w), Some(side)),
            None => (None, None),
        };
        let mut f = vec![
            e.point.clone(),
            word.map(|w| w.word.clone()).unwrap_or_default(),
            word.map(|w| w.reading.clone()).unwrap_or_default(),
            word.map(|w| w.level.clone()).unwrap_or_default(),
            match side {
                Some(Side::Forward) => "forward",
                Some(Side::Reverse) => "reverse",
                None => "",
            }
            .into(),
        ];
        let mut e = e.clone();
        if e.rating == 0 {
            e.rating = e.grade; // older entries: the grade was the rating
        }
        f.extend(common(&e));
        out += &row(&f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_times() {
        assert_eq!(utc_iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(utc_iso(1_764_403_503_250), "2025-11-29T08:05:03.250Z");
        assert_eq!(utc_iso(-1), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn fields_are_quoted_when_needed() {
        assert_eq!(field("plain"), "plain");
        assert_eq!(field("a,b"), "\"a,b\"");
        assert_eq!(field("say \"hi\""), "\"say \"\"hi\"\"\"");
    }
}
