//! Headless UI tests: the real Slint UI and app wiring, driven through Slint's testing backend.
//! Run with `cargo test -p bunpo-app`.

use bunpo_app::*;
use bunpo_core::clock;
use bunpo_core::store::Progress;
use i_slint_backend_testing::ElementHandle;
use i_slint_core::input::TouchPhase;
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::platform::{InternalEvent, WindowEvent};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::rc::Rc;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

/// Records platform calls instead of talking to Android.
#[derive(Default)]
struct Recorder(RefCell<Vec<String>>, FakeGitHub);

/// The update check's side: the repository the build would look in, and GitHub's next answer.
#[derive(Default)]
struct FakeGitHub {
    repo: Option<String>,
    answer: RefCell<Option<(i32, String, String)>>,
    /// where the update download stands (see `Platform::download_state`)
    download: RefCell<String>,
}

impl Platform for Recorder {
    fn update_repo(&self) -> Option<String> {
        self.1.repo.clone()
    }
    fn http_get(&self, url: &str, etag: &str) {
        self.0.borrow_mut().push(format!("get {url} {etag}"));
    }
    fn http_result(&self) -> Option<(i32, String, String)> {
        self.1.answer.borrow_mut().take()
    }
    fn open_url(&self, url: &str) {
        self.0.borrow_mut().push(format!("open {url}"));
    }
    fn download_update(&self, url: &str, version: &str) {
        self.0.borrow_mut().push(format!("download {url} {version}"));
        *self.1.download.borrow_mut() = "downloading -1".into();
    }
    fn download_state(&self) -> String {
        self.1.download.borrow().clone()
    }
    fn schedule_reminder(&self, kind: Reminder, at_ms: i64, count: usize, text: &str, _channel: &str) {
        self.0.borrow_mut().push(format!("schedule {} {at_ms} {count} {text}", kind.as_str()));
    }
    fn cancel_reminder(&self, kind: Reminder) {
        self.0.borrow_mut().push(format!("cancel {}", kind.as_str()));
    }
    fn request_notification_permission(&self) {
        self.0.borrow_mut().push("permission".into());
    }
    fn export_progress(&self, path: &str, name: &str) {
        self.0.borrow_mut().push(format!("export {path} {name}"));
    }
    fn pick_import(&self) {
        self.0.borrow_mut().push("pick-import".into());
    }
    fn share_file(&self, path: &str, name: &str, title: &str) {
        self.0.borrow_mut().push(format!("share {path} {name} {title}"));
    }
    fn lookup_word(&self, word: &str) {
        self.0.borrow_mut().push(format!("lookup {word}"));
    }
    fn haptic(&self, correct: bool) {
        self.0.borrow_mut().push(format!("haptic {correct}"));
    }
}
impl Recorder {
    fn last(&self) -> String {
        self.0.borrow().last().cloned().unwrap_or_default()
    }
    /// The last call about the `kind` reminder ("grammar" or "words"): "schedule <kind> <at>
    /// <count> <text>" or "cancel <kind>".
    fn reminder(&self, kind: &str) -> String {
        let (s, c) = (format!("schedule {kind} "), format!("cancel {kind}"));
        self.0.borrow().iter().rev().find(|x| x.starts_with(&s) || **x == c).cloned().unwrap_or_default()
    }
    fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

struct T {
    app: App,
    rec: Rc<Recorder>,
}

fn setup() -> T {
    setup_with(Progress::in_memory())
}

fn setup_with(progress: Progress) -> T {
    setup_full(progress, None)
}

/// [`setup_with`] for a build that looks for new versions in `repo`.
fn setup_full(progress: Progress, repo: Option<&str>) -> T {
    i_slint_backend_testing::init_no_event_loop();
    clock::reset();
    let rec = Rc::new(Recorder(Default::default(), FakeGitHub { repo: repo.map(String::from), ..Default::default() }));
    let app = build(progress, rec.clone()).expect("build ui");
    app.ui.window().set_size(slint::LogicalSize::new(400.0, 860.0));
    app.ui.show().unwrap();
    T { app, rec }
}

impl T {
    fn screen(&self) -> i32 {
        self.app.ui.get_screen()
    }

    fn find(&self, label: &str) -> ElementHandle {
        ElementHandle::find_by_accessible_label(&self.app.ui, label)
            .next()
            .unwrap_or_else(|| panic!("no element labelled {label:?} on screen {}", self.screen()))
    }

    fn exists(&self, label: &str) -> bool {
        ElementHandle::find_by_accessible_label(&self.app.ui, label).next().is_some()
    }

    fn press(&self, label: &str) {
        self.find(label).invoke_accessible_default_action();
    }

    /// Type like the keyboard would (field edit + `edited` callback), then press Enter.
    fn type_and_enter(&self, text: &str) {
        self.app.ui.set_quiz_input(text.into());
        let shown = self.app.ui.invoke_quiz_edited(text.into());
        self.app.ui.set_quiz_input(shown);
        self.app.ui.invoke_quiz_submit();
    }

    /// After a checked answer: rate a right one Good (Enter doesn't go on), else Next.
    fn go_on(&self) {
        if self.app.ui.get_quiz().rate {
            self.app.ui.invoke_quiz_rate(3);
        } else {
            self.app.ui.invoke_quiz_submit();
        }
    }

    fn correct_answer(&self) -> String {
        let st = self.app.state.borrow();
        st.session.as_ref().unwrap().current(&self.app.content).unwrap().1.answer()
    }

    /// Answer every remaining quiz item (correctly, or wrong-then-typo for `wrong_ids`).
    fn finish_quiz(&self, wrong_ids: &[&str]) {
        let mut failed: Vec<String> = vec![];
        for _ in 0..50 {
            if self.app.ui.get_quiz().finished {
                return;
            }
            let pid = self.app.state.borrow().session.as_ref().unwrap().point.clone().unwrap();
            if wrong_ids.contains(&pid.as_str()) && !failed.contains(&pid) {
                failed.push(pid);
                self.type_and_enter("ぜんぜんちがう");
                assert_eq!(self.app.ui.get_quiz().verdict, 2);
            } else {
                let a = self.correct_answer();
                self.type_and_enter(&a);
                assert_eq!(self.app.ui.get_quiz().verdict, 1, "answer {a} rejected");
            }
            self.go_on();
        }
        panic!("quiz did not finish");
    }

    fn learn_lesson(&self) {
        let label = self.app.ui.get_home().learn_label.to_string();
        self.press(&label);
        assert_eq!(self.screen(), SCREEN_LESSON);
        for _ in 0..10 {
            if self.exists("Start quiz") {
                break;
            }
            self.press("Next");
        }
        self.press("Start quiz");
        assert_eq!(self.screen(), SCREEN_QUIZ);
        self.finish_quiz(&[]);
        self.press("Home");
        assert_eq!(self.screen(), SCREEN_HOME);
    }

    /// Move time forward and come back to the home screen (refreshes counts).
    fn wait(&self, ms: i64) {
        clock::advance(ms);
        self.app.ui.invoke_go_home();
    }

    /// The grammar list with N5 open (levels start folded).
    fn open_grammar(&self) {
        self.press("Grammar list");
        if self.app.ui.get_grammar_list().row_data(0).is_some_and(|r| r.collapsed) {
            self.press("JLPT N5");
        }
    }

    fn levels(&self) -> Vec<String> {
        use slint::Model;
        if self.app.ui.get_grammar_list().row_data(0).is_some_and(|r| r.collapsed) {
            self.app.ui.invoke_toggle_level("N5".into());
        }
        let l = self.app.ui.get_grammar_list();
        (0..l.row_count())
            .map(|i| l.row_data(i).unwrap())
            .filter(|r| r.header.is_empty())
            .map(|r| r.level.to_string())
            .collect()
    }

    fn touch(&self, pos: LogicalPoint, phase: TouchPhase) {
        self.app.ui.window().dispatch_event(WindowEvent::internal(InternalEvent::Touch {
            id: 0,
            position: pos,
            phase,
            event_time: None,
            history: Default::default(),
        }));
    }
}

#[test]
fn home_screen_initial_state() {
    let t = setup();
    let h = t.app.ui.get_home();
    assert_eq!((h.due, h.learned), (0, 0));
    assert_eq!(h.new_count, h.total);
    assert!(h.total >= 70);
    assert!(!t.find("Start reviews").accessible_enabled().unwrap());
    assert!(t.find("Learn 5 new").accessible_enabled().unwrap());
}

#[test]
fn full_lesson_then_home_counts() {
    let t = setup();
    t.learn_lesson();
    let h = t.app.ui.get_home();
    assert_eq!(h.learned, 5);
    assert_eq!(h.due, 0);
    assert_eq!(h.reviews_24h, 5);
    assert!(h.next_due.contains("h"), "next review in hours: {}", h.next_due);
    assert_eq!(t.app.state.borrow().progress.cards.len(), 5);
    assert!(t.rec.reminder("grammar").starts_with("schedule"), "reminder armed: {:?}", t.rec.0.borrow());
    assert_eq!(t.rec.reminder("words"), "cancel words", "no word learned: no word reminder");
}

#[test]
fn lesson_navigation_previous_next() {
    let t = setup();
    t.press("Learn 5 new");
    assert!(!t.find("Previous").accessible_enabled().unwrap());
    let first = t.app.ui.get_lesson_point().id;
    t.press("Next");
    assert_ne!(t.app.ui.get_lesson_point().id, first);
    t.press("Previous");
    assert_eq!(t.app.ui.get_lesson_point().id, first);
}

#[test]
fn each_lesson_page_opens_at_its_top() {
    let t = setup();
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 500.0)); // shorter than a lesson
    t.press("Learn 5 new");
    let title_y = |t: &T| {
        let title = t.app.ui.get_lesson_point().title;
        // None once scrolled out of the window
        ElementHandle::find_by_accessible_label(&t.app.ui, &title).next().map(|e| e.absolute_position().y)
    };
    let top = title_y(&t);
    assert!(top.is_some());
    // drag the page up with a finger, as on the phone
    let scroll = |t: &T| {
        t.touch(LogicalPoint::new(200.0, 400.0), TouchPhase::Started);
        for y in (100..400).rev().step_by(20) {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
            t.touch(LogicalPoint::new(200.0, y as f32), TouchPhase::Moved);
        }
        t.touch(LogicalPoint::new(200.0, 100.0), TouchPhase::Ended);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(2000));
    };
    scroll(&t);
    assert!(title_y(&t).map_or(true, |y| y < top.unwrap()), "the page scrolled");
    t.press("Next");
    assert_eq!(title_y(&t), top, "Next shows the new lesson from its top");
    scroll(&t);
    t.press("Previous");
    assert_eq!(title_y(&t), top, "so does Previous");
}

#[test]
fn the_quiz_bubble_gives_the_meaning_and_the_word_follows_the_sentence() {
    let t = setup();
    // every sentence of the whole content, as the quiz shows it
    for p in &t.app.content.points {
        for s in &p.sentences {
            let key = format!("{}:{}", p.id, s.id);
            let d = t.app.ui.global::<Logic>().invoke_layout(key.into(), 1, "".into(), true, 360.0, 24.0);
            let aside: String = d.glyphs.iter().filter(|g| g.aside).map(|g| g.text.to_string()).collect();
            match s.hint_word() {
                Some(w) => assert_eq!(aside, format!("（{}）", w.iter().map(|x| x.0.as_str()).collect::<String>())),
                None => assert_eq!(aside, ""),
            }
        }
    }
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    let q = t.app.ui.get_quiz();
    let point = t.app.content.get(q.key.split(':').next().unwrap()).unwrap();
    assert_eq!(q.hint, point.meaning, "only the meaning, no form to put the word in");
}

#[test]
fn wrong_answer_typo_and_retry() {
    let t = setup();
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    t.type_and_enter("ぜんぜんちがう");
    assert_eq!(t.app.ui.get_quiz().verdict, 2);
    assert!(t.exists("Typo") && t.exists("Retry"));
    t.press("Retry");
    assert_eq!(t.app.ui.get_quiz().verdict, 0);
    assert_eq!(t.app.ui.get_quiz_input(), "");
    t.type_and_enter("ぜんぜんちがう");
    t.press("Typo");
    assert_eq!(t.app.ui.get_quiz().verdict, 1);
}

#[test]
fn romaji_preview_and_field_is_locked_after_a_right_answer() {
    let t = setup();
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    let shown = t.app.ui.invoke_quiz_edited("deshi".into());
    assert_eq!(shown, "deshi", "the field keeps the raw romaji");
    assert_eq!(t.app.ui.get_quiz_preview(), "でし", "the blank shows kana");
    let a = t.correct_answer();
    t.type_and_enter(&a);
    assert_eq!(t.app.ui.get_quiz().verdict, 1);
    // typing after a right answer is undone
    assert_eq!(t.app.ui.invoke_quiz_edited(format!("{a}x").into()), a.as_str());
    assert_eq!(t.app.ui.get_quiz().verdict, 1);
}

fn start_lesson_quiz(t: &T) {
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
}

#[test]
fn tapping_check_twice_with_nothing_typed_shows_the_answer() {
    let t = setup();
    start_lesson_quiz(&t);
    let id = t.app.state.borrow().session.as_ref().unwrap().point.clone().unwrap();
    // nothing typed: Check is there (not greyed out), a first tap only asks
    assert!(t.find("Check").accessible_enabled().unwrap_or(true));
    t.press("Check");
    assert_eq!(t.app.ui.get_quiz().verdict, 0);
    assert!(t.exists("Show answer") && !t.exists("Check"));
    // typing something puts Check back
    t.app.ui.set_quiz_input("a".into());
    slint::platform::update_timers_and_animations(); // (the event loop's turn: change handlers)
    assert!(t.exists("Check") && !t.exists("Show answer"));
    // and emptying it again asks again
    t.app.ui.set_quiz_input("".into());
    slint::platform::update_timers_and_animations();
    t.press("Check");
    assert_eq!(t.app.ui.get_quiz().verdict, 0);
    t.press("Show answer");
    let q = t.app.ui.get_quiz();
    assert!(q.verdict == 2 && q.gave_up && !q.rate);
    assert!(t.exists("The answer was") && !t.exists("You wrote"));
    assert!(!t.exists("Typo"), "nothing typed: no typo to fix");
    // Enter goes on; the point was missed
    t.app.ui.invoke_quiz_submit();
    let st = t.app.state.borrow();
    assert_ne!(st.session.as_ref().unwrap().point.as_deref(), Some(id.as_str()));
    let s = st.session.as_ref().unwrap();
    assert!(s.has_pending(&id), "comes back in this quiz");
}

#[test]
fn retry_after_showing_the_answer_takes_it_back() {
    let t = setup();
    start_lesson_quiz(&t);
    let id = t.app.state.borrow().session.as_ref().unwrap().point.clone().unwrap();
    t.press("Check");
    t.press("Show answer");
    t.press("Retry");
    assert_eq!(t.app.ui.get_quiz().verdict, 0, "back to answering");
    let a = t.correct_answer();
    t.type_and_enter(&a);
    let q = t.app.ui.get_quiz();
    assert!(q.verdict == 1 && q.rate && q.note.is_empty(), "a normal right answer, rated");
    t.press("Good");
    let st = t.app.state.borrow();
    assert!(!st.session.as_ref().unwrap().has_pending(&id), "not a miss");
}

#[test]
fn a_right_answer_after_retry_says_why_there_is_no_rating() {
    let t = setup();
    start_lesson_quiz(&t);
    let id = t.app.state.borrow().session.as_ref().unwrap().point.clone().unwrap();
    t.type_and_enter("ぜったいちがう");
    assert_eq!(t.app.ui.get_quiz().verdict, 2);
    t.press("Retry");
    let a = t.correct_answer();
    t.type_and_enter(&a);
    let q = t.app.ui.get_quiz();
    assert!(q.verdict == 1 && !q.rate, "missed already: no rating");
    assert!(t.exists("Next"));
    assert!(q.note.contains("comes back later"), "{}", q.note);
    t.press("Next");
    let st = t.app.state.borrow();
    assert!(st.session.as_ref().unwrap().has_pending(&id));
}

#[test]
fn a_right_answer_is_rated_with_four_buttons_and_logged_with_its_metadata() {
    let t = setup();
    start_lesson_quiz(&t);
    let id = t.app.state.borrow().session.as_ref().unwrap().point.clone().unwrap();
    clock::advance(2_500);
    let a = t.correct_answer();
    t.type_and_enter(&a);
    let q = t.app.ui.get_quiz();
    assert!(q.verdict == 1 && q.rate);
    assert!(!t.exists("Next"), "a rating, not Next");
    for b in ["Again", "Hard", "Good", "Easy"] {
        assert!(t.exists(b), "{b}");
    }
    // Enter doesn't skip the rating
    t.app.ui.invoke_quiz_submit();
    assert_eq!(t.app.state.borrow().session.as_ref().unwrap().point.as_deref(), Some(id.as_str()));
    assert!(t.app.state.borrow().progress.log.is_empty());
    t.press("Hard");
    let due_hard = {
        let st = t.app.state.borrow();
        let e = st.progress.log.last().unwrap().clone();
        assert_eq!((e.point.as_str(), e.rating, e.grade, e.level.as_str()), (id.as_str(), 2, 3, "New"));
        assert!(e.ms >= 2_500, "thinking time {}", e.ms);
        st.progress.card(&id).due - e.ts
    };
    assert_ne!(t.app.state.borrow().session.as_ref().unwrap().point.as_deref(), Some(id.as_str()), "next item");
    assert!(!t.app.ui.get_quiz().rate);
    // the schedule is that of a right answer, whatever the rating
    let p = Progress::in_memory();
    let right = bunpo_core::store::scheduler::grade(&p.card(&id), true, 0, p.settings.retention, 0);
    assert_eq!(due_hard, right.due);
    // a wrong answer goes on with Next, logged as Again
    t.type_and_enter("ぜんぜんちがう");
    assert!(!t.app.ui.get_quiz().rate && t.exists("Next"));
    t.press("Next");
    let st = t.app.state.borrow();
    assert_eq!((st.progress.log.last().unwrap().rating, st.progress.log.last().unwrap().grade), (1, 1));
}

#[test]
fn the_rating_buttons_fit_in_two_rows_on_narrow_screens() {
    let t = setup();
    t.app.ui.window().set_size(slint::LogicalSize::new(320.0, 700.0));
    start_lesson_quiz(&t);
    let a = t.correct_answer();
    t.type_and_enter(&a);
    let y = |l: &str| t.find(l).absolute_position().y;
    assert!(y("Good") > y("Again") && y("Easy") == y("Good") && y("Hard") == y("Again"));
    t.app.ui.window().set_size(slint::LogicalSize::new(420.0, 700.0));
    assert!(y("Good") == y("Again"), "one row when wide enough");
}

fn last_grade(t: &T) -> u8 {
    t.app.state.borrow().progress.log.last().unwrap().grade
}

#[test]
fn editing_a_wrong_answer_is_a_typo_fix() {
    let t = setup();
    start_lesson_quiz(&t);
    let a = t.correct_answer();
    let typo = format!("{a}x");
    t.type_and_enter(&typo);
    assert_eq!(t.app.ui.get_quiz().verdict, 2);
    // delete the extra character: back to answering, as a typo fix
    assert_eq!(t.app.ui.invoke_quiz_edited(a.as_str().into()), a.as_str());
    let q = t.app.ui.get_quiz();
    assert_eq!(q.verdict, 0);
    assert!(q.fixing_typo);
    assert!(t.exists("Fixing a typo: if the answer is right now, it counts as right."));
    t.app.ui.invoke_quiz_submit();
    assert_eq!(t.app.ui.get_quiz().verdict, 1);
    t.go_on();
    assert_eq!(last_grade(&t), 3, "counted as right");
}

#[test]
fn retry_after_a_wrong_answer_still_counts_as_missed() {
    let t = setup();
    start_lesson_quiz(&t);
    let point = t.app.state.borrow().session.as_ref().unwrap().point.clone().unwrap();
    t.type_and_enter("ぜんぜんちがう");
    t.press("Retry");
    assert_eq!(t.app.ui.get_quiz().verdict, 0);
    assert_eq!(t.app.ui.get_quiz_input(), "");
    let a = t.correct_answer();
    t.type_and_enter(&a);
    assert_eq!(t.app.ui.get_quiz().verdict, 1);
    t.go_on();
    assert_eq!(last_grade(&t), 1, "missed");
    assert_eq!(t.app.ui.get_quiz().done, 0, "it comes back later");
    let st = t.app.state.borrow();
    assert!(st.session.as_ref().unwrap().point.as_deref() != Some(point.as_str()));
}

#[test]
fn text_being_composed_on_the_keyboard_shows_and_counts() {
    let t = setup();
    start_lesson_quiz(&t);
    let a = t.correct_answer();
    let split = a.char_indices().nth(1).map(|(i, _)| i).unwrap_or(a.len());
    let (done, composing) = a.split_at(split);
    // the first kana confirmed, the rest still being composed (underlined on the keyboard)
    t.app.ui.set_quiz_input(done.into());
    t.app.ui.invoke_quiz_edited(done.into());
    t.app.ui.invoke_quiz_composing(done.into(), composing.into(), done.len() as i32);
    assert_eq!(t.app.ui.get_quiz_preview(), a.as_str(), "the blank shows the composition too");
    assert_eq!(t.app.ui.get_quiz_input(), done, "the field text itself is left alone");
    t.app.ui.invoke_quiz_submit();
    assert_eq!(t.app.ui.get_quiz().verdict, 1, "checked with the composition");
}

/// Regression: Check commits the composition into the field (Android does it when the field loses
/// focus) and the answer was checked with the composition added a second time (だ → だだ).
#[test]
fn a_composition_committed_by_check_is_not_counted_twice() {
    let t = setup();
    start_lesson_quiz(&t);
    let a = t.correct_answer();
    // all of it still being composed, nothing confirmed
    t.app.ui.invoke_quiz_composing("".into(), a.as_str().into(), 0);
    assert_eq!(t.app.ui.get_quiz_preview(), a.as_str());
    // Check: the keyboard's text lands in the field, then the answer is checked before the
    // "composition is empty now" notice arrives
    t.app.ui.set_quiz_input(a.as_str().into());
    t.app.ui.invoke_quiz_edited(a.as_str().into());
    assert_eq!(t.app.ui.get_quiz_preview(), a.as_str(), "not doubled in the blank either");
    t.app.ui.invoke_quiz_submit();
    let q = t.app.ui.get_quiz();
    assert_eq!((q.verdict, q.last_answer.as_str()), (1, a.as_str()));
}

#[test]
fn composition_goes_where_the_cursor_is() {
    let at = |p: &str, i| (p.to_string(), i);
    assert_eq!(with_composition("たべ", &at("", 3)), "たべ");
    assert_eq!(with_composition("たべ", &at("ます", 6)), "たべます");
    assert_eq!(with_composition("たべ", &at("ます", 3)), "たますべ");
    assert_eq!(with_composition("たべ", &at("ます", 99)), "たべます");
    assert_eq!(with_composition("たべ", &at("ま", 4)), "たまべ", "inside a character: before it");
}

#[test]
fn back_navigation_stack() {
    let t = setup();
    t.open_grammar();
    assert_eq!(t.screen(), SCREEN_LIST);
    t.press("だ");
    assert_eq!(t.screen(), SCREEN_DETAIL);
    assert_eq!(t.app.ui.get_notes().id, "da");
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_LIST);
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_HOME);
    assert!(!t.app.ui.invoke_go_back(), "back on home leaves the app");
}

#[test]
fn back_from_quiz_goes_home_and_keeps_graded_items() {
    let t = setup();
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    let a = t.correct_answer();
    t.type_and_enter(&a);
    t.go_on();
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_HOME);
    assert_eq!(t.app.ui.get_home().learned, 1, "the answered point is learned, the rest stay new");
}

/// Regression test for the Android back gesture: the system cancels the touch it steals,
/// and that must not count as a tap on the list item underneath.
#[test]
fn cancelled_touch_does_not_open_grammar_point() {
    let t = setup();
    t.open_grammar();
    let row = t.find("だ");
    let p = row.absolute_position();
    let s = row.size();
    let center = LogicalPoint::new(p.x + s.width / 2.0, p.y + s.height / 2.0);

    t.touch(center, TouchPhase::Started);
    t.touch(center, TouchPhase::Cancelled);
    assert_eq!(t.screen(), SCREEN_LIST, "a cancelled touch must not open the item");

    // control: a real tap still works
    t.touch(center, TouchPhase::Started);
    t.touch(center, TouchPhase::Ended);
    assert_eq!(t.screen(), SCREEN_DETAIL);
}

#[test]
fn settings_toggles_persist_and_control_reminders() {
    let dir = std::env::temp_dir().join(format!("bunpo-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("progress.json");
    let _ = std::fs::remove_file(&path);
    let t = setup_with(Progress::load(&path));
    t.learn_lesson();
    t.press("Settings");
    assert_eq!(t.screen(), SCREEN_SETTINGS);
    t.rec.clear();
    t.app.ui.invoke_set_notifications(false);
    assert_eq!(t.rec.reminder("grammar"), "cancel grammar");
    t.app.ui.invoke_set_notifications(true);
    let calls = t.rec.0.borrow().clone();
    assert!(calls.contains(&"permission".to_string()) && t.rec.reminder("grammar").starts_with("schedule"), "{calls:?}");
    t.app.ui.invoke_set_furigana(false);
    t.app.ui.invoke_set_batch(3);
    t.app.ui.invoke_set_retention(2);
    assert!(!t.app.ui.get_furigana());
    assert_eq!(t.app.ui.get_retention_index(), 2);
    let saved = Progress::load(&path);
    assert!(!saved.settings.furigana);
    assert_eq!(saved.settings.batch_size, 3);
    assert_eq!(saved.settings.retention, 0.95);
    assert_eq!(saved.cards.len(), 5);
    t.app.ui.invoke_go_home();
    assert!(t.exists("Learn 3 extra"), "5 learned today: the new goal of 3 is already reached");
}

#[test]
fn reset_point_and_reset_all() {
    let t = setup();
    t.learn_lesson();
    t.open_grammar();
    t.press("だ");
    assert!(t.app.ui.get_notes().can_reset);
    t.app.ui.invoke_reset_point();
    assert!(!t.app.ui.get_notes().can_reset);
    t.app.ui.invoke_go_home();
    assert_eq!(t.app.ui.get_home().learned, 4);
    t.rec.clear();
    t.app.ui.invoke_reset_all();
    assert_eq!(t.app.ui.get_home().learned, 0);
    assert_eq!((t.rec.reminder("grammar"), t.rec.reminder("words")), ("cancel grammar".into(), "cancel words".into()), "nothing left to remind about");
}

/// The whole SRS cycle through the UI, travelling in time between sessions:
/// learning steps 4h → 8h → 1d → 3d, then FSRS intervals; a mistake drops the point back.
#[test]
fn srs_over_weeks_through_the_ui() {
    let t = setup();
    t.learn_lesson();
    for (step, wait) in [4 * HOUR, 8 * HOUR, DAY, 3 * DAY].into_iter().enumerate() {
        t.wait(wait - 60_000);
        assert_eq!(t.app.ui.get_home().due, 0, "step {step}: not due a minute early");
        t.wait(120_000);
        assert_eq!(t.app.ui.get_home().due, 5, "step {step}: all due");
        t.press("Start reviews");
        t.finish_quiz(&[]);
        t.press("Home");
    }
    // graduated: next interval is FSRS-based, more than 3 days but capped at 3x
    let card = t.app.state.borrow().progress.card("da");
    assert_eq!(card.state, 2);
    let iv = card.interval_days();
    assert!(iv > 3.0 && iv <= 9.5, "first FSRS interval {iv}");
    t.app.ui.invoke_open_list();
    assert!(t.levels().iter().take(5).all(|l| l == "Seasoned" || l == "Adept"), "{:?}", &t.levels()[..5]);

    // next review: get one point wrong
    t.wait(10 * DAY);
    assert_eq!(t.app.ui.get_home().due, 5);
    t.press("Start reviews");
    t.finish_quiz(&["da"]);
    t.press("Home");
    let st = t.app.state.borrow();
    let da = st.progress.card("da");
    assert_eq!((da.state, da.lapses), (1, 1));
    assert_eq!(da.level_name(), "Beginner");
    let other = st.progress.card("desu");
    assert!(other.interval_days() > 9.0, "the others keep growing: {}", other.interval_days());
    drop(st);
    // an hour later only the missed point is due
    t.wait(HOUR + 60_000);
    assert_eq!(t.app.ui.get_home().due, 1);
    clock::reset();
}

#[test]
fn every_screen_renders_without_panicking() {
    let t = setup();
    t.learn_lesson();
    for f in [AppWindow::invoke_open_list, AppWindow::invoke_open_settings, AppWindow::invoke_go_home] {
        f(&t.app.ui);
        t.app.ui.window().request_redraw();
    }
    t.app.ui.invoke_open_detail("te_kudasai".into());
    t.app.ui.set_show_notes(true);
    t.app.ui.set_confirm_reset(true);
    assert!(t.exists("Reset"));
    t.app.ui.set_confirm_reset(false);
}

#[test]
fn resume_refreshes_due_counts() {
    let t = setup();
    t.learn_lesson();
    assert_eq!(t.app.ui.get_home().due, 0);
    clock::advance(5 * HOUR);
    t.rec.clear();
    on_resume();
    assert_eq!(t.app.ui.get_home().due, 5, "counts refresh when the app comes back");
    assert!(t.rec.reminder("grammar").starts_with("schedule"), "reminder re-armed: {:?}", t.rec.0.borrow());
    clock::reset();
}

#[test]
fn progress_per_level_and_list_headers() {
    use slint::Model;
    let t = setup();
    let rows = t.app.ui.get_home().level_rows;
    let names: Vec<String> = (0..rows.row_count()).map(|i| rows.row_data(i).unwrap().name.to_string()).collect();
    assert_eq!(names, ["N5", "N4", "N3", "N2", "N1"]);
    let total: i32 = (0..rows.row_count()).map(|i| rows.row_data(i).unwrap().total).sum();
    assert_eq!(total, t.app.ui.get_home().total);
    t.learn_lesson();
    let n5 = t.app.ui.get_home().level_rows.row_data(0).unwrap();
    assert_eq!(n5.learned, 5);

    for level in ["N5", "N4"] {
        t.app.ui.invoke_toggle_level(level.into());
    }
    let list = t.app.ui.get_grammar_list();
    let headers: Vec<String> = (0..list.row_count())
        .map(|i| list.row_data(i).unwrap().header.to_string())
        .filter(|h| !h.is_empty())
        .collect();
    assert_eq!(headers, ["JLPT N5", "JLPT N4", "JLPT N3", "JLPT N2", "JLPT N1"]);
    // headers are their own rows with "learned / total"; numbering restarts per level
    let rows: Vec<_> = (0..list.row_count()).map(|i| list.row_data(i).unwrap()).collect();
    assert_eq!(rows[0].num, "5 / 74", "N5 header counts learned points");
    let n4 = rows.iter().position(|r| r.header == "JLPT N4").unwrap();
    assert_eq!(rows[n4 + 1].num, "1");
}

#[test]
fn original_sentences_are_not_credited_to_tatoeba() {
    let t = setup();
    let mut originals = 0;
    for s in t.app.content.points.iter().flat_map(|p| &p.sentences) {
        let a = s.attribution(bunpo_core::i18n::Lang::En);
        if s.src == "app" {
            originals += 1;
            assert_eq!(a, "Example written for this app");
        } else {
            assert!(a.starts_with("Tatoeba #"), "{a}");
            assert!(s.id < 900_000_000, "Tatoeba ids are real ids: {}", s.id);
        }
    }
    assert!(originals > 100, "{originals}");
}

#[test]
fn stats_screen_pies_and_per_level_counts() {
    use slint::Model;
    let t = setup();
    t.learn_lesson();
    t.press("Stats");
    assert_eq!(t.screen(), SCREEN_STATS);
    let pies = t.app.ui.get_level_pies();
    assert_eq!(pies.row_count(), 5);
    let n5 = pies.row_data(0).unwrap();
    let counts: Vec<i32> = (0..6).map(|i| n5.counts.row_data(i).unwrap()).collect();
    assert_eq!(counts.iter().sum::<i32>(), n5.total, "every point is in exactly one stage");
    assert_eq!(counts[0], n5.total - 5, "the rest of N5 is still New");
    assert_eq!(counts[1], 5, "the five learned points are Beginners");
    assert_eq!(n5.learned, 5);
    assert_eq!(n5.slices.row_count(), 2, "two non-empty stages → two slices");
    let n4 = pies.row_data(1).unwrap();
    assert_eq!(n4.slices.row_count(), 1, "all New → one full grey circle");
    assert_eq!(t.app.ui.get_stage_colors().row_count(), 6);
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_HOME);
}

#[test]
fn start_level_choice_skips_lower_levels() {
    let t = setup();
    let total_new = t.app.ui.get_home().new_count;
    t.press("Settings");
    t.press("N2");
    assert_eq!(t.app.ui.get_start_level_index(), 3);
    assert_eq!(t.app.state.borrow().progress.settings.start_level, "N2");
    t.app.ui.invoke_go_home();
    let h = t.app.ui.get_home();
    assert_eq!(h.start_level, "N2");
    assert!(h.new_count < total_new && h.new_count == 105 + 95, "only N2 + N1 are offered: {}", h.new_count);
    // the first lesson is an N2 point, and skipped levels stay untouched
    t.press("Learn 5 new");
    let first = t.app.ui.get_lesson_point();
    assert_eq!(first.level, "N2");
    t.app.ui.invoke_go_home();
    t.learn_lesson();
    let st = t.app.state.borrow();
    assert_eq!(st.progress.cards.len(), 5);
    assert!(st.progress.cards.keys().all(|id| t.app.content.get(id).unwrap().level == "N2"));
    drop(st);
    let h = t.app.ui.get_home();
    assert_eq!(h.learned, 5);
    // switching back to N5 offers N5 again
    t.app.ui.invoke_set_start_level(0);
    t.app.ui.invoke_go_home();
    assert_eq!(t.app.ui.get_home().new_count, total_new - 5);
}

#[test]
fn nothing_left_from_chosen_level_shows_hint() {
    let mut p = Progress::in_memory();
    p.settings.start_level = "N1".into();
    let c = bunpo_core::content::Content::bundled();
    for pt in c.points.iter().filter(|x| x.level == "N1") {
        p.cards.insert(pt.id.clone(), bunpo_core::store::Card { state: 2, due: i64::MAX / 2, ..Default::default() });
    }
    let t = setup_with(p);
    let h = t.app.ui.get_home();
    assert_eq!(h.new_count, 0, "no wrap-around to lower levels");
    assert!(!t.find("Learn 0 new").accessible_enabled().unwrap());
}

#[test]
fn switching_to_french_translates_the_ui_and_is_remembered() {
    let t = setup();
    t.press("Settings");
    t.press("Français");
    assert_eq!(t.app.state.borrow().progress.settings.language, "fr");
    assert_eq!(t.app.ui.get_language_index(), 1);
    // @tr strings come from the bundled .po, Rust-built ones from the app
    // Slint strings (@tr) come from the bundled .po: the menu bar shows "Accueil"
    assert!(t.exists("Accueil") && t.exists("Réglages"), "Slint strings are translated");
    assert!(!t.exists("Home"));
    t.app.ui.invoke_go_home();
    assert!(t.exists("Réglages") && t.exists("Grammaire"));
    assert!(t.exists("Apprendre 5 nouveaux"), "Rust-built label is translated");
    // stage names in the grammar list
    t.press("Grammaire");
    t.press("JLPT N5");
    let list = t.app.ui.get_grammar_list();
    use slint::Model;
    assert_eq!(list.row_data(1).unwrap().level, "Nouveau"); // row 0 is the JLPT N5 header

    // the setting survives a restart
    let progress = std::mem::replace(&mut t.app.state.borrow_mut().progress, Progress::in_memory());
    let rec = t.rec.clone();
    drop(t);
    let app = build(progress, rec.clone()).expect("rebuild ui");
    app.ui.show().unwrap();
    let t = T { app, rec };
    assert!(t.exists("Réglages"));
    t.press("Réglages");
    t.press("English");
    assert!(t.exists("Home") && !t.exists("Accueil"));
}

#[test]
fn reminder_text_and_relative_times_in_french() {
    use bunpo_core::i18n::Lang;
    assert_eq!(reminder_text(Reminder::Grammar, Lang::Fr, 1), "1 révision de grammaire vous attend");
    assert_eq!(reminder_text(Reminder::Grammar, Lang::Fr, 3), "3 révisions de grammaire vous attendent");
    assert_eq!(reminder_text(Reminder::Grammar, Lang::En, 3), "3 grammar reviews are waiting");
    assert_eq!(reminder_text(Reminder::Words, Lang::En, 1), "1 word review is waiting");
    assert_eq!(reminder_text(Reminder::Words, Lang::Fr, 2), "2 révisions de vocabulaire vous attendent");
    let h = 3_600_000;
    assert_eq!(rel_time(Lang::Fr, 3 * h + 5 * 60_000, 0), "dans 3 h 5 min");
    assert_eq!(rel_time(Lang::Fr, 72 * h, 0), "dans 3 jours");
    assert_eq!(rel_time(Lang::En, 72 * h, 0), "in 3 days");
}

#[test]
fn every_ui_string_has_a_french_translation() {
    // every @tr("...") in the .slint must have a non-empty msgstr in the French catalog
    let slint = include_str!("../ui/app.slint");
    let po = include_str!("../lang/fr/LC_MESSAGES/bunpo-app.po");
    let unescape = |s: &str| s.replace("\\\"", "\"");
    let mut catalog = std::collections::HashMap::new();
    let mut id = None;
    for line in po.lines() {
        if let Some(rest) = line.strip_prefix("msgid \"") {
            id = Some(unescape(rest.trim_end_matches('"')));
        } else if let Some(rest) = line.strip_prefix("msgstr \"") {
            catalog.insert(id.take().unwrap(), unescape(rest.trim_end_matches('"')));
        }
    }
    let mut missing = vec![];
    for part in slint.split("@tr(\"").skip(1) {
        let mut end = 0;
        let b = part.as_bytes();
        while !(b[end] == b'"' && (end == 0 || b[end - 1] != b'\\')) {
            end += 1;
        }
        let msgid = unescape(&part[..end]);
        if catalog.get(&msgid).is_none_or(|s| s.is_empty()) {
            missing.push(msgid);
        }
    }
    assert!(missing.is_empty(), "no French for: {missing:?}");
}

#[test]
fn menu_bar_switches_tabs_and_back_goes_home() {
    let t = setup();
    t.press("Stats");
    assert_eq!(t.screen(), SCREEN_STATS);
    t.press("Settings");
    assert_eq!(t.screen(), SCREEN_SETTINGS);
    t.open_grammar();
    assert_eq!(t.screen(), SCREEN_LIST);
    // a grammar point opens on top of the list; Back returns to the list, then home
    t.press("だ");
    assert_eq!(t.screen(), SCREEN_DETAIL);
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_LIST);
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_HOME, "tabs don't stack up history");
    t.press("Settings");
    t.press("Home");
    assert_eq!(t.screen(), SCREEN_HOME);
}

#[test]
fn grammar_levels_fold_and_unfold() {
    use slint::Model;
    let t = setup();
    t.press("Grammar list");
    let count = |t: &T| t.app.ui.get_grammar_list().row_count();
    // every level starts folded: only the headers
    assert_eq!(count(&t), 5);
    assert!(t.app.ui.get_grammar_list().row_data(0).unwrap().collapsed);
    assert!(!t.exists("だ"));
    // open N5: its points appear under its header
    t.press("JLPT N5");
    assert_eq!(count(&t), 5 + 74);
    // opening survives leaving the tab
    t.press("Home");
    t.press("Grammar list");
    assert_eq!(count(&t), 5 + 74);
    t.press("JLPT N5");
    assert_eq!(count(&t), 5);
    t.press("JLPT N5");
    t.press("だ");
    assert_eq!(t.screen(), SCREEN_DETAIL);
}

// ------------------------------------------------------------------ layout (English and French)

/// Every button, text and list row must lie inside the window horizontally: a label that
/// is too long for its row pushes something off the side (as the quiz buttons once did in French).
fn assert_fits(t: &T, ctx: &str) {
    audit_ok(t, ctx, false);
}

/// The layout audit (see `bunpo_app::audit`) finds nothing wrong on screen.
fn audit_ok(t: &T, ctx: &str, strict_vertical: bool) {
    let issues = audit::audit(&t.app.ui, audit::Options { strict_vertical });
    let (w, h) = audit::window_size(&t.app.ui);
    assert!(issues.is_empty(), "{ctx} (window {w}x{h}):\n  {}", issues.join("\n  "));
}

/// Visit every screen and state of the app at the given window width and language.
fn check_every_screen(width: f32, french: bool) {
    check_every_screen_at(width, french, 1.0);
}

/// [`check_every_screen`] with the phone's font size setting at `text_scale`.
fn check_every_screen_at(width: f32, french: bool, text_scale: f32) {
    let mut p = Progress::in_memory();
    p.settings.language = if french { "fr" } else { "en" }.into();
    let t = setup_with(p);
    set_text_scale(&t.app.ui, text_scale);
    // tall enough that long screens (settings, grammar points) are laid out completely: the
    // element search only sees what is inside the window, not what is scrolled away
    t.app.ui.window().set_size(slint::LogicalSize::new(width, 4000.0));
    let lang = if french { "fr" } else { "en" };
    let check = |what: &str| assert_fits(&t, &format!("[{lang}, text x{text_scale}] {what}"));
    check("home");

    // a lesson: every page, then the quiz in every state
    t.app.ui.invoke_start_learn();
    let pages = t.app.ui.get_lesson_count();
    for i in 0..pages {
        check(&format!("lesson page {}", i + 1));
        t.app.ui.invoke_lesson_next();
    }
    assert_eq!(t.screen(), SCREEN_QUIZ);
    check("quiz, unanswered");
    // the longest grammar hint there is, in the bubble under the translation
    {
        let lang = if french { bunpo_core::i18n::Lang::Fr } else { bunpo_core::i18n::Lang::En };
        let c = &t.app.content;
        let longest = c
            .points
            .iter()
            .map(|p| p.meaning_in(lang).to_string())
            .max_by_key(|h| h.chars().count())
            .unwrap();
        let mut q = t.app.ui.get_quiz();
        q.hint = longest.as_str().into();
        t.app.ui.set_quiz(q);
        check("quiz, longest hint");
        let text = ElementHandle::find_by_accessible_label(&t.app.ui, &longest).next().expect("hint text");
        // too long for one line, it wraps instead of running off the side
        assert!(text.size().width <= width, "the longest hint fits the width: {longest}");
        if width < 380.0 {
            assert!(text.size().height > 25.0, "a hint this long wraps: {longest}");
        }
    }
    t.app.ui.invoke_go_home();
    check("home with a lesson quiz to resume");
    t.app.ui.invoke_resume();
    assert_eq!(t.screen(), SCREEN_QUIZ);
    t.type_and_enter("ぜんぜんちがう");
    check("quiz, wrong answer");
    // the longest "almost" hint there is
    {
        let longest = t.app.content.points.iter().filter_map(|p| p.nuance.clone()).map(|(e, f)| if french { f } else { e }).max_by_key(|n| n.chars().count()).unwrap();
        let mut q = t.app.ui.get_quiz();
        q.verdict = 0;
        q.nudge = format!("Ça pourrait aller, mais ici on cherche {longest}.").into();
        t.app.ui.set_quiz(q);
        check("quiz, longest nuance hint");
        t.type_and_enter("ぜんぜんちがう");
    }
    t.app.ui.set_show_notes(true);
    check("quiz, grammar notes");
    t.app.ui.set_show_notes(false);
    t.app.ui.invoke_open_report();
    t.app.ui.set_report_reason(3);
    check("quiz, report dialog");
    t.app.ui.set_show_report(false);
    t.app.ui.invoke_quiz_retry();
    let a = t.correct_answer();
    t.type_and_enter(&a);
    check("quiz, correct answer");
    t.go_on();
    t.finish_quiz(&[]);
    check("quiz finished");
    t.app.ui.invoke_go_home();
    check("home after a lesson");

    // reviews (some due a few hours later)
    clock::advance(5 * HOUR);
    t.app.ui.invoke_go_home();
    check("home with reviews due");
    t.app.ui.invoke_start_reviews();
    check("reviews");
    t.app.ui.invoke_go_home();
    check("home with reviews to resume");
    t.app.ui.invoke_resume();
    t.type_and_enter("ぜんぜんちがう");
    t.go_on();
    // answer the others until the missed one comes back as practice
    while !t.app.ui.get_quiz().practising {
        let a = t.correct_answer();
        t.type_and_enter(&a);
        t.go_on();
    }
    check("reviews, practising a missed point");
    t.app.ui.invoke_go_home();

    // tabs
    t.app.ui.invoke_open_list();
    check("grammar list");
    let first = t.app.content.points[0].id.clone();
    t.app.ui.invoke_open_detail(first.into());
    check("grammar point");
    t.app.ui.set_confirm_reset(true);
    check("reset point dialog");
    t.app.ui.set_confirm_reset(false);
    t.app.ui.invoke_toggle_level("N5".into());
    t.app.ui.invoke_open_list();
    check("grammar list, N5 folded");
    t.app.ui.invoke_open_stats();
    check("stats");
    // a leech with the longest title and meaning there is
    {
        let lang = if french { bunpo_core::i18n::Lang::Fr } else { bunpo_core::i18n::Lang::En };
        let p = t.app.content.points.iter().max_by_key(|p| p.title_in(lang).chars().count() + p.meaning_in(lang).chars().count()).unwrap();
        let mut st = t.app.state.borrow_mut();
        make_leech(&mut st.progress, &p.id);
    }
    t.app.ui.invoke_go_home();
    t.app.ui.invoke_open_stats();
    check("stats with a leech");
    t.app.ui.invoke_open_settings();
    check("settings");
    t.app.ui.set_confirm_reset(true);
    check("reset all dialog");
    t.app.ui.set_confirm_reset(false);
    t.app.ui.set_confirm_import(true);
    check("import dialog");
    t.app.ui.set_confirm_import(false);
    t.app.ui.set_confirm_delete_reports(true);
    check("delete shared reports dialog");
    t.app.ui.set_confirm_delete_reports(false);
    t.app.ui.set_backup_status("Une erreur s'est produite, rien n'a été modifié.".into());
    check("settings with a backup message");
    // start level above N5: the learn card gets its extra lines
    t.app.ui.invoke_set_start_level(4);
    t.app.ui.invoke_go_home();
    check("home, lessons from N1");

    // words: a lesson's pages, then its flashcards in every state
    t.app.ui.invoke_start_vocab_learn();
    assert_eq!(t.screen(), SCREEN_VOCAB_LESSON);
    for i in 0..t.app.ui.get_vocab_lesson_count() {
        check(&format!("word lesson page {}", i + 1));
        t.app.ui.invoke_vocab_lesson_next();
    }
    assert_eq!(t.screen(), SCREEN_VOCAB_QUIZ);
    check("word card, forward");
    t.app.ui.invoke_vocab_reveal();
    check("word card, forward, answer shown");
    // the longest meaning and the longest word there are, both ways
    {
        let v = &t.app.state.borrow().vocab;
        let lang = if french { bunpo_core::i18n::Lang::Fr } else { bunpo_core::i18n::Lang::En };
        let meaning = v.words.iter().map(|w| w.meaning(lang)).max_by_key(|m| m.chars().count()).unwrap().to_string();
        let long = v.words.iter().max_by_key(|w| w.word.chars().count()).unwrap();
        let mut q = t.app.ui.get_vocab_quiz();
        q.word.meaning = meaning.as_str().into();
        q.word.text = long.word.as_str().into();
        q.word.chars = long.word.chars().count() as i32;
        q.word.segs = slint::ModelRc::new(slint::VecModel::from(vec![RubySeg { text: long.word.as_str().into(), ruby: long.reading.as_str().into() }]));
        q.word.also = "足、脚（あし）、肢".into();
        for reverse in [false, true] {
            q.reverse = reverse;
            t.app.ui.set_vocab_quiz(q.clone());
            check(&format!("word card with the longest meaning and word, reverse={reverse}"));
        }
    }
    while t.screen() == SCREEN_VOCAB_QUIZ && !t.app.ui.get_vocab_quiz().finished {
        t.app.ui.invoke_vocab_reveal();
        t.app.ui.invoke_vocab_grade(3);
    }
    check("words done");
}

#[test]
fn every_screen_fits_large_text_pixel_8a_english() {
    check_every_screen_at(411.0, false, MAX_TEXT_SCALE);
}

#[test]
fn every_screen_fits_large_text_pixel_8a_french() {
    check_every_screen_at(411.0, true, MAX_TEXT_SCALE);
}

#[test]
fn every_screen_fits_large_text_narrow_phone_english() {
    check_every_screen_at(360.0, false, MAX_TEXT_SCALE);
}

#[test]
fn every_screen_fits_large_text_narrow_phone_french() {
    check_every_screen_at(360.0, true, MAX_TEXT_SCALE);
}

#[test]
fn text_scale_follows_the_phone_but_within_bounds() {
    let t = setup();
    let theme = || t.app.ui.global::<Theme>().get_text_scale();
    assert_eq!(theme(), 1.0);
    set_text_scale(&t.app.ui, 1.15);
    assert_eq!(theme(), 1.15);
    set_text_scale(&t.app.ui, 2.0);
    assert_eq!(theme(), MAX_TEXT_SCALE);
    set_text_scale(&t.app.ui, 0.85); // smaller than normal: kept at normal
    assert_eq!(theme(), 1.0);
    set_text_scale(&t.app.ui, f32::NAN);
    assert_eq!(theme(), 1.0);
}

// the smallest width Android allows (a small phone, or a bigger one with "display size" at the max)
#[test]
fn every_screen_fits_smallest_phone_english() {
    check_every_screen(320.0, false);
}

#[test]
fn every_screen_fits_smallest_phone_french() {
    check_every_screen(320.0, true);
}

#[test]
fn every_screen_fits_large_text_smallest_phone_english() {
    check_every_screen_at(320.0, false, MAX_TEXT_SCALE);
}

#[test]
fn every_screen_fits_large_text_smallest_phone_french() {
    check_every_screen_at(320.0, true, MAX_TEXT_SCALE);
}

// a tablet, or a phone held sideways
#[test]
fn every_screen_fits_tablet_english() {
    check_every_screen(800.0, false);
}

#[test]
fn every_screen_fits_tablet_french() {
    check_every_screen_at(800.0, true, MAX_TEXT_SCALE);
}

#[test]
fn every_screen_fits_pixel_8a_english() {
    check_every_screen(411.0, false);
}

#[test]
fn every_screen_fits_pixel_8a_french() {
    check_every_screen(411.0, true);
}

#[test]
fn every_screen_fits_narrow_phone_english() {
    check_every_screen(360.0, false);
}

#[test]
fn every_screen_fits_narrow_phone_french() {
    check_every_screen(360.0, true);
}

// ------------------------------------------------------------------ export / import

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("bunpo-ui-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn export_saves_then_hands_the_file_to_the_platform() {
    let dir = tmp_dir("export");
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0)); // whole settings page in view
    t.app.state.borrow_mut().progress.settings.batch_size = 3; // unsaved change
    t.press("Settings");
    t.press("Export progress");
    let last = t.rec.last();
    assert!(last.starts_with("export ") && last.contains("progress.json bunpo-progress-20"), "{last}");
    assert!(last.ends_with(".json"));
    // saved first, so the exported file is up to date
    assert_eq!(Progress::load(&dir.join("progress.json")).settings.batch_size, 3);
    // the picker reports back through backup-result.txt, read when the app resumes
    std::fs::write(dir.join("backup-result.txt"), "exported").unwrap();
    on_resume();
    assert_eq!(t.app.ui.get_backup_status(), "Progress exported.");
    assert!(!dir.join("backup-result.txt").exists());
}

#[test]
fn import_asks_first_then_loads_the_picked_file() {
    let dir = tmp_dir("import");
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0)); // whole settings page in view
    t.press("Settings");
    t.press("Import progress");
    assert!(t.app.ui.get_confirm_import(), "asks before replacing anything");
    assert_ne!(t.rec.last(), "pick-import");
    t.press("Choose a file");
    assert_eq!(t.rec.last(), "pick-import");

    // the picked file: another phone's progress, in French, with two learned points
    let mut other = Progress::in_memory();
    other.settings.language = "fr".into();
    for id in ["da", "desu"] {
        other.cards.insert(id.into(), bunpo_core::store::Card { state: 2, due: i64::MAX / 2, ..Default::default() });
    }
    std::fs::write(dir.join("progress.import.json"), serde_json::to_string(&other).unwrap()).unwrap();
    on_resume();
    assert_eq!(t.app.ui.get_backup_status(), "Progression importée\u{a0}: 2 points appris.".replace('\u{a0}', " "));
    assert_eq!(t.app.ui.get_home().learned, 2);
    assert_eq!(t.app.ui.get_language_index(), 1, "imported settings apply at once");
    assert!(t.exists("Accueil"), "UI switched to French");
    assert!(!dir.join("progress.import.json").exists());
    assert!(dir.join("progress.json.before-import").exists());
}

#[test]
fn importing_a_wrong_file_changes_nothing() {
    let dir = tmp_dir("bad-import");
    let mut p = Progress::load(&dir.join("progress.json"));
    p.settings.batch_size = 10;
    p.save();
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    std::fs::write(dir.join("progress.import.json"), "my shopping list").unwrap();
    on_resume();
    assert_eq!(t.app.ui.get_backup_status(), "Import failed: this is not a progress file.");
    assert_eq!(t.app.state.borrow().progress.settings.batch_size, 10);
    assert!(!dir.join("progress.import.json").exists());
}


// ------------------------------------------------------------------ sentence reports

#[test]
fn report_a_sentence_then_export_the_reports() {
    let dir = tmp_dir("report");
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    assert!(!t.exists("Report"), "only after answering");
    t.type_and_enter("ぜんぜんちがう");
    t.press("Report");
    assert!(t.app.ui.get_show_report());
    let (point, sentence) = {
        let st = t.app.state.borrow();
        let (p, s) = st.session.as_ref().unwrap().current(&t.app.content).unwrap();
        (p.id.clone(), s.clone())
    };
    assert_eq!(t.app.ui.get_report_sentence(), sentence.ja.as_str());
    assert!(!t.find("Save report").accessible_enabled().unwrap_or(true), "a reason is needed first");
    t.press("My answer should have been accepted");
    t.app.ui.set_report_note("  maybe a valid variant  ".into());
    t.press("Save report");
    assert!(!t.app.ui.get_show_report());
    assert!(t.exists("Reported") && !t.exists("Report"), "can't report the same sentence twice");

    let r = t.app.state.borrow().progress.reports[0].clone();
    assert_eq!((r.point.as_str(), r.sentence), (point.as_str(), sentence.id));
    assert_eq!((r.reason.as_str(), r.note.as_str(), r.answer.as_str()), ("answer-rejected", "maybe a valid variant", "ぜんぜんちがう"));
    assert_eq!(Progress::load(&dir.join("progress.json")).reports.len(), 1, "saved at once");

    t.app.ui.invoke_go_home();
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0));
    t.press("Settings");
    t.press("Share reports (1)");
    let last = t.rec.last();
    assert!(last.starts_with("share ") && last.contains("reports-export.json bunpo-reports-20"), "{last}");
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("reports-export.json")).unwrap()).unwrap();
    let item = &json["reports"][0];
    assert_eq!(item["japanese"], sentence.ja.as_str());
    assert_eq!(item["reason"], "answer-rejected");
    assert!(item["point_title"].as_str().unwrap().len() > 0);
}

#[test]
fn a_lesson_can_be_reported_and_the_report_says_what_it_showed() {
    let dir = tmp_dir("lesson-report");
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    t.press("Learn 5 new");
    t.press("Next");
    let id = t.app.ui.get_lesson_point().id.to_string();
    t.press("Report");
    assert!(t.app.ui.get_show_report() && t.exists("Report this lesson"));
    assert!(t.exists("The explanation is wrong or unclear") && !t.exists("The translation is wrong"));
    t.press("An example is wrong (say which in the note)");
    t.app.ui.set_report_note("the second one".into());
    t.press("Save report");
    assert!(!t.app.ui.get_show_report());
    assert_eq!(t.screen(), SCREEN_LESSON, "still on the lesson");
    assert!(t.exists("Reported"), "once per lesson");
    let r = t.app.state.borrow().progress.reports[0].clone();
    assert_eq!((r.point.as_str(), r.sentence, r.reason.as_str(), r.note.as_str()), (id.as_str(), 0, "example", "the second one"));
    // the other lessons can still be reported
    t.press("Next");
    assert!(t.exists("Report") && !t.exists("Reported"));

    let json: serde_json::Value = serde_json::from_str(&reports_json(&t.app.content, &t.app.state.borrow().progress)).unwrap();
    let item = &json["reports"][0];
    assert_eq!((item["kind"].as_str(), item["reason"].as_str()), (Some("lesson"), Some("example")));
    assert!(!item["explanation"].as_str().unwrap().is_empty());
    assert_eq!(item["examples"].as_array().unwrap().len(), 4);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn no_export_reports_button_without_reports() {
    let t = setup();
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0));
    t.press("Settings");
    assert!(t.exists("Export progress"));
    assert!(!t.exists("Share reports (0)"));
}

// ------------------------------------------------------------------ stats: streak, forecast, leeches

fn make_leech(p: &mut Progress, id: &str) {
    let now = clock::now_ms();
    p.cards.insert(id.into(), bunpo_core::store::Card { state: 1, due: now + HOUR, learned_at: now - 10 * DAY, ..Default::default() });
    for i in 0..4 {
        p.log.push(bunpo_core::store::LogEntry { point: id.into(), sentence: 1, ts: now - 9 * DAY + i * DAY, grade: if i == 2 { 3 } else { 1 }, ..Default::default() });
    }
}

#[test]
fn stats_show_streak_forecast_and_leeches() {
    let t = setup();
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0));
    t.learn_lesson(); // today: 5 answers, 5 cards due in 4 hours
    make_leech(&mut t.app.state.borrow_mut().progress, "da");
    t.press("Stats");
    // today, plus the leech's reviews 9 to 6 days ago
    assert_eq!(t.app.ui.get_streak_line(), "Streak: 1 day · best: 4 days");
    let fc: Vec<i32> = t.app.ui.get_forecast().iter().map(|b| b.count).collect();
    assert_eq!(fc.len(), 7);
    assert_eq!(fc.iter().sum::<i32>(), 5, "the leech is due in an hour, the 4 others in 4 hours: {fc:?}");
    let cells = t.app.ui.get_activity();
    assert_eq!(cells.row_count(), ACTIVITY_WEEKS * 7);
    let today = cells.iter().filter(|c| c.level >= 0).last().unwrap();
    assert!(today.label.ends_with(": 5 reviews"), "{}", today.label);
    let leeches = t.app.ui.get_leeches();
    assert_eq!(leeches.row_count(), 1);
    assert_eq!(leeches.row_data(0).unwrap().mistakes, "3 / 5");
    t.press(&leeches.row_data(0).unwrap().title);
    assert_eq!(t.screen(), SCREEN_DETAIL);
    assert_eq!(t.app.ui.get_notes().title, leeches.row_data(0).unwrap().title);
}

#[test]
fn no_leech_section_without_leeches() {
    let t = setup();
    t.learn_lesson();
    t.press("Stats");
    assert_eq!(t.app.ui.get_leeches().row_count(), 0);
    assert!(!t.exists("Leeches"));
}

// ------------------------------------------------------------------ dictionary lookups

#[test]
fn word_chips_after_answering_open_the_dictionary() {
    let t = setup();
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    let words = {
        let st = t.app.state.borrow();
        st.session.as_ref().unwrap().current(&t.app.content).unwrap().1.words.clone()
    };
    assert!(!words.is_empty());
    assert!(!t.exists("Look up in Takoboto"), "no chips before answering (they would give hints)");
    let a = t.correct_answer();
    t.type_and_enter(&a);
    assert!(t.exists("Look up in Takoboto"));
    // the word may also be a text in the sentence: press the chip (a button)
    ElementHandle::find_by_accessible_label(&t.app.ui, &words[0])
        .find(|e| e.accessible_role() == Some(i_slint_core::items::AccessibleRole::Button))
        .expect("a chip for the first word")
        .invoke_accessible_default_action();
    assert_eq!(t.rec.last(), format!("lookup {}", words[0]));
}

#[test]
fn chip_rows_fit_the_width_and_keep_the_order() {
    let words: Vec<String> = ["私", "お金", "返す", "頼む", "彼", "聞こえる", "ふり", "タクシー", "ストレス"].iter().map(|s| s.to_string()).collect();
    for width in [120.0, 200.0, 330.0, 1000.0] {
        let rows = chip_rows(&words, width, 16.0);
        assert_eq!(rows.concat(), words);
        for r in &rows {
            let w: f32 = r.iter().map(|w| w.chars().count() as f32 * 16.0 + 24.0).sum::<f32>() + 8.0 * (r.len() as f32 - 1.0);
            assert!(r.len() == 1 || w <= width, "{r:?} is {w} wide, more than {width}");
        }
    }
    assert_eq!(chip_rows(&words, 1000.0, 16.0).len(), 1);
}

// ------------------------------------------------------------------ haptics

#[test]
fn checked_answers_vibrate_unless_turned_off() {
    let t = setup();
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    t.type_and_enter("ぜんぜんちがう");
    assert_eq!(t.rec.last(), "haptic false");
    t.app.ui.invoke_quiz_retry();
    let a = t.correct_answer();
    t.type_and_enter(&a);
    assert_eq!(t.rec.last(), "haptic true");
    t.go_on();

    assert!(t.app.ui.get_haptics(), "on by default");
    t.app.ui.invoke_set_haptics(false);
    assert!(!t.app.state.borrow().progress.settings.haptics);
    t.rec.clear();
    let a = t.correct_answer();
    t.type_and_enter(&a);
    assert!(!t.rec.0.borrow().iter().any(|e| e.starts_with("haptic")));
}

// ------------------------------------------------------------------ leaving reviews halfway

fn due_reviews_setup(path: &std::path::Path) -> T {
    let t = setup_with(Progress::load(path));
    for _ in 0..3 {
        t.learn_lesson();
    }
    t.wait(5 * HOUR);
    assert_eq!(t.app.ui.get_home().due, 15);
    t
}

#[test]
fn leaving_reviews_halfway_can_be_resumed_even_after_a_restart() {
    let dir = tmp_dir("resume");
    let path = dir.join("progress.json");
    let t = due_reviews_setup(&path);
    t.press("Start reviews");
    // 4 answered and moved on, the 5th answered but left on screen: it counts too
    for i in 0..5 {
        let a = t.correct_answer();
        t.type_and_enter(&a);
        if i < 4 {
            t.go_on();
        }
    }
    assert_eq!(t.app.ui.get_quiz().done, 4);
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_HOME);
    let home = t.app.ui.get_home();
    assert_eq!((home.due, home.resume_reviews, home.due_after), (10, 10, 0));
    assert!(t.exists("Resume reviews (10 left)") && t.exists("10 left"));
    assert!(!t.exists("Start reviews"));

    // the app is closed and opened again
    drop(t);
    // (one platform per thread: rebuild the app only)
    let rec = Rc::new(Recorder::default());
    let app = build(Progress::load(&path), rec.clone()).expect("build ui");
    app.ui.window().set_size(slint::LogicalSize::new(400.0, 860.0));
    app.ui.show().unwrap();
    let t = T { app, rec };
    assert_eq!(t.app.ui.get_home().resume_reviews, 10);
    t.press("Resume reviews (10 left)");
    assert_eq!(t.screen(), SCREEN_QUIZ);
    assert_eq!((t.app.ui.get_quiz().done, t.app.ui.get_quiz().total), (5, 15));
    t.finish_quiz(&[]);
    t.press("Home");
    let home = t.app.ui.get_home();
    assert_eq!((home.due, home.resume_reviews), (0, 0));
    assert!(t.exists("Start reviews"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_missed_review_comes_back_as_practice_and_can_be_resumed() {
    let dir = tmp_dir("practice");
    let t = due_reviews_setup(&dir.join("progress.json"));
    t.press("Start reviews");
    let first = t.app.state.borrow().session.as_ref().unwrap().point.clone().unwrap();
    t.type_and_enter("ぜんぜんちがう");
    t.go_on();
    for _ in 0..14 {
        assert!(!t.app.ui.get_quiz().practising);
        let a = t.correct_answer();
        t.type_and_enter(&a);
        t.go_on();
    }
    // every point was answered once; the missed one is practice now, and not counted as done
    assert_eq!(t.app.state.borrow().session.as_ref().unwrap().point.clone().unwrap(), first);
    assert_eq!(t.app.ui.get_quiz().done, 14);
    assert!(t.exists("14 / 15"));
    assert!(t.app.ui.get_quiz().practising);
    assert!(t.exists("Missed earlier: practice only, not graded again."));
    t.app.ui.invoke_go_home();
    let home = t.app.ui.get_home();
    assert_eq!((home.due, home.resume_reviews), (0, 1), "graded, but it can still be practised");
    assert!(t.exists("1 left") && !t.exists("0 due"), "the card counts what is left to do, not 0");
    // a review that becomes due meanwhile: shown after the paused ones, then joins them
    t.app.state.borrow_mut().progress.cards.get_mut(&first).unwrap().due = 0;
    t.app.ui.invoke_go_home();
    assert_eq!(t.app.ui.get_home().due_after, 0, "the missed one is in the session already");
    let other = t.app.state.borrow().progress.cards.keys().find(|k| **k != first).unwrap().clone();
    t.app.state.borrow_mut().progress.cards.get_mut(&other).unwrap().due = 0;
    t.app.ui.invoke_go_home();
    assert_eq!(t.app.ui.get_home().due_after, 1);
    assert!(t.exists("Then 1 more due"));
    t.press("Resume reviews (1 left)");
    assert!(t.exists("14 / 16"), "the new one joined the reviews");
    for _ in 0..2 {
        let a = t.correct_answer();
        t.type_and_enter(&a);
        t.go_on();
    }
    assert!(t.app.ui.get_quiz().finished);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_lesson_quiz_left_halfway_can_be_resumed() {
    let t = setup();
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    let a = t.correct_answer();
    t.type_and_enter(&a);
    t.go_on();
    t.app.ui.invoke_go_home();
    assert_eq!(t.app.ui.get_home().resume_lesson, 4);
    t.press("Resume the lesson quiz (4 left)");
    assert_eq!(t.screen(), SCREEN_QUIZ);
    assert!(t.app.ui.get_quiz().lesson);
    t.finish_quiz(&[]);
    t.press("Home");
    assert_eq!(t.app.ui.get_home().learned, 5);
    assert_eq!(t.app.ui.get_home().resume_lesson, 0);
}

// ------------------------------------------------------------------ daily goal

#[test]
fn lesson_size_is_a_daily_goal_then_extra_lessons() {
    let t = setup();
    let home = t.app.ui.get_home();
    assert_eq!(home.learn_label, "Learn 5 new");
    assert_eq!(home.goal_line, "Today: 0 / 5 new points");
    // a lesson quiz left after 2 points: 3 left for today
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    for _ in 0..2 {
        let a = t.correct_answer();
        t.type_and_enter(&a);
        t.go_on();
    }
    t.app.ui.invoke_go_home();
    t.app.state.borrow_mut().progress.paused = None; // not resumed: a new lesson
    t.app.ui.invoke_go_home();
    let home = t.app.ui.get_home();
    assert_eq!((home.learn_label.as_str(), home.goal_line.as_str()), ("Learn 3 new", "Today: 2 / 5 new points"));
    t.learn_lesson();
    let home = t.app.ui.get_home();
    assert_eq!(home.learn_label, "Learn 5 extra");
    assert!(home.goal_line.starts_with("Daily goal reached (5 / 5)"), "{}", home.goal_line);
    t.learn_lesson();
    assert_eq!(t.app.ui.get_home().learned, 10);
    assert!(t.app.ui.get_home().goal_line.starts_with("Daily goal reached (10 / 5)"));
    // the next day the goal starts again
    t.wait(24 * HOUR);
    assert_eq!(t.app.ui.get_home().learn_label, "Learn 5 new");
}

#[test]
fn tapping_the_sentence_puts_the_keyboard_in_the_answer_field() {
    let t = setup();
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    t.type_and_enter("xx");
    assert_eq!(t.app.ui.get_quiz().verdict, 2);
    // the notes take the focus away from the field
    t.press("Grammar note");
    t.press("Close");
    let typed = |t: &T| {
        t.app.ui.window().dispatch_event(WindowEvent::KeyPressed { text: "a".into() });
        t.app.ui.window().dispatch_event(WindowEvent::KeyReleased { text: "a".into() });
        t.app.ui.get_quiz_input().to_string()
    };
    assert_eq!(typed(&t), "xx", "the field is not focused");
    // a real tap on the sentence
    let el = t.find("Answer here");
    let (p, s) = (el.absolute_position(), el.size());
    let at = LogicalPoint::new(p.x + s.width / 2.0, p.y + s.height / 2.0);
    t.touch(at, TouchPhase::Started);
    t.touch(at, TouchPhase::Ended);
    // (the test set the text without moving the cursor: the key lands at the start)
    assert_eq!(typed(&t).replace('a', ""), "xx");
    assert_eq!(t.app.ui.get_quiz_input().chars().filter(|&c| c == 'a').count(), 1, "typing goes to the answer field");
    assert!(t.app.ui.get_quiz().fixing_typo);
    // once right, there is nothing to type
    let a = t.correct_answer();
    t.type_and_enter(&a);
    assert_eq!(t.app.ui.get_quiz().verdict, 1);
    assert!(!t.exists("Answer here"));
}

#[test]
fn holding_an_icon_button_shows_its_name_without_pressing_it() {
    let t = setup();
    t.press("Learn 5 new");
    for _ in 0..4 {
        t.press("Next");
    }
    t.press("Start quiz");
    t.type_and_enter("xx");
    let label_shown = |t: &T| {
        ElementHandle::find_by_accessible_label(&t.app.ui, "Typo")
            .any(|e| e.accessible_role() == Some(i_slint_core::items::AccessibleRole::Text))
    };
    let el = t.find("Typo");
    let (p, s) = (el.absolute_position(), el.size());
    let at = LogicalPoint::new(p.x + s.width / 2.0, p.y + s.height / 2.0);
    // held: the name shows after a moment; lifting the finger doesn't press it
    t.touch(at, TouchPhase::Started);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(200));
    assert!(!label_shown(&t), "not on a quick tap");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    assert!(label_shown(&t));
    t.touch(at, TouchPhase::Ended);
    assert!(!label_shown(&t));
    assert_eq!(t.app.ui.get_quiz().verdict, 2, "not pressed");
    // a tap presses it
    t.touch(at, TouchPhase::Started);
    t.touch(at, TouchPhase::Ended);
    assert_eq!(t.app.ui.get_quiz().verdict, 1, "typo: counted as right");
}

#[test]
fn the_day_starts_at_the_hour_picked_in_the_settings() {
    let t = setup();
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0)); // whole settings page in view
    t.press("Settings");
    assert!(t.exists("0:00"));
    for _ in 0..4 {
        t.press("Start the day later");
    }
    assert!(t.exists("4:00"));
    assert_eq!(t.app.state.borrow().progress.settings.day_start, 4);
    for _ in 0..5 {
        t.press("Start the day earlier");
    }
    assert!(t.exists("23:00"), "it wraps around midnight");
    assert_eq!(t.app.state.borrow().progress.settings.day_start, 23);

    // a point learned at 1 AM: today with a midnight start, yesterday's with a 4:00 start
    let now = clock::now_ms();
    let day = clock::local_day(now);
    let mut first_hour = now;
    while clock::local_day(first_hour - HOUR) == day {
        first_hour -= HOUR;
    }
    let mut p = Progress::in_memory();
    let id = t.app.content.points[0].id.clone();
    let mut card = p.card(&id);
    card.state = 1;
    card.learned_at = first_hour + HOUR;
    p.cards.insert(id, card);
    let at_2am = first_hour + 2 * HOUR;
    p.settings.day_start = 0;
    assert_eq!(bunpo_app::learned_today(&p, at_2am), 1);
    p.settings.day_start = 4;
    assert_eq!(bunpo_app::learned_today(&p, at_2am), 1, "2 AM is still the same (previous) day");
    assert_eq!(bunpo_app::learned_today(&p, first_hour + 5 * HOUR), 0, "a new day since 4:00");
}

// ------------------------------------------------------------------ "almost" hints

/// Open a review of `pid` on the first of its sentences that `pick` accepts.
fn quiz_on(t: &T, pid: &str, pick: impl Fn(&bunpo_core::content::Sentence) -> bool) -> bunpo_core::content::Sentence {
    let p = t.app.content.get(pid).unwrap();
    let s = p.sentences.iter().find(|s| pick(s)).unwrap_or_else(|| panic!("no fitting sentence for {pid}")).clone();
    {
        let mut st = t.app.state.borrow_mut();
        let mut sess = bunpo_core::session::Session::new(&t.app.content, &st.progress, vec![pid.to_string()], false);
        sess.sentence = Some(s.id);
        st.progress.paused = Some(sess);
    }
    t.app.ui.invoke_resume();
    assert_eq!(t.screen(), SCREEN_QUIZ);
    s
}

#[test]
fn another_point_that_fits_gets_a_nuance_hint_every_time() {
    let t = setup();
    let s = quiz_on(&t, "node", |s| !s.alts.is_empty());
    t.type_and_enter(&s.alts[0]);
    let q = t.app.ui.get_quiz();
    assert_eq!(q.verdict, 0, "not graded: try again");
    assert!(q.nudge.starts_with("That could work, but here we're looking for the softer"), "{}", q.nudge);
    assert!(!q.nudge.contains("ので"), "the hint doesn't give the answer away");
    // not a mistake: the same answer again gets the hint again
    t.type_and_enter(&s.alts[0]);
    assert_eq!(t.app.ui.get_quiz().verdict, 0);
    // a wrong answer is wrong
    t.type_and_enter("ぜんぜんちがう");
    assert_eq!(t.app.ui.get_quiz().verdict, 2);
}

#[test]
fn a_cause_you_blame_for_one_you_are_grateful_for_gets_a_nuance_hint() {
    let t = setup();
    let s = quiz_on(&t, "okage_de", |s| s.alts.iter().any(|a| a == "せいで"));
    t.type_and_enter("seide");
    let q = t.app.ui.get_quiz();
    assert_eq!(q.verdict, 0, "not wrong: try again");
    assert!(q.nudge.contains("a cause you are grateful for"), "{}", q.nudge);
    let a = t.correct_answer();
    t.type_and_enter(&a);
    assert_eq!(t.app.ui.get_quiz().verdict, 1);
    let _ = s;
}

#[test]
fn missing_particle_and_wrong_form_get_a_hint_then_count_if_right() {
    let t = setup();
    let s = quiz_on(&t, "temo_ii", |s| s.parts.iter().any(|(k, _)| k == "も"));
    let without: String = s.parts.iter().filter(|(k, _)| k != "も").map(|(k, _)| k.as_str()).collect();
    t.type_and_enter(&without);
    let q = t.app.ui.get_quiz();
    assert_eq!((q.verdict, q.nudge.as_str()), (0, "Almost! Check the particle."));
    let a = t.correct_answer();
    t.type_and_enter(&a);
    assert_eq!(t.app.ui.get_quiz().verdict, 1);
    t.go_on();
    assert_eq!(last_grade(&t), 3, "a free retry: right on the second try counts as right");

    let t2 = &t;
    // a verb long enough to recognise (み of 見る alone is too short to tell)
    let s = quiz_on(t2, "mashita", |s| s.answers.iter().any(|a| a.ends_with("ました") && a.chars().count() >= 6 && a.chars().all(bunpo_core::kana::is_kana)));
    let kana = s.answers.iter().find(|a| a.chars().all(bunpo_core::kana::is_kana)).unwrap();
    let present = format!("{}ます", kana.strip_suffix("ました").unwrap());
    t.type_and_enter(&present);
    assert_eq!(t.app.ui.get_quiz().nudge, "Almost! Right word, check the form: tense.");
}

// ------------------------------------------------------------------ layout audit and e2e hook

#[test]
fn e2e_commands_find_buttons_and_audit_the_screen() {
    let t = setup();
    let scale = t.app.ui.window().scale_factor();
    let r = audit::command(&t.app.ui, "where Learn 5 new");
    let parts: Vec<&str> = r.split(' ').collect();
    assert_eq!(&parts[..2], ["where", "on"], "{r}");
    let (x, y): (f32, f32) = (parts[2].parse().unwrap(), parts[3].parse().unwrap());
    let (w, h) = audit::window_size(&t.app.ui);
    assert!(x > 0.0 && x < w * scale && y > 0.0 && y < h * scale, "{r}");
    assert_eq!(audit::command(&t.app.ui, "where Nothing like this"), "where none \"Nothing like this\"");
    let b = audit::command(&t.app.ui, "buttons");
    for l in ["Learn 5 new", "Home", "Grammar list", "Stats", "Settings"] {
        assert!(b.contains(l), "{l} missing from {b}");
    }
    assert!(!b.contains("Start reviews"), "disabled buttons are not listed: {b}");
    assert_eq!(audit::command(&t.app.ui, "audit home"), "audit home ok");
    assert_eq!(audit::command(&t.app.ui, "audit home strict"), "audit home ok");
}

#[test]
fn the_audit_catches_what_doesnt_fit() {
    let t = setup();
    // far too narrow: things stick out and texts don't fit
    t.app.ui.window().set_size(slint::LogicalSize::new(150.0, 860.0));
    let r = audit::command(&t.app.ui, "audit narrow");
    assert!(r.starts_with("audit narrow FAIL") && r.contains("off-screen"), "{r}");
    // the hint bubble of a quiz, open over the screen: only the dialog is checked
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 860.0));
    start_lesson_quiz(&t);
    t.app.ui.set_show_notes(true);
    let els = audit::elements(&t.app.ui);
    assert!(els.iter().any(|e| e.label == "Close"));
    assert!(!els.iter().any(|e| e.label == "Check"), "the quiz under the dialog is not checked");
}

#[test]
fn the_e2e_hook_runs_only_with_its_marker() {
    let t = setup();
    let dir = tmp_dir("e2e-hook");
    assert!(start_e2e_hook(&t.app.ui, dir.clone()).is_none(), "off without the marker");
    std::fs::write(dir.join("e2e.on"), "").unwrap();
    let hook = start_e2e_hook(&t.app.ui, dir.clone());
    assert!(hook.is_some());
    std::fs::write(dir.join("e2e.cmd"), "where Stats\naudit home\n").unwrap();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(300));
    assert!(!dir.join("e2e.cmd").exists(), "the command was read");
    drop(hook);
    std::fs::remove_dir_all(dir).ok();
}

// ------------------------------------------------------------------ every button, pressed

/// A progress like the emulator tests use: points learned, reviews due, a leech, a report.
fn crawl_progress(french: bool) -> Progress {
    let t = setup();
    t.learn_lesson();
    let mut p = std::mem::replace(&mut t.app.state.borrow_mut().progress, Progress::in_memory());
    drop(t);
    for c in p.cards.values_mut() {
        c.due = clock::now_ms() - 1000;
    }
    let leech = p.cards.keys().next().unwrap().clone();
    make_leech(&mut p, &leech);
    p.reports.push(bunpo_core::store::Report { point: leech, reason: "translation".into(), ..Default::default() });
    p.settings.language = if french { "fr" } else { "en" }.into();
    p.paused = None;
    p
}

/// Something observable about the app: what is on screen, platform calls, saved progress.
fn fingerprint(t: &T) -> String {
    let st = t.app.state.borrow();
    format!(
        "{} | {} calls | {} cards {} reports {:?}",
        audit::command(&t.app.ui, "digest"),
        t.rec.0.borrow().len(),
        st.progress.cards.len(),
        st.progress.reports.len(),
        serde_json::to_string(&st.progress.settings).unwrap_or_default()
    )
}

/// The control with this label and role; inside the open dialog if there is one (the screen
/// behind it may have a button with the same label).
fn find_control(t: &T, label: &str, role: i_slint_core::items::AccessibleRole) -> Option<ElementHandle> {
    use i_slint_backend_testing::ElementQuery;
    let all = ElementQuery::from_root(&t.app.ui).find_all();
    let dialog = all
        .iter()
        .filter(|e| e.accessible_role() == Some(i_slint_core::items::AccessibleRole::Groupbox) && e.accessible_label().is_some_and(|l| l == "dialog"))
        .last()
        .cloned();
    let scope = match dialog {
        Some(d) => d.query_descendants().find_all(),
        None => all,
    };
    scope.into_iter().find(|e| e.accessible_role() == Some(role) && e.accessible_label().is_some_and(|l| l.trim() == label))
}

/// Press every enabled button and switch of every state, each on a fresh app in that state:
/// nothing panics, something changes, and the screen it leads to passes the layout audit.
fn press_every_control(french: bool) {
    let progress = crawl_progress(french);
    let json = serde_json::to_string(&progress).unwrap();
    type Goto = Box<dyn Fn(&T)>;
    let wrong = |t: &T| {
        t.app.ui.invoke_start_reviews();
        t.type_and_enter("ぜんぜんちがう");
    };
    let states: Vec<(&str, Goto)> = vec![
        ("home", Box::new(|_| {})),
        ("settings", Box::new(|t| t.app.ui.invoke_open_settings())),
        ("grammar list", Box::new(|t| t.app.ui.invoke_open_list())),
        ("grammar point", Box::new(|t| t.app.ui.invoke_open_detail(t.app.content.points[0].id.clone().into()))),
        ("stats", Box::new(|t| t.app.ui.invoke_open_stats())),
        ("lesson", Box::new(|t| t.app.ui.invoke_start_learn())),
        ("reviews", Box::new(|t| t.app.ui.invoke_start_reviews())),
        ("reviews, wrong answer", Box::new(wrong)),
        ("reviews, right answer", Box::new(move |t| {
            wrong(t);
            t.app.ui.invoke_quiz_typo();
        })),
        ("grammar notes", Box::new(move |t| {
            wrong(t);
            t.app.ui.set_show_notes(true);
        })),
        ("report dialog", Box::new(move |t| {
            wrong(t);
            t.app.ui.invoke_open_report();
        })),
        ("reset point dialog", Box::new(|t| {
            let id = t.app.state.borrow().progress.cards.keys().next().unwrap().clone();
            t.app.ui.invoke_open_detail(id.into());
            t.app.ui.set_confirm_reset(true);
        })),
        ("reset all dialog", Box::new(|t| {
            t.app.ui.invoke_open_settings();
            t.app.ui.set_confirm_reset(true);
        })),
    ];
    // a real file: export needs one
    let dir = tmp_dir(if french { "crawl-fr" } else { "crawl-en" });
    let path = dir.join("progress.json");
    let fresh = |goto: &Goto| -> T {
        std::fs::write(&path, &json).unwrap();
        fastrand::seed(7); // the same review order and sentences every time
        let rec = Rc::new(Recorder::default());
        let app = build(Progress::load(&path), rec.clone()).expect("build ui");
        app.ui.window().set_size(slint::LogicalSize::new(400.0, 4000.0));
        app.ui.show().unwrap();
        let t = T { app, rec };
        goto(&t);
        t
    };
    let mut pressed = 0;
    for (name, goto) in &states {
        let t = fresh(goto);
        audit_ok(&t, &format!("{name}"), false);
        let controls: Vec<audit::El> =
            audit::elements(&t.app.ui).into_iter().filter(|e| audit::is_control(e.role) && e.enabled).collect();
        assert!(!controls.is_empty(), "{name}: no buttons?");
        drop(t);
        for c in controls {
            let t = fresh(goto);
            let before = fingerprint(&t);
            let e = find_control(&t, &c.label, c.role).unwrap_or_else(|| panic!("{name}: '{}' is gone", c.label));
            e.invoke_accessible_default_action();
            let after = fingerprint(&t);
            // tapping the sentence only moves the focus (and opens the keyboard on a phone):
            // tested on its own, in tapping_the_sentence_puts_the_keyboard_in_the_answer_field
            let focus_only = ["Answer here", "Répondre ici"].contains(&c.label.as_str());
            assert!(after != before || c.checked || focus_only, "{name}: '{}' did nothing", c.label);
            audit_ok(&t, &format!("{name}, after '{}'", c.label), false);
            pressed += 1;
        }
    }
    assert!(pressed > 60, "only {pressed} controls pressed");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn every_control_on_every_screen_does_something_english() {
    press_every_control(false);
}

#[test]
fn every_control_on_every_screen_does_something_french() {
    press_every_control(true);
}

/// Sentences with Latin letters or digits: each character has its own box, sized from an estimate
/// of its width; the glyph must fit it (else it runs into its neighbour).
#[test]
fn latin_letters_and_digits_fit_their_boxes() {
    let t = setup();
    let mut n = 0;
    let points: Vec<(String, Vec<u64>)> = t
        .app
        .content
        .points
        .iter()
        .map(|p| (p.id.clone(), p.sentences.iter().filter(|s| s.ja.chars().any(|c| c.is_ascii_alphanumeric())).map(|s| s.id).collect()))
        .collect();
    for (pid, ids) in points {
        for sid in ids {
            quiz_on(&t, &pid, |s| s.id == sid);
            let a = t.correct_answer();
            t.type_and_enter(&a); // revealed: the whole sentence is drawn
            assert_fits(&t, &format!("{pid} sentence {sid}"));
            n += 1;
        }
    }
    assert!(n > 20, "only {n} sentences with Latin letters or digits");
}

// ------------------------------------------------------------------ update check

/// GitHub's answer about the latest release.
fn release_json(tag: &str, prerelease: bool) -> String {
    format!(
        r#"{{"tag_name":"{tag}","draft":false,"prerelease":{prerelease},"body":"Faster reviews.","html_url":"https://github.com/o/r/releases/tag/{tag}",
            "assets":[{{"name":"bunpo-srs-arm64.apk","browser_download_url":"https://github.com/o/r/releases/download/{tag}/bunpo-srs-arm64.apk"}}]}}"#
    )
}

impl T {
    /// GitHub answers the pending request; the app picks it up on its next poll.
    fn github_answers(&self, status: i32, etag: &str, body: &str) {
        *self.rec.1.answer.borrow_mut() = Some((status, etag.into(), body.into()));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    }
    /// The settings, whole page in view.
    fn open_settings(&self) {
        self.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0));
        self.press("Settings");
    }
    fn requests(&self) -> Vec<String> {
        self.rec.0.borrow().iter().filter(|c| c.starts_with("get ")).cloned().collect()
    }
}

#[test]
fn a_build_without_a_repository_never_goes_online() {
    let t = setup();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(3));
    assert!(!t.exists("New versions"));
    assert!(t.requests().is_empty());
    t.open_settings();
    assert!(t.exists(&format!("Version {VERSION}")), "the version is shown anyway");
    assert!(!t.exists("Look for new versions on GitHub (once a day)"));
}

#[test]
fn the_app_asks_once_and_no_means_no_request() {
    let t = setup_full(Progress::in_memory(), Some("o/r"));
    assert!(t.exists("New versions"));
    t.press("No thanks");
    assert!(!t.exists("New versions"), "asked once");
    assert_eq!(t.app.state.borrow().progress.settings.check_updates, Some(false));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(3));
    on_resume();
    assert!(t.requests().is_empty());
    t.open_settings();
    assert!(t.exists("Look for new versions on GitHub (once a day)") && !t.app.ui.get_check_updates());
    assert!(!t.exists("Check now"));
}

#[test]
fn a_new_release_is_offered_on_the_home_screen() {
    let t = setup_full(Progress::in_memory(), Some("o/r"));
    t.press("Check for updates");
    assert_eq!(t.requests(), ["get https://api.github.com/repos/o/r/releases/latest "]);
    t.github_answers(200, "\"e1\"", &release_json("v99.0.0", false));
    assert!(t.exists("Version 99.0.0 is available"));
    assert!(t.exists("Faster reviews."), "with its notes");
    t.press("Download and install");
    assert_eq!(t.rec.last(), "download https://github.com/o/r/releases/download/v99.0.0/bunpo-srs-arm64.apk 99.0.0");
    *t.rec.1.download.borrow_mut() = String::new(); // the installer took it (and the user said no)
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    t.press("Not now");
    assert!(!t.exists("Version 99.0.0 is available"));
    assert_eq!(t.app.state.borrow().progress.update.skipped, "99.0.0");
    // the settings still say it exists
    t.open_settings();
    assert!(t.exists("Version 99.0.0 is available."));
}

#[test]
fn pre_releases_and_older_versions_are_not_offered() {
    let t = setup_full(Progress::in_memory(), Some("o/r"));
    t.press("Check for updates");
    t.github_answers(200, "", &release_json("v99.0.0", true));
    assert!(!t.exists("Version 99.0.0 is available"));
    t.open_settings();
    t.press("Check now");
    t.github_answers(200, "", &release_json("v0.0.1", false));
    assert!(t.exists("This is the latest version."));
}

#[test]
fn the_check_runs_once_a_day_and_sends_the_last_etag() {
    let t = setup_full(Progress::in_memory(), Some("o/r"));
    t.press("Check for updates");
    t.github_answers(200, "\"e1\"", &release_json("v0.0.1", false));
    clock::advance(5 * HOUR);
    on_resume();
    assert_eq!(t.requests().len(), 1, "not again the same day");
    clock::advance(20 * HOUR);
    on_resume();
    assert_eq!(t.requests().last().unwrap(), "get https://api.github.com/repos/o/r/releases/latest \"e1\"");
    // no answer (offline): given up after a while, tried again at the next opening
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    clock::advance(40_000);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    t.open_settings();
    assert!(t.exists("Couldn't reach GitHub. The app will try again later."));
    on_resume();
    assert_eq!(t.requests().len(), 3);
}

/// The question and a new version's card, on a narrow phone with the largest text.
fn update_cards_fit(french: bool) {
    let mut p = Progress::in_memory();
    p.settings.language = if french { "fr" } else { "en" }.into();
    let t = setup_full(p, Some("o/r"));
    set_text_scale(&t.app.ui, 1.3);
    t.app.ui.window().set_size(slint::LogicalSize::new(320.0, 3000.0));
    assert_fits(&t, "the question about updates");
    t.app.ui.invoke_answer_updates(true);
    t.github_answers(200, "", &release_json("v99.0.0", false));
    assert!(t.app.ui.get_home().update_version == "99.0.0");
    assert_fits(&t, "a new version");
}

#[test]
fn the_update_cards_fit_narrow_screens() {
    update_cards_fit(false);
}

#[test]
fn the_update_cards_fit_narrow_screens_in_french() {
    update_cards_fit(true);
}

// ------------------------------------------------------------------ vocabulary

impl T {
    /// Read a word lesson to its end and start its flashcards.
    fn read_word_lesson(&self) {
        self.press("Learn 10 new words");
        assert_eq!(self.screen(), SCREEN_VOCAB_LESSON);
        while self.screen() == SCREEN_VOCAB_LESSON {
            self.app.ui.invoke_vocab_lesson_next();
        }
    }
    /// Show the answer, then grade it.
    fn grade_word(&self, grade: &str) {
        self.press("Show answer");
        self.press(grade);
    }
}

#[test]
fn home_offers_words_next_to_grammar() {
    let t = setup();
    let h = t.app.ui.get_home();
    assert_eq!((h.vocab_due, h.vocab_learned), (0, 0));
    assert!(h.vocab_total > 7000 && h.vocab_new == h.vocab_total);
    assert!(t.exists("0 words due") && t.exists("Today: 0 / 10 new words"));
    assert!(!t.find("Review words").accessible_enabled().unwrap());
    assert!(h.vocab_source.contains("tanos.co.uk"), "the word lists are credited");
}

#[test]
fn a_word_lesson_shows_each_word_then_asks_it_both_ways() {
    let t = setup();
    t.press("Learn 10 new words");
    assert_eq!(t.app.ui.get_vocab_lesson_count(), 10);
    let first = t.app.ui.get_vocab_word();
    assert!(!first.meaning.is_empty() && first.level == "N5");
    t.press("Next");
    assert_ne!(t.app.ui.get_vocab_word().text, first.text);
    t.press("Previous");
    assert_eq!(t.app.ui.get_vocab_word().text, first.text);
    for _ in 0..9 {
        t.press("Next");
    }
    t.press("Start quiz");
    assert_eq!(t.screen(), SCREEN_VOCAB_QUIZ);
    let q = t.app.ui.get_vocab_quiz();
    assert_eq!((q.total, q.done, q.reverse, q.revealed), (20, 0, false, false));
    assert_eq!(q.word.text, first.text, "the first word comes first, its meaning asked");
    assert!(!t.exists("Good"), "grades only once the answer is shown");
    t.press("Show answer");
    let q = t.app.ui.get_vocab_quiz();
    assert!(q.revealed);
    // when each grade brings it back
    let delays: Vec<String> = q.delays.iter().map(|d| d.to_string()).collect();
    assert_eq!(delays, ["1 h", "3 h", "4 h", "8 h"]);
    t.press("Good");
    assert_eq!(t.app.ui.get_vocab_quiz().done, 1);
    // forward cards first, then the same words the other way
    for _ in 1..10 {
        t.grade_word("Good");
    }
    let q = t.app.ui.get_vocab_quiz();
    assert!(q.reverse && q.word.text == first.text);
}

#[test]
fn a_word_answered_again_comes_back_until_known() {
    let t = setup();
    t.read_word_lesson();
    let first = t.app.ui.get_vocab_quiz().word.text;
    t.grade_word("Again");
    assert_eq!(t.app.ui.get_vocab_quiz().done, 0, "not cleared");
    for _ in 0..19 {
        t.grade_word("Easy");
    }
    let q = t.app.ui.get_vocab_quiz();
    assert_eq!((q.word.text, q.grading), (first, false), "back at the end, as practice");
    t.press("Show answer");
    assert!(t.exists("Practice: this answer doesn't change its schedule."));
    assert!(t.app.ui.get_vocab_quiz().delays.iter().all(|d| d.is_empty()));
    t.press("Good");
    assert!(t.app.ui.get_vocab_quiz().finished);
    assert!(t.exists("Words done!") && t.exists("19 / 20 cards known on the first try."));
    t.press("Home");
    let h = t.app.ui.get_home();
    assert_eq!((h.vocab_learned, h.vocab_due), (10, 0));
    assert!(t.exists("Today: 10 / 10 new words") && t.exists("Learn 10 extra words"));
    // the missed card is due in an hour, the others later
    clock::advance(HOUR + 60_000);
    on_resume();
    assert_eq!(t.app.ui.get_home().vocab_due, 1);
    clock::advance(8 * HOUR);
    on_resume();
    assert_eq!(t.app.ui.get_home().vocab_due, 20);
}

#[test]
fn word_reviews_grade_the_cards_due() {
    let t = setup();
    t.read_word_lesson();
    for _ in 0..20 {
        t.grade_word("Good");
    }
    t.press("Home");
    clock::advance(5 * HOUR);
    on_resume();
    assert!(t.exists("20 words due"));
    t.press("Review words");
    let q = t.app.ui.get_vocab_quiz();
    assert_eq!((q.title.as_str(), q.total), ("Words", 20));
    let card = |t: &T| {
        let s = t.app.state.borrow();
        let id = s.vocab_session.as_ref().unwrap().current().unwrap().to_string();
        s.progress.vocab[&id].clone()
    };
    let before = card(&t);
    t.grade_word("Hard");
    // Hard keeps it on its step
    let st = t.app.state.borrow();
    let after = st.progress.vocab.values().find(|c| c.reps == 2).unwrap();
    assert_eq!(after.step, before.step);
    drop(st);
    // leaving halfway keeps what was answered; the rest stays due
    t.app.ui.invoke_go_home();
    assert_eq!(t.app.ui.get_home().vocab_due, 19);
}

#[test]
fn word_reviews_have_a_reminder_of_their_own() {
    let t = setup();
    t.read_word_lesson();
    for _ in 0..20 {
        t.grade_word("Good");
    }
    let r = t.rec.reminder("words");
    assert!(r.starts_with("schedule words ") && r.ends_with(" 20 20 word reviews are waiting"), "{r}");
    assert_eq!(t.rec.reminder("grammar"), "cancel grammar", "no grammar learned");
}
#[test]
fn words_follow_the_daily_goal_and_the_start_level() {
    let mut p = Progress::in_memory();
    p.settings.language = "fr".into();
    let t = setup_with(p);
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0));
    t.press("Réglages");
    t.press("20 nouveaux mots par jour");
    assert_eq!(t.app.state.borrow().progress.settings.vocab_goal, 20);
    t.press("N3");
    t.app.ui.invoke_go_home();
    assert!(t.exists("Apprendre 20 nouveaux mots"));
    t.press("Apprendre 20 nouveaux mots");
    let w = t.app.ui.get_vocab_word();
    assert_eq!(w.level, "N3");
    // N3 has no French meanings yet: English
    let st = t.app.state.borrow();
    let word = st.vocab.get(&w.id).unwrap();
    assert_eq!(w.meaning, word.en.as_str());
}

#[test]
fn french_meanings_are_shown_in_french() {
    let mut p = Progress::in_memory();
    p.settings.language = "fr".into();
    let t = setup_with(p);
    t.press("Apprendre 10 nouveaux mots");
    let w = t.app.ui.get_vocab_word();
    let st = t.app.state.borrow();
    let word = st.vocab.words.iter().find(|x| x.level == "N5").unwrap();
    assert_eq!((w.meaning.as_str(), w.text.as_str()), (word.fr.as_str(), word.word.as_str()));
}

// ------------------------------------------------------------------ more edges: hints, backups, audit

#[test]
fn almost_hints_read_right_in_both_languages() {
    use bunpo_core::hints::{Aspect, Nudge};
    use bunpo_core::i18n::Lang;
    let c = bunpo_core::content::Content::bundled();
    let with = c.points.iter().find(|p| p.nuance.is_some()).unwrap();
    let without = c.points.iter().find(|p| p.nuance.is_none()).unwrap();
    let (en, fr) = (Lang::En, Lang::Fr);
    let (e, f) = with.nuance.clone().unwrap();
    assert_eq!(nudge_text(en, &Nudge::Nuance, with), format!("That could work, but here we're looking for {e}."));
    assert_eq!(nudge_text(fr, &Nudge::Nuance, with), format!("Ça pourrait aller, mais ici on cherche {f}."));
    assert!(nudge_text(en, &Nudge::Nuance, without).contains("not the grammar point practised here"));
    assert!(nudge_text(fr, &Nudge::Nuance, without).contains("pas le point de grammaire"));
    assert_eq!(nudge_text(en, &Nudge::Particle, with), "Almost! Check the particle.");
    assert_eq!(nudge_text(fr, &Nudge::Particle, with), "Presque ! Vérifie la particule.");
    assert_eq!(nudge_text(en, &Nudge::Form(vec![]), with), "Almost! Right word, but check its form.");
    assert!(nudge_text(fr, &Nudge::Form(vec![]), with).starts_with("Presque !"));
    let all = Nudge::Form(vec![Aspect::Tense, Aspect::Politeness, Aspect::TeForm, Aspect::Negative]);
    let en_all = nudge_text(en, &all, with);
    for name in ["tense", "politeness", "て-form", "positive or negative"] {
        assert!(en_all.contains(name), "{en_all}");
    }
    let fr_all = nudge_text(fr, &all, with);
    for name in ["temps", "politesse", "forme en て", "affirmatif ou négatif"] {
        assert!(fr_all.contains(name), "{fr_all}");
    }
}

#[test]
fn backup_outcomes_are_reported_in_the_app_language() {
    let dir = tmp_dir("outcomes");
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    for (lang, outcome, want) in [
        ("en", "cancelled", "Cancelled."),
        ("fr", "cancelled", "Annulé."),
        ("fr", "exported", "Progression exportée."),
        ("en", "error: no space", "Something went wrong, nothing was changed."),
        ("fr", "", "Une erreur s'est produite, rien n'a été modifié."),
    ] {
        t.app.state.borrow_mut().progress.settings.language = lang.into();
        std::fs::write(dir.join("backup-result.txt"), outcome).unwrap();
        let msg = check_backup_files(&mut t.app.state.borrow_mut());
        assert_eq!(msg.as_deref(), Some(want), "{lang} {outcome:?}");
        assert!(check_backup_files(&mut t.app.state.borrow_mut()).is_none(), "read once");
    }
}

#[test]
fn nothing_to_pick_up_without_a_progress_file() {
    let t = setup();
    assert!(check_backup_files(&mut t.app.state.borrow_mut()).is_none());
}

#[test]
fn the_update_status_is_french_too() {
    let mut p = Progress::in_memory();
    p.settings.language = "fr".into();
    let t = setup_full(p, Some("o/r"));
    t.app.ui.invoke_answer_updates(true);
    t.github_answers(0, "", "");
    assert_eq!(t.app.ui.get_update_status(), "GitHub n'a pas pu être joint. L'appli réessaiera plus tard.");
    t.app.ui.invoke_check_updates_now();
    assert_eq!(t.app.ui.get_update_status(), "Vérification…");
    t.github_answers(200, "", &release_json("v0.0.1", false));
    assert_eq!(t.app.ui.get_update_status(), "C'est la dernière version.");
    t.app.ui.invoke_check_updates_now();
    t.github_answers(200, "", &release_json("v99.1.0", false));
    assert_eq!(t.app.ui.get_update_status(), "La version 99.1.0 est disponible.");
    assert!(t.exists("La version 99.1.0 est disponible"), "the home card, translated");
}

#[test]
fn turning_the_update_check_off_hides_the_offer_and_stops_checking() {
    let t = setup_full(Progress::in_memory(), Some("o/r"));
    t.press("Check for updates");
    t.github_answers(200, "", &release_json("v99.0.0", false));
    assert!(t.exists("Version 99.0.0 is available"));
    t.app.ui.invoke_set_check_updates(false);
    assert!(!t.exists("Version 99.0.0 is available"));
    assert_eq!(t.app.ui.get_update_status(), "");
    clock::advance(3 * DAY);
    on_resume();
    t.app.ui.invoke_check_updates_now();
    assert_eq!(t.requests().len(), 1, "no request while it is off");
}

#[test]
fn the_audit_catches_a_screen_that_does_not_fit() {
    let t = setup();
    // far too narrow for the home screen: texts cut or buttons off the side
    t.app.ui.window().set_size(slint::LogicalSize::new(120.0, 860.0));
    let issues = audit::audit(&t.app.ui, audit::Options { strict_vertical: false });
    assert!(!issues.is_empty(), "a 120 px wide window passed the audit");
    assert!(audit::command(&t.app.ui, "audit home").starts_with("audit home FAIL"));
    // back to a phone's width: clean again
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 860.0));
    assert!(audit::audit(&t.app.ui, audit::Options { strict_vertical: false }).is_empty());
}

#[test]
fn e2e_commands_answer_and_unknown_ones_say_so() {
    let t = setup();
    let ui = &t.app.ui;
    assert!(audit::command(ui, "where Settings").starts_with("where on "));
    assert_eq!(audit::command(ui, "where No such button"), "where none \"No such button\"");
    assert_eq!(audit::command(ui, "audit home"), "audit home ok");
    assert!(audit::command(ui, "buttons").contains("Learn 5 new"));
    assert!(audit::command(ui, "texts").contains("Reviews"));
    assert!(audit::command(ui, "count").starts_with("count all="));
    assert_eq!(audit::command(ui, "frobnicate"), "unknown command \"frobnicate\"");
    // the digest changes with the screen and only then
    let d1 = audit::command(ui, "digest");
    assert_eq!(audit::command(ui, "digest"), d1);
    t.press("Settings");
    assert_ne!(audit::command(ui, "digest"), d1);
}

// ------------------------------------------------------------------ more edges: words

#[test]
fn a_grade_before_the_answer_is_shown_does_nothing() {
    let t = setup();
    t.read_word_lesson();
    t.app.ui.invoke_vocab_grade(4);
    let q = t.app.ui.get_vocab_quiz();
    assert_eq!((q.done, q.revealed), (0, false));
    assert!(t.app.state.borrow().progress.vocab_log.is_empty());
}

#[test]
fn word_reviews_with_nothing_due_do_not_start() {
    let t = setup();
    t.app.ui.invoke_start_vocab_reviews();
    assert_eq!(t.screen(), SCREEN_HOME);
    assert!(t.app.state.borrow().vocab_session.is_none());
}

#[test]
fn leaving_a_word_lesson_before_its_cards_learns_nothing() {
    let t = setup();
    let before = t.app.ui.get_home().vocab_new;
    t.press("Learn 10 new words");
    assert!(!t.find("Previous").accessible_enabled().unwrap(), "nothing before the first word");
    t.press("Next");
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_HOME);
    assert_eq!(t.app.ui.get_home().vocab_new, before);
    assert!(t.app.state.borrow().progress.vocab.is_empty());
}

#[test]
fn leaving_word_cards_halfway_keeps_the_answers_given() {
    let t = setup();
    t.read_word_lesson();
    for _ in 0..3 {
        t.grade_word("Good");
    }
    assert!(t.app.ui.invoke_go_back());
    assert_eq!(t.screen(), SCREEN_HOME);
    let st = t.app.state.borrow();
    assert!(st.vocab_session.is_none());
    assert_eq!(st.progress.vocab_log.len(), 3);
    drop(st);
    let h = t.app.ui.get_home();
    assert_eq!(h.vocab_learned, 3, "three words answered forward");
    assert!(t.exists("Today: 3 / 10 new words") && t.exists("Learn 7 new words"));
}

#[test]
fn the_finished_word_screen_leads_home() {
    let t = setup();
    t.read_word_lesson();
    for _ in 0..20 {
        t.grade_word("Easy");
    }
    assert!(t.exists("20 / 20 cards known on the first try."));
    t.press("Home");
    assert_eq!(t.screen(), SCREEN_HOME);
}

#[test]
fn a_word_card_shows_its_note_and_other_spellings() {
    let t = setup();
    {
        let mut st = t.app.state.borrow_mut();
        st.vocab_session = Some(bunpo_core::vocab::VocabSession::new(vec!["結婚|けっこん (する)#f".into(), "足; 脚|あし#r".into()], false));
    }
    t.app.ui.set_screen(SCREEN_VOCAB_QUIZ);
    t.press("Show answer");
    let w = t.app.ui.get_vocab_quiz().word;
    assert_eq!(w.text, "結婚（する）");
    let segs: Vec<(String, String)> = w.segs.iter().map(|s| (s.text.to_string(), s.ruby.to_string())).collect();
    assert_eq!(segs.last().unwrap(), &("（する）".to_string(), String::new()));
    assert_eq!(segs[0], ("結婚".to_string(), "けっこん".to_string()));
    t.press("Good");
    let q = t.app.ui.get_vocab_quiz();
    assert!(q.reverse && q.word.text == "足" && q.word.meaning == "foot; leg");
    t.press("Show answer");
    assert!(t.exists("Also written 脚"));
}

#[test]
fn word_reviews_in_french() {
    let mut p = Progress::in_memory();
    p.settings.language = "fr".into();
    let t = setup_with(p);
    t.press("Apprendre 10 nouveaux mots");
    while t.screen() == SCREEN_VOCAB_LESSON {
        t.app.ui.invoke_vocab_lesson_next();
    }
    assert_eq!(t.app.ui.get_vocab_quiz().title, "Nouveaux mots");
    for i in 0..20 {
        t.press("Voir la réponse");
        t.press(if i == 0 { "À revoir" } else { "Correct" });
    }
    t.press("Voir la réponse");
    t.press("Facile");
    assert!(t.exists("Mots terminés !") && t.exists("19 / 20 cartes sues du premier coup."));
    t.press("Accueil");
    clock::advance(5 * HOUR);
    on_resume();
    t.press("Réviser les mots");
    assert_eq!(t.app.ui.get_vocab_quiz().title, "Mots");
}

#[test]
fn grammar_and_word_reminders_count_and_turn_off_separately() {
    let t = setup();
    t.learn_lesson();
    t.read_word_lesson();
    for _ in 0..20 {
        t.grade_word("Good");
    }
    // one notification each, with its own count (not 25 grammar reviews)
    assert!(t.rec.reminder("grammar").ends_with(" 5 5 grammar reviews are waiting"), "{}", t.rec.reminder("grammar"));
    assert!(t.rec.reminder("words").ends_with(" 20 20 word reviews are waiting"), "{}", t.rec.reminder("words"));
    t.app.ui.invoke_set_word_notifications(false);
    assert_eq!(t.rec.reminder("words"), "cancel words");
    assert!(t.rec.reminder("grammar").starts_with("schedule grammar"), "the grammar one stays");
    assert!(!t.app.state.borrow().progress.settings.word_notifications);
    t.app.ui.invoke_set_notifications(false);
    assert_eq!(t.rec.reminder("grammar"), "cancel grammar");
    t.app.ui.invoke_set_word_notifications(true);
    assert!(t.rec.reminder("words").starts_with("schedule words"));
    assert_eq!(t.rec.reminder("grammar"), "cancel grammar", "still off");
    t.app.ui.invoke_go_home();
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0)); // whole settings page in view
    t.press("Settings");
    assert!(t.exists("Remind me when grammar reviews are due") && t.exists("Remind me when word reviews are due"));
}
#[test]
fn the_word_goal_is_saved_with_the_settings() {
    let dir = tmp_dir("vocab-goal");
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    t.app.ui.invoke_set_vocab_goal(5);
    assert_eq!(Progress::load(&dir.join("progress.json")).settings.vocab_goal, 5);
    assert!(t.exists("Learn 5 new words"));
    t.app.ui.invoke_set_vocab_goal(500);
    assert_eq!(t.app.state.borrow().progress.settings.vocab_goal, 50, "kept reasonable");
}

#[test]
fn resetting_all_progress_forgets_the_words_too() {
    let t = setup();
    t.read_word_lesson();
    for _ in 0..20 {
        t.grade_word("Good");
    }
    t.app.ui.invoke_reset_all();
    let h = t.app.ui.get_home();
    assert_eq!((h.vocab_learned, h.vocab_due, h.vocab_new), (0, 0, h.vocab_total));
}

#[test]
fn where_says_hidden_for_a_button_under_a_bar_and_which_way_to_scroll() {
    let t = setup();
    t.press("Settings");
    let ui = &t.app.ui;
    let label = "Reset all progress";
    // a window height where the button sits partly under the menu bar at the bottom
    let mut found = false;
    for h in (400..2000).step_by(4) {
        ui.window().set_size(slint::LogicalSize::new(400.0, h as f32));
        let els = audit::elements(ui);
        let (Some(e), Some(bar)) = (
            els.iter().find(|e| e.label == label),
            els.iter().filter(|b| b.label == "bar").max_by(|a, b| a.y.total_cmp(&b.y)),
        ) else { continue };
        let bottom = e.y + e.h;
        if e.y < bar.y && bottom > bar.y && bottom <= h as f32 {
            let r = audit::command(ui, &format!("where {label}"));
            assert!(r.starts_with("where offscreen "), "half under the menu bar is not tappable: {r}");
            found = true;
            break;
        }
    }
    assert!(found, "no height put the button under the menu bar");
    // far below: scroll down; once the page is dragged past it: scroll up
    ui.window().set_size(slint::LogicalSize::new(400.0, 600.0));
    let r = audit::command(ui, &format!("where {label}"));
    assert!(r.starts_with("where offscreen ") || r.starts_with("where none "), "{r}");
    assert!(audit::command(ui, "where Language").starts_with("where on "));
    t.touch(LogicalPoint::new(200.0, 500.0), TouchPhase::Started);
    for y in (60..500).rev().step_by(20) {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
        t.touch(LogicalPoint::new(200.0, y as f32), TouchPhase::Moved);
    }
    t.touch(LogicalPoint::new(200.0, 60.0), TouchPhase::Ended);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(2000));
    let r = audit::command(ui, "where Language");
    assert!(r.starts_with("where above ") || r == "where none \"Language\"", "{r}");
}

/// Every control on the settings page has its own label (the tests and screen readers tell them
/// apart by it: the daily goals once both had a "5" and a "10").
fn settings_labels_are_unique(lang: &str) {
    let mut p = Progress::in_memory();
    p.settings.language = lang.into();
    let t = setup_with(p);
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 4000.0));
    t.app.ui.invoke_open_settings();
    assert_eq!(t.screen(), SCREEN_SETTINGS);
    let mut seen = std::collections::HashSet::new();
    for e in audit::elements(&t.app.ui).iter().filter(|e| audit::is_control(e.role)) {
        assert!(seen.insert(e.label.clone()), "[{lang}] two controls called {:?}", e.label);
    }
}

#[test]
fn no_two_settings_controls_share_a_label() {
    settings_labels_are_unique("en");
}

#[test]
fn no_two_settings_controls_share_a_label_in_french() {
    settings_labels_are_unique("fr");
}

#[test]
fn the_word_list_opens_levels_and_word_pages_that_fit() {
    word_list_and_page(400.0, false);
}

#[test]
fn the_word_list_and_word_pages_fit_narrow_screens_in_french() {
    word_list_and_page(320.0, true);
}

fn word_list_and_page(width: f32, french: bool) {
    use slint::Model;
    {
        let mut p = Progress::in_memory();
        if french {
            p.settings.language = "fr".into();
        }
        let t = setup_with(p);
        t.app.ui.window().set_size(slint::LogicalSize::new(width, 3000.0));
        t.press(if french { "Liste de mots" } else { "Word list" });
        assert_eq!(t.screen(), bunpo_app::SCREEN_WORDS);
        assert_eq!(t.app.ui.get_word_list().row_count(), 5, "levels start folded");
        assert_fits(&t, "word list");
        t.press("JLPT N5");
        let rows = t.app.ui.get_word_list();
        assert!(rows.row_count() > 600);
        let first = rows.row_data(1).unwrap();
        assert_eq!(first.title, "する");
        t.press("する");
        assert_eq!(t.screen(), bunpo_app::SCREEN_WORD);
        let w = t.app.ui.get_word_detail();
        assert_eq!(w.examples.row_count(), 3);
        assert!(!w.can_reset);
        assert!(w.examples.row_data(0).unwrap().credit.starts_with("Tatoeba #"));
        assert_fits(&t, "word page");
        t.app.ui.invoke_go_back();
        assert_eq!(t.screen(), bunpo_app::SCREEN_WORDS);
    }
}

#[test]
fn a_learned_word_can_be_reset_from_its_page() {
    use slint::Model;
    let t = setup();
    let label = t.app.ui.get_home().vocab_learn_label.to_string();
    t.press(&label);
    let first = t.app.ui.get_vocab_word();
    assert!(first.examples.row_count() > 0, "lessons show examples");
    let count = t.app.ui.get_vocab_lesson_count();
    for _ in 0..count {
        t.app.ui.invoke_vocab_lesson_next();
    }
    while !t.app.ui.get_vocab_quiz().finished {
        t.app.ui.invoke_vocab_reveal();
        t.app.ui.invoke_vocab_grade(3);
    }
    t.app.ui.invoke_go_home();
    t.press("Word list");
    t.press("JLPT N5");
    t.app.ui.invoke_open_word(first.id.clone());
    assert!(t.app.ui.get_word_detail().can_reset);
    t.app.ui.invoke_reset_word();
    assert!(!t.app.ui.get_word_detail().can_reset);
    assert!(!bunpo_core::vocab::learned(&t.app.state.borrow().progress, &first.id));
}

#[test]
fn the_quiz_count_and_hint_bubble_follow_their_text() {
    let t = setup();
    let mut q = t.app.ui.get_quiz();
    q.title = "Reviews".into();
    q.total = 11;
    t.app.ui.set_screen(SCREEN_QUIZ);
    let mut widths = vec![];
    for (done, hint) in [(9, "if (we assume)"), (10, "on the occasion of"), (11, "x")] {
        q.done = done;
        q.hint = hint.into();
        t.app.ui.set_quiz(q.clone());
        let els = audit::elements(&t.app.ui);
        let count = els.iter().find(|e| e.label == format!("{done} / 11")).expect("count");
        assert!(!count.clipped && count.w >= 60.0, "room for any count: {count:?}");
        widths.push(els.iter().find(|e| e.label == hint).expect("hint").w);
    }
    assert!(widths[1] > widths[0] && widths[2] < widths[0], "{widths:?}");
}


impl T {
    /// The download of a new version moves on; the app sees it on its next poll.
    fn download_is(&self, state: &str) {
        *self.rec.1.download.borrow_mut() = state.into();
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    }
}

#[test]
fn the_new_version_downloads_shows_its_progress_and_opens_the_installer() {
    let t = setup_full(Progress::in_memory(), Some("o/r"));
    t.press("Check for updates");
    t.github_answers(200, "", &release_json("v99.0.0", false));
    t.press("Download and install");
    assert!(t.exists("Downloading…"));
    assert!(!t.find("Download and install").accessible_enabled().unwrap_or(true), "one download at a time");
    t.app.ui.invoke_download_update();
    assert_eq!(t.rec.0.borrow().iter().filter(|c| c.starts_with("download ")).count(), 1);
    t.download_is("downloading 42");
    assert!(t.exists("Downloading… 42%"));
    t.download_is("installing");
    assert!(!t.exists("Downloading… 42%"));
    assert!(t.find("Download and install").accessible_enabled().unwrap_or(true));
    assert!(!t.rec.0.borrow().iter().any(|c| c.starts_with("open ")));
}

#[test]
fn a_failed_download_opens_the_release_in_the_browser() {
    let mut p = Progress::in_memory();
    p.settings.language = "fr".into();
    let t = setup_full(p, Some("o/r"));
    t.press("Vérifier les mises à jour");
    t.github_answers(200, "", &release_json("v99.0.0", false));
    t.press("Télécharger et installer");
    assert!(t.exists("Téléchargement…"));
    t.download_is("failed");
    assert!(t.exists("Le téléchargement a échoué : la page de la version s'ouvre dans le navigateur."));
    assert_eq!(t.rec.last(), "open https://github.com/o/r/releases/download/v99.0.0/bunpo-srs-arm64.apk");
}

#[test]
fn a_release_without_its_apk_opens_its_page() {
    let t = setup_full(Progress::in_memory(), Some("o/r"));
    t.press("Check for updates");
    let json = release_json("v99.0.0", false).replace("bunpo-srs-arm64.apk", "other.zip");
    t.github_answers(200, "", &json);
    t.press("Download and install");
    assert!(t.rec.last().starts_with("open https://github.com/"), "{}", t.rec.last());
    assert!(!t.exists("Downloading…"));
}

#[test]
fn reviews_grow_with_points_that_become_due_while_they_last() {
    let dir = tmp_dir("grow");
    let t = due_reviews_setup(&dir.join("progress.json"));
    // one of them is due only in 5 minutes
    let later = t.app.state.borrow().progress.cards.keys().next().unwrap().clone();
    t.app.state.borrow_mut().progress.cards.get_mut(&later).unwrap().due = clock::now_ms() + 5 * 60_000;
    t.app.ui.invoke_go_home();
    t.press("Start reviews");
    assert!(t.exists("0 / 14"));
    let a = t.correct_answer();
    t.type_and_enter(&a);
    t.go_on();
    t.app.tick();
    assert!(t.exists("1 / 14"), "nothing new yet");
    clock::advance(6 * 60_000);
    t.app.tick();
    assert!(t.exists("1 / 15"), "it joined the reviews");
    t.finish_quiz(&[]);
    assert_eq!(t.app.ui.get_quiz().done, 15);
    clock::reset();
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn thinking_time_stops_while_the_app_is_in_the_background() {
    let t = setup();
    start_lesson_quiz(&t);
    clock::advance(2_000);
    on_pause(); // screen off
    clock::advance(10 * 60_000);
    on_resume();
    clock::advance(1_000);
    let a = t.correct_answer();
    t.type_and_enter(&a);
    t.go_on();
    let ms = t.app.state.borrow().progress.log[0].ms;
    assert!((3_000..4_000).contains(&ms), "thought for {ms} ms");
    clock::reset();
}

/// A report saved from the quiz, then the settings tall enough to see everything.
fn with_a_report(dir: &std::path::Path) -> T {
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    start_lesson_quiz(&t);
    t.type_and_enter("ぜんぜんちがう");
    t.press("Report");
    t.press("My answer should have been accepted");
    t.press("Save report");
    t.app.ui.invoke_go_home();
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0));
    t.press("Settings");
    t
}

#[test]
fn shared_reports_can_be_deleted_from_the_app_or_kept() {
    let dir = tmp_dir("reports-delete");
    let t = with_a_report(&dir);
    t.press("Share reports (1)");
    let name = t.rec.last().split(' ').nth(2).unwrap().to_string();
    // the share menu was closed without picking anything: nothing to ask
    on_resume();
    assert!(!t.app.ui.get_confirm_delete_reports());
    // picked an app this time (Android leaves the file's name): asked; "Keep them" keeps them
    std::fs::write(dir.join("share-result.txt"), &name).unwrap();
    on_resume();
    assert!(t.app.ui.get_confirm_delete_reports());
    assert!(t.exists("The reports were shared. Delete them from the app?"));
    t.press("Keep them");
    assert!(!t.app.ui.get_confirm_delete_reports());
    assert!(t.exists("Share reports (1)"));
    on_resume();
    assert!(!t.app.ui.get_confirm_delete_reports(), "asked once per share");
    // shared again, deleted
    t.press("Share reports (1)");
    std::fs::write(dir.join("share-result.txt"), &name).unwrap();
    on_resume();
    t.press("Delete");
    assert!(t.app.state.borrow().progress.reports.is_empty());
    assert_eq!(Progress::load(&dir.join("progress.json")).reports.len(), 0, "saved");
    assert!(!t.exists("Share reports (1)") && !t.exists("Share reports (0)"));
    // sharing something else (the answers) doesn't ask about reports
    t.press("Grammar (CSV)");
    std::fs::write(dir.join("share-result.txt"), "bunpo-grammar-answers-2026-11-29.csv").unwrap();
    on_resume();
    assert!(!t.app.ui.get_confirm_delete_reports());
}

#[test]
fn the_answer_history_is_shared_as_csv_for_grammar_and_words() {
    let dir = tmp_dir("answers-csv");
    let t = setup_with(Progress::load(&dir.join("progress.json")));
    t.learn_lesson();
    t.read_word_lesson();
    for _ in 0..3 {
        t.grade_word("Good");
    }
    t.app.ui.invoke_go_home();
    t.app.ui.window().set_size(slint::LogicalSize::new(400.0, 3000.0));
    t.press("Settings");
    t.press("Grammar (CSV)");
    let last = t.rec.last();
    assert!(last.starts_with("share ") && last.contains("answers-grammar.csv bunpo-grammar-answers-20"), "{last}");
    let csv = std::fs::read_to_string(dir.join("answers-grammar.csv")).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    assert!(lines[0].starts_with("point,title,"), "{}", lines[0]);
    assert_eq!(lines.len(), 1 + 5, "one row per answer of the lesson quiz");
    t.press("Words (CSV)");
    assert!(t.rec.last().contains("answers-words.csv bunpo-words-answers-20"));
    let csv = std::fs::read_to_string(dir.join("answers-words.csv")).unwrap();
    assert!(csv.starts_with("card,word,reading,"));
    assert_eq!(csv.lines().count(), 1 + 3);
}

// ------------------------------------------------------------------ the keyboard's composition

/// What the field told the keyboard (Android's input method) since the last call: (text,
/// composition, where the composition is), for each update.
fn ime_updates(t: &T) -> Vec<(String, String, usize)> {
    use i_slint_core::window::{InputMethodRequest, WindowInner};
    let adapter = WindowInner::from_pub(t.app.ui.window()).window_adapter();
    // the testing backend's window, the only kind of window in these tests
    let w = unsafe { &*(std::rc::Rc::as_ptr(&adapter) as *const i_slint_backend_testing::testing_backend::TestingWindow) };
    let out = w
        .ime_requests()
        .into_iter()
        .filter_map(|r| match r {
            InputMethodRequest::Update(p) | InputMethodRequest::Enable(p) => {
                Some((p.text.to_string(), p.preedit_text.to_string(), p.preedit_offset))
            }
            _ => None,
        })
        .collect();
    w.clear_ime_requests();
    out
}

/// What Android's Slint backend sends when the keyboard changes the text: the whole text, the
/// composition in it and the cursor, all as byte offsets (see `callback_update_text`).
fn keyboard_sends(t: &T, text: &str, preedit: &str, cursor: i32) {
    use i_slint_core::input::{InternalKeyEvent, KeyEventType};
    let mut e = InternalKeyEvent {
        event_type: if preedit.is_empty() { KeyEventType::CommitComposition } else { KeyEventType::UpdateComposition },
        preedit_text: preedit.into(),
        preedit_selection: (!preedit.is_empty()).then(|| 0..preedit.len() as i32),
        replacement_range: Some(i32::MIN..i32::MAX),
        cursor_position: Some(cursor),
        anchor_position: Some(cursor),
        ..Default::default()
    };
    e.key_event.text = text.into();
    t.app.ui.window().dispatch_event(WindowEvent::internal(InternalEvent::Key(e)));
}

/// Regression: with the cursor in the middle of the answer, every keystroke was repeated and the
/// text kept growing (にも → にあも came out as にああもああ…). Applying one composition update told
/// the keyboard an intermediate state first (composition at the end of the text), which Android's
/// keyboard then "fixed". Only the final state may reach it.
#[test]
fn typing_in_the_middle_of_the_answer_tells_the_keyboard_one_consistent_state() {
    let t = setup();
    start_lesson_quiz(&t);
    t.find("Answer").invoke_accessible_default_action(); // focus the field
    keyboard_sends(&t, "にも", "", 3); // にも typed and confirmed, cursor moved between に and も
    ime_updates(&t);
    keyboard_sends(&t, "にも", "あ", 3); // あ being composed there
    let updates = ime_updates(&t);
    assert!(!updates.is_empty(), "the keyboard is told");
    for u in &updates {
        assert_eq!(u, &("にも".to_string(), "あ".to_string(), 3), "every update: {updates:?}");
    }
    assert_eq!(t.app.ui.get_quiz_preview(), "にあも", "the blank shows it where it is typed");
    keyboard_sends(&t, "にあも", "", 6); // confirmed
    for u in ime_updates(&t) {
        assert_eq!((u.0.as_str(), u.1.as_str()), ("にあも", ""));
    }
    assert_eq!(t.app.ui.get_quiz_input(), "にあも");
}

// ------------------------------------------------------------------ forms and politeness

#[test]
fn another_form_of_the_point_gets_a_hint_not_a_miss() {
    let t = setup();
    quiz_on(&t, "wo_kikkake_ni", |s| s.variants.iter().any(|v| v == "をきに") && !s.answers.iter().any(|a| a == "をきに"));
    t.type_and_enter("をきに");
    let q = t.app.ui.get_quiz();
    assert_eq!(q.verdict, 0, "not wrong: try again");
    assert!(q.nudge.contains("another form"), "{}", q.nudge);
    t.type_and_enter("をきに");
    assert_eq!(t.app.ui.get_quiz().verdict, 0, "every time: it's not a mistake");
    let a = t.correct_answer();
    t.type_and_enter(&a);
    let q = t.app.ui.get_quiz();
    assert!(q.verdict == 1 && q.rate, "still right the first time");
}

#[test]
fn the_other_politeness_counts_as_right_where_it_does_not_matter() {
    let t = setup();
    let s = quiz_on(&t, "tsumori", |s| !s.polite.is_empty());
    t.type_and_enter(&s.polite[0]);
    let q = t.app.ui.get_quiz();
    assert!(q.verdict == 1 && q.rate, "right: {} for {:?}", s.polite[0], s.answers);
    assert!(q.note.starts_with("Counted as right"), "{}", q.note);
    assert!(t.exists(&q.note));
}

#[test]
fn the_other_politeness_gets_a_hint_where_politeness_is_the_point() {
    // ます is about politeness
    let t = setup();
    let s = quiz_on(&t, "masu", |s| !s.polite.is_empty());
    t.type_and_enter(&s.polite[0]);
    let q = t.app.ui.get_quiz();
    assert_eq!(q.verdict, 0);
    assert!(q.nudge.contains("the polite one"), "{}", q.nudge);
    assert!(q.note.is_empty());
}

#[test]
fn a_point_shows_its_other_forms_under_its_title() {
    let t = setup();
    t.app.ui.invoke_open_detail("wo_kikkake_ni".into());
    let also = t.app.ui.get_notes().also.to_string();
    assert!(also.starts_with("Also: ") && also.contains("〜を契機に"), "{also}");
    assert!(t.exists(&also));
    t.app.ui.invoke_open_detail("da".into());
    assert_eq!(t.app.ui.get_notes().also, "", "nothing to add");
    // a long title is shortened, its other form moved under it
    let p = t.app.content.get("nuki").unwrap();
    assert_eq!(p.title, "〜抜きで");
    assert!(p.also.contains(&"〜を抜きにして".to_string()));
}

#[test]
fn the_report_dialog_fits_a_small_screen_with_the_largest_font() {
    let mut p = Progress::in_memory();
    p.settings.language = "fr".into();
    let t = setup_with(p);
    set_text_scale(&t.app.ui, MAX_TEXT_SCALE);
    t.app.ui.window().set_size(slint::LogicalSize::new(320.0, 569.0)); // 720x1280 at 360 dpi
    t.app.ui.invoke_start_learn();
    for _ in 0..t.app.ui.get_lesson_count() {
        t.app.ui.invoke_lesson_next();
    }
    assert_eq!(t.screen(), SCREEN_QUIZ);
    t.type_and_enter("ぜんぜんちがう");
    t.app.ui.invoke_open_report();
    assert!(t.app.ui.get_show_report());
    // its buttons on screen: the reasons scroll instead
    audit_ok(&t, "report dialog, 320x569, French, largest font", true);
    assert!(t.exists("Annuler") && t.exists("Enregistrer"));
}
