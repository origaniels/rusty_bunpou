# Research notes

Studies done in December 2026 to plan future work. Nothing here is used by the app. All the
numbers come from simulations: they show orders of magnitude and trade-offs, not measurements of
real users.

1. [How big the saved progress gets](#1-how-big-the-saved-progress-gets) (`storage-sim/`)
2. [Memory models (scheduling algorithms)](#2-memory-models-scheduling-algorithms) (`scheduler-sim/`)
3. [Switching to another algorithm without breaking the schedule](#3-switching-to-another-algorithm)
4. [Cost of each option in the app](#4-cost-in-the-app)

---

## 1. How big the saved progress gets

Everything is in one `progress.json`, written in full (temporary file, then rename) after
**every answer**.

### Per answer

One log entry per answer; nothing else grows (a card's schedule is overwritten in place).

| What | Size |
|---|---|
| Grammar answer | ~150 bytes |
| Word answer | ~115 bytes |
| A miss | ~300 bytes (the miss + the practice repeat, flagged `"practice":true`) |
| A card (once, when learned) | ~200 bytes; 456 grammar cards, up to 15,208 word cards (2 per word) |

A grammar entry, 153 bytes:

```json
{"point":"ni_mo_kakawarazu","sentence":1234567890,"ts":1767225600000,"grade":3,"answer":"にもかかわらず","rating":3,"ms":12345,"level":"Seasoned"}
```

About half of it (~72 bytes) is field names, quotes and commas; the typed answer is ~21 bytes
(3 bytes per kana). In a word entry ~30 bytes carry nothing (`"sentence":0`, `"answer":""`, and
`rating`, which repeats `grade`). A compact binary form would need ~30–40 bytes per answer.

Per day: grammar ~20–30 answers (3–5 KB), words ~150–250 answers (20–30 KB).

### Over the years

Simulated with the app's own scheduler and save code (`storage-sim/`): three sessions a day, 88%
right on grammar, realistic flashcard grades, every due card reviewed. Times are on a desktop PC;
a phone is likely several times slower.

| After | Grammar only (5 points/day) | Default (5 points + 10 words/day) | Heavy (10 points + 30 words/day) |
|---|---|---|---|
| 1 month | 0.2 MB | 0.9 MB | 2.5 MB |
| 6 months | 1.0 MB | 6.8 MB | 19 MB |
| 1 year | 1.2 MB | 14.5 MB (save 23 ms, load 31 ms) | 32 MB |
| 2 years | 1.5 MB | 32 MB | 38 MB |
| 5 years | 2.1 MB | 50 MB | 54 MB |
| 10 years | 3.3 MB (save 4 ms) | 77 MB (save 109 ms, load 154 ms) | 80 MB |

- Grammar costs almost nothing: ~0.2 MB a year once the 456 points are learned.
- Vocabulary is over 90% of the file: 15,000 flashcards mean 100–300 reviews a day, 5–10 MB of
  history a year for as long as one keeps studying.

### What it means on a phone

1. **Storage is fine**: 80 MB after 10 years is small for a phone.
2. **Rewriting the file after each answer is the real cost.** After a few years with vocabulary,
   every answer rewrites 30–80 MB: ~5–10 GB written to flash a day (wear, battery) for ~150 bytes
   of new data. The save runs on the UI thread: at 100 ms on a PC it may become a visible pause
   after each answer on a mid-range phone.
3. **Memory**: the whole history is in memory, and saving builds the whole text in memory too:
   probably 150–200 MB at the moment of a save after 10 years, which makes Android more likely
   to kill the app in the background.
4. Going through the history (stats, a point's history) is fine: milliseconds for 600,000 entries.

### Fixes, most useful first

1. **Append the history instead of rewriting it**: the log in its own file, one line added per
   answer. `progress.json` keeps cards, settings and reports: ≤3 MB (0.1 MB grammar only).
   Existing files can be split on first load; export can still write one file.
2. **Shorter entries**: the level as a number, no empty/zero fields for words, no `rating` copy
   for words: 30–40% smaller (slows growth, doesn't fix the rewrite).
3. ~~Archive old word history into daily counts~~ — **don't**: section 3 shows that switching
   algorithms needs every card's full history. A compact form (day, time, grade: 4–8 bytes per
   answer) is fine; dropping it is not.

---

## 2. Memory models (scheduling algorithms)

The app uses **FSRS-5 with its default parameters** (`rust/core/src/fsrs.rs`), around fixed
learning steps (4 h, 8 h, 1 d, 3 d), 1 h after a miss, intervals at most 3× the last gap and
365 days.

### State of the art (published benchmark)

[srs-benchmark](https://github.com/open-spaced-repetition/srs-benchmark): ~350 million Anki
reviews from 10,000 users, without same-day reviews. Log loss (lower is better).

| Model | Size | Log loss | Notes |
|---|---|---|---|
| RWKV-Instant | 2.76 M weights | 0.277 | Predicts the next answer only: no forgetting curve, so no interval |
| RWKV-Curve | 2.76 M weights | 0.319 | Trained once on 5,000 users, no per-user tuning; inputs are the whole collection (decks, sibling cards, reviews done that day…) |
| GRU | 503 weights | 0.333 | Pretrained on 100 users, then tuned per user |
| LSTM | 8,869 weights | 0.333 | Same, plus answer time |
| FSRS-7 (recency weighted) | 34 parameters | 0.337 | Two forgetting curves (short and long term); intervals need an iterative solve |
| FSRS-7 | 34 parameters | 0.340 | Formulas on the FSRS wiki (last edited 6 Dec 2026); stable-release status unclear |
| SBD | 7 parameters | 0.341 | Stability/brittleness/difficulty, one paper (Sept 2026), not replicated |
| FSRS-6 | 21 parameters | 0.346 | What Anki uses |
| FSRS-5 | 19 parameters | 0.356 | Tuned per user; the app uses the defaults, which do worse |
| HLR (Duolingo) | 3 parameters | 0.469 | |

With same-day reviews included (the app's 4 h and 8 h steps are same-day), FSRS-6 drops to 0.384
and FSRS-7 does better (0.321).

### Sandbox (`scheduler-sim/`)

- **Models**, in PyTorch: FSRS-5, FSRS-6 (checked against the official `py-fsrs` with
  `check.py`), SBD, HLR, and a small neural network (GRU, 472 weights) that outputs a forgetting
  curve. All wrapped in the app's scheduling rules (`sim.py`).
- **Simulated learners**: three families, so that no model wins just because it generates the
  answers: FSRS-6 (jittered per user, per-card difficulty), SBD (difficulty capped: in the paper's
  model it only ever grows, which traps cards in endless misses) and an ACT-R-style trace model
  (a different family). Answers are right/wrong like the grammar quiz; learners skip ~10% of days.
  456 cards, 5 new a day.

### Accuracy (`bench.py`)

60 learners (20 per family) studying with the app's current scheduler. "Late": fitted on 270
days, predicting days 270–365. "Early": fitted on 60 days, predicting days 60–120 (a new user).
Pretrained models were fitted once on 90 other learners. Log loss, mean over the three families:

| Model | Early | Late |
|---|---|---|
| Average of past answers (baseline) | 0.276 | 0.382 |
| **FSRS-5 default (app now)** | 0.269 | 0.354 |
| FSRS-6 default | 0.251 | 0.342 |
| FSRS-6 pretrained | 0.247 | 0.350 |
| **FSRS-6 tuned per user** | **0.238** | **0.333** |
| SBD paper weights | 0.248 | 0.345 |
| SBD tuned per user | 0.239 | 0.341 |
| HLR tuned per user | 0.325 | 0.653 |
| GRU pretrained | 0.242 | 0.339 |
| GRU pretrained + tuned per user | 0.238 | 0.337 |

- Same order as the real benchmark.
- FSRS-6 tuned per user was first or nearly first with every learner family, including ACT-R.
- For a new user, FSRS-6 tuned, the GRU and SBD tie.

**Better accuracy did not mean less work.** At the same 90% target, every new model made the
learner review 7–50% more, for 0.3–1.8 points more knowledge (mean recall of learned cards).
The current FSRS-5 is already well calibrated for grammar.

---

## 3. Switching to another algorithm

### Experiment (`migrate.py`, `report_migrate.py`)

Learners study with FSRS-5 until day 120 (still learning new points) or day 365 (all learned).
Then the run forks: one branch stays on FSRS-5, the others switch, all continue 180 days with the
same learner and the same random answers. 36 learners per switch day.

Strategies:

| | Strategy |
|---|---|
| M0 | Keep the stored S/D and use the new formulas (FSRS-6 only: same kind of state) |
| M1 | Replay the whole log through the new model; keep the due dates |
| M2 | Replay, then recompute every due date at once (overdue cards are due now) |
| M3 | As M2, overdue cards spread over 14 days, weakest first |
| M4 | As M3, but only cards the new model puts below 80% or above 95% recall at their due date move |
| M5 | As M1, but with only the last 90 days of log (as if older history had been archived) |

### Results, switch at day 365

Normal load ~5 reviews a day; the busiest day of two weeks is ~12 without switching.

| Target model | Strategy | Reviews/day (vs staying) | Extra reviews, first 14 days | Busiest day, first 14 days | Retention, first 30 days |
|---|---|---|---|---|---|
| (stay on FSRS-5) | | 4.78 (1.00) | — | 11.7 | 0.903 |
| FSRS-6 default | M0 | 5.25 (1.10) | +1 | 11.6 | 0.901 |
| FSRS-6 default | M1 | 5.63 (1.17) | +4 | 12.0 | 0.900 |
| FSRS-6 default | M2 | 5.92 (1.23) | +53 | 57.4 | 0.903 |
| FSRS-6 default | M3 | 5.94 (1.22) | +42 | 16.2 | 0.899 |
| FSRS-6 default | M5 | **168 (40.9)** | +145 | 32.9 | 0.978 |
| FSRS-6 tuned | M0 | 5.29 (1.07) | +2 | 11.6 | 0.903 |
| FSRS-6 tuned | M1 | 5.74 (1.14) | +6 | 11.9 | 0.904 |
| FSRS-6 tuned | M2 | 6.13 (1.16) | +98 | 89.5 | 0.905 |
| FSRS-6 tuned | M3 | 6.10 (1.16) | +82 | 23.2 | 0.907 |
| FSRS-6 tuned | M4 | 5.92 (1.15) | +19 | 13.2 | 0.907 |
| FSRS-6 tuned | M5 | **142 (34.1)** | +139 | 31.2 | 0.975 |
| FSRS-6 tuned | (used from day 0) | 5.54 (1.12) | — | 9.9 | 0.927 |
| SBD tuned | M1 | 5.62 (1.11) | +6 | 11.5 | 0.906 |
| SBD tuned | M2 | 6.15 (1.16) | +77 | 75.3 | 0.907 |
| SBD tuned | M4 | 5.85 (1.11) | +9 | 12.4 | 0.908 |
| GRU tuned | M1 | 6.96 (1.32) | +6 | 12.3 | 0.908 |
| GRU tuned | M2 | 8.83 (1.64) | +190 | 144.1 | 0.911 |
| GRU tuned | M3 | 8.67 (1.61) | +171 | 33.5 | 0.911 |
| GRU tuned | M4 | 7.47 (1.40) | +23 | 14.9 | 0.907 |
| HLR (badly calibrated) | M1 | 6.62 (1.30) | +3 | 11.7 | 0.903 |
| HLR (badly calibrated) | M2 | 8.54 (1.68) | +365 | 327.0 | 0.930 |
| HLR (badly calibrated) | M3 | 8.48 (1.66) | +333 | 54.9 | 0.929 |

Switching at day 120 gives the same picture with smaller spikes, and M5 is mild there (90 days
cover most of the history).

### Findings

1. **Replaying the log is exact**: replaying it through FSRS-5 gives back the stored card states
   to within 7·10⁻¹³. The app's log has what replay needs (time, grade, practice flag).
2. **M1 (replay, keep due dates) is the safe default.** Each card gets the new model's interval
   at its next review, so the change spreads out by itself: no spike, first-month retention
   unchanged, and within ~180 days the same results as using the new model from the start.
3. **M2 (recompute every due date at once) is what breaks the schedule**: a day of 60–330
   reviews instead of 12. M1 also protects against a model that turns out wrong: the badly
   calibrated HLR caused +3 extra reviews with M1, +365 with M2.
4. **Losing history is the worst case (M5)**: cards replayed from a partial history look almost
   new: ~35× more reviews a day for months.
5. **FSRS-5 → FSRS-6 is especially easy**: in both, S is "days until recall falls to 90%", so
   reusing the stored states (M0) gives intervals within 3% of a full replay.

### Procedure for the app

1. Store which algorithm (and parameters) produced the cards.
2. On loading with a new one:
   1. back up `progress.json` (like `.before-import`);
   2. replay the old algorithm and compare with the stored cards: a card whose history doesn't
      match (incomplete) keeps its stored state;
   3. replay the new algorithm and keep the due dates (M1).
3. Optionally bring forward only cards the new model gives < 80% recall at their due date, at
   most ~10 extra a day (M4).
4. When replaying, skip `practice` entries (the scheduler never graded them) and entries older
   than a card's `learned_at` (resetting a point keeps its log).
5. Re-fitting a user's parameters (e.g. monthly) is a small migration of its own: same procedure.

---

## 4. Cost in the app

Estimates, not measurements.

| Option | Effort | Comment |
|---|---|---|
| FSRS-6 defaults + M1 migration | 2–3 days | ~80 lines of `fsrs.rs`, replay, algorithm version, tests |
| + tuning FSRS-6 per user on the phone | +3–4 days | 21 parameters fitted without an ML library (forward-mode derivatives, Adam, bounds). Under a second for grammar, seconds with vocabulary, in the background; only after ~1,000 reviews, like Anki |
| FSRS-7 | +2–3 days on top | Twice the parameters, iterative intervals; wait until it is stable |
| SBD | about as FSRS-6 | 7 parameters, but one unreplicated paper, and difficulty only grows |
| GRU / LSTM | 1–2 weeks | Running it is easy (~150 lines); the cost is pretraining data, a training pipeline, and tuning on the phone (training code or a library that grows the APK). Hard to explain intervals |
| RWKV | many weeks, research | 11 MB of weights, GPU training, collection-wide inputs the app doesn't have, no per-user tuning |

The one large public dataset of review logs,
[anki-revlogs-10k](https://huggingface.co/datasets/open-spaced-repetition/anki-revlogs-10k), is
gated and has its own licence: check its terms before shipping weights trained on it in a GPL app.

**Recommendation**: FSRS-6 tuned per user, introduced with M1. Expect about 1 point more
retention for 10–15% more reviews, not fewer reviews. Neural models add 0.5–1% accuracy for
roughly five times the cost.

**Caveats**: simulated learners, all graded right/wrong (word flashcards have four grades and
weren't simulated); one learner family is FSRS-6 itself, which favours it, though its lead held
with the other two.

---

## Running the sandboxes

```sh
# storage: progress.json size over 10 years (grammar points a day, words a day)
cd research/storage-sim && cargo run --release -- 5 10

# memory models (Python 3, ~15 min on 16 cores)
cd research/scheduler-sim
python -m venv .venv && .venv/bin/pip install -r requirements.txt
.venv/bin/python check.py            # FSRS-6 against py-fsrs, learners sanity check
.venv/bin/python bench.py            # accuracy; writes pretrained.pkl (needed by migrate.py)
.venv/bin/python migrate.py 12       # switching experiment (12 learners per family and day)
.venv/bin/python report_migrate.py   # the tables
```

## Sources

- [srs-benchmark](https://github.com/open-spaced-repetition/srs-benchmark) and
  [its Rust port](https://github.com/open-spaced-repetition/srs-benchmark-rust)
- [The FSRS algorithm (FSRS-5/6/7 formulas)](https://github.com/open-spaced-repetition/awesome-fsrs/wiki/The-Algorithm)
- [Expertium: FSRS explained](https://expertium.github.io/Algorithm.html),
  [benchmark write-up](https://expertium.github.io/Benchmark.html)
- [Interpretable Memory Models for Spaced Repetition (SBD)](https://arxiv.org/html/2610.10548v1)
- [py-fsrs](https://pypi.org/project/fsrs/) (reference implementation used to check FSRS-6)
- [The history of FSRS](https://www.lesswrong.com/posts/G7fpGCi8r7nCKXsQk/the-history-of-fsrs-for-anki)
- Pavlik & Anderson (2005), *Practice and forgetting effects on vocabulary memory: an
  activation-based model of the spacing effect* (the ACT-R-style learner)
- Settles & Meeder (2016), *A trainable spaced repetition model for language learning* (HLR)
