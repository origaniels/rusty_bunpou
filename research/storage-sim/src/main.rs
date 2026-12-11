//! How big does progress.json get over years of use, and how long do save and load take?
//! Simulates daily study with the app's own scheduler and save code. Usage:
//!     cargo run --release -- <grammar points a day> <words a day>
use bunpo_core::store::{scheduler, Card, LogEntry, Progress};
use std::time::Instant;
const H: i64 = 3_600_000; const D: i64 = 24 * H;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pts_day: usize = args[1].parse().unwrap();     // grammar points a day
    let words_day: usize = args[2].parse().unwrap();   // words a day (2 cards each)
    let n_points = 456; let n_words = 7604;
    let dir = std::env::temp_dir().join(format!("sim-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("progress.json");
    let mut p = Progress::load(&path);
    let t0: i64 = 1_767_225_600_000;
    let (mut learned_p, mut learned_w) = (0usize, 0usize);
    let sessions = [8 * H, 13 * H, 20 * H];
    let answers = ["からには", "をきっかけに", "にもかかわらず", "ばかりか", "わけにはいかない", "ことになっている"];
    let mut report_days = vec![30, 182, 365, 730, 1825, 3650];
    for day in 0..3650i64 {
        for (si, s) in sessions.iter().enumerate() {
            let now = t0 + day * D + s;
            if si == 0 {
                for _ in 0..pts_day { if learned_p < n_points { p.cards.insert(format!("point_{learned_p}"), Card::default()); learned_p += 1; } }
                for _ in 0..words_day { if learned_w < n_words { for side in ["f","r"] { p.vocab.insert(format!("語彙{learned_w}#{side}"), Card::default()); } learned_w += 1; } }
            }
            let due: Vec<String> = p.cards.iter().filter(|(_, c)| c.is_new() || c.due <= now).map(|(k, _)| k.clone()).collect();
            for id in due {
                let card = p.cards[&id].clone();
                let ok = fastrand::f64() < 0.88;
                let ans = answers[fastrand::usize(..answers.len())];
                let sid = fastrand::u64(1_000_000..2_000_000_000);
                p.log.push(LogEntry { point: id.clone(), sentence: sid, ts: now, grade: if ok {3} else {1}, answer: ans.into(), rating: if ok {3} else {1}, ms: fastrand::i64(2000..40000), level: card.level_name().into(), practice: false });
                if !ok { p.log.push(LogEntry { point: id.clone(), sentence: sid + 1, ts: now + 60_000, grade: 3, answer: ans.into(), rating: 3, ms: fastrand::i64(2000..20000), level: "Beginner".into(), practice: true }); }
                p.cards.insert(id, scheduler::grade(&card, ok, now, 0.9, sid));
            }
            let due: Vec<String> = p.vocab.iter().filter(|(_, c)| c.is_new() || c.due <= now).map(|(k, _)| k.clone()).collect();
            for id in due {
                let card = p.vocab[&id].clone();
                let r = fastrand::f64();
                let g = if r < 0.10 {1} else if r < 0.18 {2} else if r < 0.93 {3} else {4};
                p.vocab_log.push(LogEntry { point: id.clone(), sentence: 0, ts: now, grade: g, rating: g, ms: fastrand::i64(1000..15000), level: card.level_name().into(), ..Default::default() });
                if g == 1 { p.vocab_log.push(LogEntry { point: id.clone(), sentence: 0, ts: now + 60_000, grade: 3, rating: 3, ms: 3000, level: "Beginner".into(), practice: true, ..Default::default() }); }
                p.vocab.insert(id, scheduler::grade_self(&card, g, now, 0.9));
            }
        }
        if report_days.first() == Some(&(day + 1)) {
            report_days.remove(0);
            let t = Instant::now(); p.save(); let save_ms = t.elapsed().as_secs_f64() * 1e3;
            let size = std::fs::metadata(&path).unwrap().len();
            let t = Instant::now(); let q = Progress::load(&path); let load_ms = t.elapsed().as_secs_f64() * 1e3;
            let json = std::fs::read(&path).unwrap();
            let log_bytes = serde_json::to_vec(&p.log).unwrap().len();
            let vlog_bytes = serde_json::to_vec(&p.vocab_log).unwrap().len();
            println!("day {:>4}: grammar log {:>7} entries ({:>6.1} MB), vocab log {:>8} ({:>6.1} MB), cards {:>5}+{:>5}, file {:>6.1} MB, save {:>6.1} ms, load {:>6.1} ms",
                day + 1, p.log.len(), log_bytes as f64 / 1e6, p.vocab_log.len(), vlog_bytes as f64 / 1e6, p.cards.len(), p.vocab.len(),
                size as f64 / 1e6, save_ms, load_ms);
            drop((q, json));
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}
