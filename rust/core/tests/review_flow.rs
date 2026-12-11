//! How reviews flow in time: thinking time without the background, schedules counted from the
//! moment a card is cleared, and reviews that grow with cards becoming due while they last.
//! Grammar points and word cards alike.

use bunpo_core::clock::{self, ThinkTimer};
use bunpo_core::content::Content;
use bunpo_core::session::{due_ids, Session};
use bunpo_core::store::scheduler::RELEARN_DELAY;
use bunpo_core::store::{Card, Progress};
use bunpo_core::vocab::{card_id, Side, Vocab, VocabSession};

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;

/// `at` is now, give or take the few milliseconds the test itself takes.
fn about_now(at: i64) -> bool {
    (clock::now_ms() - at).abs() < 1_000
}

fn answer(s: &mut Session, c: &Content, right: bool) {
    let a = if right { s.current(c).unwrap().1.answer() } else { "ぜったいちがう".into() };
    s.on_input(&a, true);
    assert!(s.submit(c));
}

/// Points learned at `at`, all due again at `due`.
fn learned(c: &Content, n: usize, at: i64, due: i64) -> (Progress, Vec<String>) {
    let mut p = Progress::in_memory();
    let ids: Vec<String> = c.points.iter().take(n).map(|p| p.id.clone()).collect();
    for id in &ids {
        p.cards.insert(id.clone(), Card { state: 2, stability: 5.0, difficulty: 5.0, due, last_review: at, reps: 3, step: 4, learned_at: at, ..Default::default() });
    }
    (p, ids)
}

// ------------------------------------------------------------------ thinking time

#[test]
fn the_think_timer_leaves_out_the_background() {
    let mut t = ThinkTimer::default();
    t.start(1_000);
    t.pause(3_000); // screen off after 2 s
    t.pause(4_000); // (twice: still from the first)
    t.resume(60_000);
    t.stop(61_500);
    assert_eq!(t.ms(), 3_500);
    t.stop(90_000);
    assert_eq!(t.ms(), 3_500, "the first answer counts");
    // stopped while still in the background (an answer can't come then, but it must not count)
    let mut t = ThinkTimer::default();
    t.start(1_000);
    t.pause(2_000);
    t.stop(50_000);
    assert_eq!(t.ms(), 1_000);
    // not started: unknown
    let mut t = ThinkTimer::default();
    t.pause(5);
    t.stop(10);
    assert_eq!(t.ms(), 0);
}

#[test]
fn a_grammar_review_does_not_count_time_in_the_background() {
    clock::reset();
    let c = Content::bundled();
    let mut prog = Progress::in_memory();
    let mut s = Session::new(&c, &prog, c.points.iter().take(1).map(|p| p.id.clone()).collect(), false);
    clock::advance(4_000);
    s.pause_clock(); // the screen goes off for 10 minutes
    clock::advance(10 * MIN);
    s.resume_clock();
    clock::advance(2_000);
    answer(&mut s, &c, true);
    s.rate(&c, &mut prog, 3);
    clock::reset();
    let ms = prog.log[0].ms;
    assert!((6_000..7_000).contains(&ms), "thought for {ms} ms");
}

#[test]
fn a_word_card_does_not_count_time_in_the_background() {
    clock::reset();
    let v = Vocab::bundled();
    let mut p = Progress::in_memory();
    let w = &v.words[0];
    let mut s = VocabSession::lesson(&[w]);
    let t0 = clock::now_ms();
    s.timer.pause(t0 + 3_000);
    s.timer.resume(t0 + 3_000 + HOUR);
    s.reveal(t0 + 5_000 + HOUR);
    s.answer(&mut p, 3, t0 + 9_000 + HOUR); // reading the answer is not thinking time
    let e = &p.vocab_log[0];
    assert!((5_000..5_500).contains(&e.ms), "thought for {} ms", e.ms);
    assert_eq!((e.rating, e.level.as_str(), e.practice), (3, "New", false));
}

// ------------------------------------------------------------------ scheduled from the moment cleared

#[test]
fn a_grammar_point_is_scheduled_when_it_is_cleared_not_when_the_reviews_end() {
    clock::reset();
    let c = Content::bundled();
    let now = clock::now_ms();
    let (mut prog, ids) = learned(&c, 3, now - 10 * DAY, now - HOUR);
    let mut s = Session::new(&c, &prog, ids.clone(), false);
    // first one right at once: scheduled right then
    let first = s.point.clone().unwrap();
    answer(&mut s, &c, true);
    s.rate(&c, &mut prog, 3);
    assert!(about_now(prog.card(&first).last_review));
    // second one missed, cleared 20 minutes later: its relearn delay starts when cleared
    clock::advance(5 * MIN);
    let missed = s.point.clone().unwrap();
    answer(&mut s, &c, false);
    s.next(&c, &mut prog);
    let at_miss = prog.card(&missed);
    assert!(about_now(at_miss.due - RELEARN_DELAY));
    clock::advance(20 * MIN);
    while s.point.as_ref() != Some(&missed) {
        answer(&mut s, &c, true);
        s.rate(&c, &mut prog, 3);
    }
    answer(&mut s, &c, true);
    s.rate(&c, &mut prog, 3);
    let card = prog.card(&missed);
    assert!(about_now(card.last_review), "cleared just now, 20 minutes after the miss");
    assert_eq!(card.due, card.last_review + RELEARN_DELAY);
    assert_eq!((card.lapses, card.reps), (at_miss.lapses, at_miss.reps), "still graded once, as a miss");
    assert!(s.finished());
    clock::reset();
}

#[test]
fn a_word_card_is_scheduled_when_it_is_cleared() {
    let v = Vocab::bundled();
    let mut p = Progress::in_memory();
    let id = card_id(&v.words[0].id, Side::Forward);
    let t = 1_800_000_000_000;
    p.vocab.insert(id.clone(), Card { state: 2, stability: 5.0, difficulty: 5.0, due: t, last_review: t - 5 * DAY, reps: 3, step: 4, ..Default::default() });
    let mut s = VocabSession::new(vec![id.clone()], false);
    s.reveal(t);
    s.answer(&mut p, 1, t); // Again
    s.reveal(t + 30 * MIN);
    s.answer(&mut p, 3, t + 30 * MIN);
    assert!(s.finished());
    assert_eq!(p.vocab[&id].due, t + 30 * MIN + RELEARN_DELAY);
}

// ------------------------------------------------------------------ reviews grow while they last

#[test]
fn grammar_reviews_grow_with_points_that_become_due_meanwhile() {
    clock::reset();
    let c = Content::bundled();
    let now = clock::now_ms();
    let (mut prog, ids) = learned(&c, 4, now - 10 * DAY, now - HOUR);
    // the fourth is due in 5 minutes: not in the reviews at first
    prog.cards.get_mut(&ids[3]).unwrap().due = now + 5 * MIN;
    let mut s = Session::new(&c, &prog, due_ids(&c, &prog, now), false);
    assert_eq!(s.total, 3);
    answer(&mut s, &c, true);
    s.rate(&c, &mut prog, 3);
    assert_eq!(s.add_due(&c, &prog, clock::now_ms()), 0, "nothing new yet");
    clock::advance(6 * MIN);
    assert_eq!(s.add_due(&c, &prog, clock::now_ms()), 1);
    assert_eq!(s.add_due(&c, &prog, clock::now_ms()), 0, "added once");
    assert_eq!((s.total, s.remaining()), (4, 3));
    let mut seen = vec![];
    while !s.finished() {
        seen.push(s.point.clone().unwrap());
        answer(&mut s, &c, true);
        s.rate(&c, &mut prog, 3);
    }
    assert!(seen.contains(&ids[3]));
    assert_eq!(s.done, 4);
    clock::reset();
}

#[test]
fn the_last_answer_does_not_end_reviews_when_a_point_became_due() {
    clock::reset();
    let c = Content::bundled();
    let now = clock::now_ms();
    let (mut prog, ids) = learned(&c, 2, now - 10 * DAY, now - HOUR);
    prog.cards.get_mut(&ids[1]).unwrap().due = now + 5 * MIN;
    let mut s = Session::new(&c, &prog, vec![ids[0].clone()], false);
    clock::advance(10 * MIN); // no tick happened: moving on picks it up
    answer(&mut s, &c, true);
    s.rate(&c, &mut prog, 3);
    assert!(!s.finished());
    assert_eq!(s.point.as_deref(), Some(ids[1].as_str()));
    assert_eq!(s.total, 2);
    clock::reset();
}

#[test]
fn a_missed_point_is_not_added_twice_and_comes_back_after_its_delay_if_reviews_last() {
    clock::reset();
    let c = Content::bundled();
    let now = clock::now_ms();
    let (mut prog, ids) = learned(&c, 2, now - 10 * DAY, now - HOUR);
    let mut s = Session::new(&c, &prog, ids.clone(), false);
    let missed = s.point.clone().unwrap();
    answer(&mut s, &c, false);
    s.next(&c, &mut prog);
    // over an hour later the missed point is due again, but it is still waiting here: not added
    clock::advance(RELEARN_DELAY + MIN);
    assert_eq!(s.add_due(&c, &prog, clock::now_ms()), 0);
    // it is cleared: due an hour from now
    while s.point.as_ref() != Some(&missed) {
        answer(&mut s, &c, true);
        s.rate(&c, &mut prog, 3);
    }
    answer(&mut s, &c, true);
    s.rate(&c, &mut prog, 3);
    assert!(s.finished());
    // (a finished session doesn't grow: the next reviews will have it)
    clock::advance(RELEARN_DELAY + MIN);
    assert_eq!(s.add_due(&c, &prog, clock::now_ms()), 0);
    // in reviews still going on, it would come back as a new review, graded again
    let other = ids.iter().find(|i| **i != missed).unwrap().clone();
    let mut s2 = Session::new(&c, &prog, vec![other.clone()], false);
    assert!(s2.has_pending(&missed), "due again: added when the reviews start moving");
    let before = prog.log.len();
    while !s2.finished() {
        answer(&mut s2, &c, true);
        s2.rate(&c, &mut prog, 3);
    }
    assert!(prog.log[before..].iter().all(|e| !e.practice), "graded, not practice");
    clock::reset();
}

#[test]
fn a_point_cleared_in_these_reviews_and_due_again_is_reviewed_again() {
    clock::reset();
    let c = Content::bundled();
    let now = clock::now_ms();
    let (mut prog, ids) = learned(&c, 3, now - 10 * DAY, now - HOUR);
    // first point: a fresh learner card, its next step is 4 h after a right answer
    prog.cards.insert(ids[0].clone(), Card { state: 1, due: now - MIN, last_review: now - 4 * HOUR, reps: 1, step: 0, learned_at: now - 4 * HOUR, ..Default::default() });
    let mut s = Session::new(&c, &prog, vec![ids[0].clone(), ids[1].clone(), ids[2].clone()], false);
    while s.point.as_deref() != Some(ids[0].as_str()) {
        answer(&mut s, &c, true);
        s.rate(&c, &mut prog, 3);
    }
    answer(&mut s, &c, true);
    s.rate(&c, &mut prog, 3);
    let due = prog.card(&ids[0]).due;
    // the reviews go on past its next due time
    assert!(!s.finished(), "it came first, two are left");
    clock::advance(due - clock::now_ms() + MIN);
    assert_eq!(s.add_due(&c, &prog, clock::now_ms()), 1);
    let reps = prog.card(&ids[0]).reps;
    while !s.finished() {
        answer(&mut s, &c, true);
        s.rate(&c, &mut prog, 3);
    }
    assert_eq!(prog.card(&ids[0]).reps, reps + 1, "graded again");
    clock::reset();
}

#[test]
fn lessons_do_not_grow() {
    clock::reset();
    let c = Content::bundled();
    let now = clock::now_ms();
    let (prog, _) = learned(&c, 2, now - 10 * DAY, now - HOUR);
    let new: Vec<String> = c.points.iter().skip(10).take(2).map(|p| p.id.clone()).collect();
    let mut s = Session::new(&c, &prog, new, true);
    assert_eq!(s.add_due(&c, &prog, now), 0);
    assert_eq!(s.total, 2);
}

#[test]
fn word_reviews_grow_with_cards_that_become_due_meanwhile() {
    let v = Vocab::bundled();
    let mut p = Progress::in_memory();
    let t = 1_800_000_000_000;
    let ids: Vec<String> = v.words.iter().take(3).map(|w| card_id(&w.id, Side::Forward)).collect();
    for (i, id) in ids.iter().enumerate() {
        let due = if i < 2 { t - HOUR } else { t + 5 * MIN };
        p.vocab.insert(id.clone(), Card { state: 2, stability: 5.0, difficulty: 5.0, due, last_review: t - 5 * DAY, reps: 3, step: 4, ..Default::default() });
    }
    let mut s = VocabSession::new(v.due_cards(&p, t), false);
    assert_eq!(s.total, 2);
    s.reveal(t);
    s.answer(&mut p, 3, t);
    assert_eq!(s.add_due(v.due_cards(&p, t + 6 * MIN)), 1);
    assert_eq!(s.add_due(v.due_cards(&p, t + 7 * MIN)), 0, "added once");
    assert_eq!(s.total, 3);
    let mut lesson = VocabSession::lesson(&[&v.words[5]]);
    assert_eq!(lesson.add_due(v.due_cards(&p, t + 6 * MIN)), 0, "lessons don't grow");
    // Again: the card waits in the session, not added a second time when due again
    s.reveal(t + 7 * MIN);
    let again = s.current().unwrap().to_string();
    s.answer(&mut p, 1, t + 7 * MIN);
    let later = t + 7 * MIN + RELEARN_DELAY + MIN;
    assert!(v.due_cards(&p, later).contains(&again));
    let n = s.add_due(v.due_cards(&p, later));
    assert_eq!(s.queue.iter().filter(|c| **c == again).count(), 1);
    assert_eq!(n, 0);
}

// ------------------------------------------------------------------ giving up

#[test]
fn giving_up_shows_the_answer_as_a_miss_with_no_typo_fix() {
    let c = Content::bundled();
    clock::reset();
    let now = clock::now_ms();
    let (mut p, ids) = learned(&c, 2, now - 3 * DAY, now - DAY);
    let mut s = Session::new(&c, &p, ids.clone(), false);
    let first = s.point.clone().unwrap();
    assert!(s.give_up(&c));
    assert!(s.gave_up && s.verdict == Some(bunpo_core::session::Verdict::Wrong));
    assert!(!s.give_up(&c), "once");
    // "typo" makes no sense: nothing was typed
    s.override_correct();
    assert_eq!(s.verdict, Some(bunpo_core::session::Verdict::Wrong));
    // Next: a miss
    s.next(&c, &mut p);
    let e = p.log.last().unwrap();
    assert_eq!((e.point.as_str(), e.grade), (first.as_str(), 1), "graded wrong");
    assert!(p.card(&first).due < now + DAY, "comes back soon");
    // the next item starts afresh
    assert!(!s.gave_up && s.verdict.is_none());
}

#[test]
fn taking_back_a_shown_answer_is_not_a_miss() {
    let c = Content::bundled();
    clock::reset();
    let now = clock::now_ms();
    for by_typing in [false, true] {
        let (mut p, ids) = learned(&c, 2, now - 3 * DAY, now - DAY);
        let mut s = Session::new(&c, &p, ids.clone(), false);
        let first = s.point.clone().unwrap();
        assert!(s.give_up(&c));
        // Retry, or typing straight into the field: the answer was shown by mistake
        if by_typing {
            assert!(s.edit_after_wrong());
        } else {
            s.retry();
        }
        assert!(!s.gave_up && !s.missed && !s.fixing_typo && s.verdict.is_none());
        answer(&mut s, &c, true);
        assert!(s.needs_rating(), "a normal right answer");
        s.rate(&c, &mut p, 3);
        let e = p.log.last().unwrap();
        assert_eq!((e.point.as_str(), e.grade, e.practice), (first.as_str(), 3, false));
        assert!(!s.has_pending(&first), "doesn't come back");
    }
}

#[test]
fn retry_after_a_wrong_answer_is_still_a_miss() {
    let c = Content::bundled();
    clock::reset();
    let now = clock::now_ms();
    let (p, ids) = learned(&c, 2, now - 3 * DAY, now - DAY);
    let mut s = Session::new(&c, &p, ids, false);
    answer(&mut s, &c, false);
    assert_eq!(s.verdict, Some(bunpo_core::session::Verdict::Wrong));
    s.retry();
    assert!(s.missed);
    answer(&mut s, &c, true);
    assert!(!s.needs_rating());
}
