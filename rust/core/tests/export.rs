//! The answer history exported as CSV: one row per answer with its metadata.

use bunpo_core::clock;
use bunpo_core::content::Content;
use bunpo_core::export::{grammar_csv, words_csv};
use bunpo_core::session::Session;
use bunpo_core::store::Progress;
use bunpo_core::vocab::{Vocab, VocabSession};

/// Rows of a CSV without quoted fields, as maps column → value.
fn rows(csv: &str) -> Vec<std::collections::HashMap<String, String>> {
    let mut lines = csv.split("\r\n").filter(|l| !l.is_empty());
    let head: Vec<String> = lines.next().unwrap().split(',').map(String::from).collect();
    lines
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            assert_eq!(f.len(), head.len(), "{l}");
            head.iter().cloned().zip(f.into_iter().map(String::from)).collect()
        })
        .collect()
}

#[test]
fn grammar_answers_export_with_their_metadata() {
    clock::reset();
    let c = Content::bundled();
    let mut p = Progress::in_memory();
    let ids: Vec<String> = c.points.iter().take(2).map(|p| p.id.clone()).collect();
    let mut s = Session::new(&c, &p, ids, true);
    // first one missed, the second right and rated Easy after 3 s, then the first right (practice)
    s.on_input("ぜったいちがう", true);
    s.submit(&c);
    s.next(&c, &mut p);
    clock::advance(3_000);
    let a = s.current(&c).unwrap().1.answer();
    s.on_input(&a, true);
    s.submit(&c);
    s.rate(&c, &mut p, 4);
    let a = s.current(&c).unwrap().1.answer();
    s.on_input(&a, true);
    s.submit(&c);
    s.rate(&c, &mut p, 2);
    clock::reset();
    let csv = grammar_csv(&c, &p);
    assert!(csv.starts_with("point,title,level_jlpt,sentence,correct,answer,time_utc,timestamp_ms,think_ms,rating,level,practice\r\n"));
    let r = rows(&csv);
    assert_eq!(r.len(), 3);
    assert_eq!((r[0]["correct"].as_str(), r[0]["rating"].as_str(), r[0]["practice"].as_str()), ("0", "1", "0"));
    assert_eq!((r[1]["correct"].as_str(), r[1]["rating"].as_str(), r[1]["level"].as_str()), ("1", "4", "New"));
    assert!(r[1]["think_ms"].parse::<i64>().unwrap() >= 3_000);
    assert_eq!((r[2]["rating"].as_str(), r[2]["practice"].as_str(), r[2]["point"].as_str()), ("2", "1", r[0]["point"].as_str()));
    assert!(r[0]["time_utc"].ends_with('Z') && r[0]["level_jlpt"] == "N5");
    assert_eq!(r[0]["title"], c.get(&r[0]["point"]).unwrap().title);
}

#[test]
fn word_answers_export_with_their_metadata() {
    let v = Vocab::bundled();
    let mut p = Progress::in_memory();
    let w = v.get("会う|あう").unwrap();
    let mut s = VocabSession::lesson(&[w]);
    let t = 1_800_000_000_000;
    s.timer.start(t);
    s.reveal(t + 2_500);
    s.answer(&mut p, 1, t + 4_000);
    s.reveal(t + 5_000);
    s.answer(&mut p, 3, t + 6_000);
    s.reveal(t + 7_000);
    s.answer(&mut p, 4, t + 8_000);
    let r = rows(&words_csv(&v, &p));
    assert_eq!(r.len(), 3);
    assert_eq!(
        (r[0]["card"].as_str(), r[0]["word"].as_str(), r[0]["reading"].as_str(), r[0]["side"].as_str(), r[0]["level_jlpt"].as_str()),
        ("会う|あう#f", "会う", "あう", "forward", "N5")
    );
    assert_eq!((r[0]["rating"].as_str(), r[0]["think_ms"].as_str(), r[0]["practice"].as_str()), ("1", "2500", "0"));
    assert_eq!((r[1]["side"].as_str(), r[1]["rating"].as_str(), r[1]["practice"].as_str()), ("reverse", "3", "0"));
    assert_eq!((r[2]["side"].as_str(), r[2]["practice"].as_str(), r[2]["rating"].as_str()), ("forward", "1", "4"));
    assert_eq!(r[0]["time_utc"], "2027-01-15T08:00:04.000Z", "when it was answered");
}

#[test]
fn old_entries_export_with_empty_unknowns() {
    let c = Content::bundled();
    let mut p = Progress::in_memory();
    p.log.push(serde_json::from_str(r#"{"point":"da","sentence":1,"ts":5,"grade":3,"answer":"だ"}"#).unwrap());
    let r = rows(&grammar_csv(&c, &p));
    assert_eq!((r[0]["think_ms"].as_str(), r[0]["rating"].as_str(), r[0]["level"].as_str()), ("", "", ""));
}
