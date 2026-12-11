"""The app's scheduling policy (rust/core/src/store.rs `scheduler`) around any memory model,
and a day-by-day simulation of one learner."""
import numpy as np
import torch
from models import _t

H = 1 / 24
STEPS = [4 * H, 8 * H, 1.0, 3.0]
RELEARN = H
RELEARN_FROM = 2
MAX_GROWTH = 3.0
MAX_IVL = 365.0
SESSIONS = [8 * H, 13 * H, 20 * H]


class Scheduler:
    """Learning steps (4h, 8h, 1d, 3d), relearning after a miss, then the memory model's
    interval for the target retention, at most 3x the last gap and 365 days, ±5% fuzz."""

    def __init__(self, model, n, target=0.9, rng=None):
        self.model, self.n, self.target = model, n, target
        self.rng = rng or np.random.default_rng(0)
        self.state = np.zeros(n, int)
        self.step = np.zeros(n, int)
        self.due = np.full(n, np.inf)
        self.last = np.zeros(n)
        self.reps = np.zeros(n, int)
        self.gap = np.ones(n)  # the gap the last interval was capped by (MAX_GROWTH)
        self.mem = torch.zeros(n, model.ds)

    def set_model(self, model, mem):
        self.model, self.mem = model, mem

    @torch.no_grad()
    def review(self, idx, now, ok):
        g = np.where(ok, 3.0, 1.0)
        first = self.reps[idx] == 0
        elapsed = now - self.last[idx]
        m = self.model
        new = torch.zeros(len(idx), m.ds)
        if first.any():
            new[torch.tensor(first)] = m.init(g[first])
        if (~first).any():
            nf = ~first
            new[torch.tensor(nf)] = m.step(self.mem[idx[nf]], elapsed[nf], g[nf])
        self.mem[idx] = new
        iv = m.interval(new, self.target).numpy()
        iv = np.nan_to_num(iv, nan=1.0, posinf=MAX_IVL)
        for j, i in enumerate(idx):
            if not ok[j]:
                self.step[i] = RELEARN_FROM if self.state[i] == 2 else 0
                self.state[i] = 1
                self.due[i] = now + RELEARN
            elif self.state[i] <= 1 and self.step[i] < len(STEPS):
                self.state[i] = 1
                self.due[i] = now + STEPS[self.step[i]]
                self.step[i] += 1
            else:
                prev = 1.0 if first[j] else max(elapsed[j], 1.0)
                self.gap[i] = prev
                days = max(min(iv[j], MAX_IVL, prev * MAX_GROWTH), 1.0)
                self.state[i] = 2
                self.due[i] = now + days * (1 + (self.rng.random() - 0.5) * 0.1)
            self.last[i] = now
            self.reps[i] += 1


class Learner:
    """One simulated user: a true memory, the app's scheduler, and the review log."""

    def __init__(self, truth, sched, rng, n=456, per_day=5, skip_day=0.1, skip_session=0.25):
        self.truth, self.sched, self.rng, self.n = truth, sched, rng, n
        self.per_day, self.skip_day, self.skip_session = per_day, skip_day, skip_session
        self.introduced = 0
        self.log = []  # (card, time, ok)
        self.daily = {}  # day -> reviews
        self.know = {}  # day -> mean true recall of learned cards
        self.ret = {}  # day -> (right, total)

    def run(self, d0, d1, on_session=None):
        for day in range(d0, d1):
            skip = self.rng.random() < self.skip_day
            cnt, right = 0, 0
            for si, h in enumerate(SESSIONS):
                now = day + h
                if on_session:
                    on_session(self, now)
                if skip or (si > 0 and self.rng.random() < self.skip_session):
                    continue
                if si == 0 and self.introduced < self.n:
                    k = min(self.per_day, self.n - self.introduced)
                    idx = np.arange(self.introduced, self.introduced + k)
                    self.introduced += k
                    self.truth.learn(idx, now)
                    ok = np.ones(k, bool)
                    self.sched.review(idx, now, ok)
                    self.log += [(int(i), now, True) for i in idx]
                learned = np.arange(self.introduced)
                idx = learned[(self.sched.due[learned] <= now) & (self.sched.reps[learned] > 0)]
                if len(idx) == 0:
                    continue
                p = self.truth.p(idx, now)
                ok = self.rng.random(len(idx)) < p
                self.truth.review(idx, now, ok)
                self.sched.review(idx, now, ok)
                self.log += [(int(i), now, bool(o)) for i, o in zip(idx, ok)]
                cnt += len(idx)
                right += int(ok.sum())
            self.daily[day] = cnt
            self.ret[day] = (right, cnt)
            if self.introduced:
                self.know[day] = float(self.truth.p(np.arange(self.introduced), day + 0.5).mean())
