"""Simulated learners: the 'true' memory that answers are drawn from.

Three families, so that no candidate model wins just because it *is* the truth:
  fsrs6 — FSRS-6 with per-user jittered weights and per-card difficulty
  sbd   — SBD with per-user jittered weights and per-card difficulty (difficulty capped,
          or a few lapses make a card unlearnable forever)
  actr  — an ACT-R-style trace model (Pavlik & Anderson 2005, in days): every review adds a
          trace that decays as t^-d, with d larger when the memory was strong (spacing effect)
"""
import numpy as np
import torch
from models import FSRS, SBD, FSRS6_W, SBD_BIN_W, _t


class TruthFSRS6:
    family = "fsrs6"

    def __init__(self, n, rng):
        w = np.array(FSRS6_W)
        jit = [0, 1, 2, 3, 8, 9, 10, 11, 13, 14, 17, 19]
        w[jit] *= np.exp(rng.normal(0, 0.25, len(jit)))
        w[20] = np.clip(w[20] * np.exp(rng.normal(0, 0.4)), 0.1, 0.8)
        self.m = FSRS(w.tolist(), 6)
        self.doff = torch.tensor(rng.normal(0, 1.5, n))
        self.st = torch.zeros(n, 2)
        self.last = np.zeros(n)

    def p(self, idx, now):
        return self.m.R(self.st[idx], torch.tensor(now - self.last[idx])).numpy()

    def learn(self, idx, now):
        st = self.m.init(np.full(len(idx), 3.0))
        st[:, 1] = (st[:, 1] + self.doff[idx]).clamp(1, 10)
        self.st[idx] = st
        self.last[idx] = now

    def review(self, idx, now, ok):
        g = np.where(ok, 3.0, 1.0)
        self.st[idx] = self.m.step(self.st[idx], now - self.last[idx], g)
        self.last[idx] = now


class TruthSBD:
    family = "sbd"

    def __init__(self, n, rng):
        w = np.array(SBD_BIN_W) * np.exp(rng.normal(0, 0.2, 7))
        self.m = SBD(w.tolist())
        self.dmul = torch.tensor(np.exp(rng.normal(0, 0.5, n)))
        self.st = torch.zeros(n, 3)
        self.d0 = torch.zeros(n)
        self.last = np.zeros(n)

    def p(self, idx, now):
        return self.m.R(self.st[idx], torch.tensor(now - self.last[idx])).numpy()

    def learn(self, idx, now):
        st = self.m.init(np.full(len(idx), 3.0))
        st[:, 2] = st[:, 2] * self.dmul[idx]
        self.st[idx] = st
        self.d0[idx] = st[:, 2]
        self.last[idx] = now

    def review(self, idx, now, ok):
        g = np.where(ok, 3.0, 1.0)
        st = self.m.step(self.st[idx], now - self.last[idx], g)
        st[:, 2] = torch.minimum(st[:, 2], self.d0[idx] + 4)  # at most two lapses' worth
        self.st[idx] = st
        self.last[idx] = now


class TruthACTR:
    family = "actr"
    K = 400

    def __init__(self, n, rng, a=0.17, c=0.21, s=0.28):
        self.a, self.c, self.s = a, c, s
        self.tau = rng.normal(-1.0, 0.25) + rng.normal(0, 0.5, n)
        self.times = np.full((n, self.K), np.nan)
        self.dec = np.zeros((n, self.K))
        self.k = np.zeros(n, int)

    def _m(self, idx, now):
        dt = np.maximum(now - self.times[idx], 1 / 1440)
        tr = np.where(np.isnan(dt), 0.0, dt ** -self.dec[idx])
        return np.log(np.maximum(tr.sum(1), 1e-12))

    def p(self, idx, now):
        return 1 / (1 + np.exp((self.tau[idx] - self._m(idx, now)) / self.s))

    def _add(self, idx, now):
        m = self._m(idx, now)
        d = np.where(self.k[idx] == 0, self.a, np.minimum(self.c * np.exp(np.minimum(m, 5)) + self.a, 2.0))
        k = np.minimum(self.k[idx], self.K - 1)
        self.times[idx, k] = now
        self.dec[idx, k] = d
        self.k[idx] += 1

    def learn(self, idx, now):
        self._add(idx, now)

    def review(self, idx, now, ok):
        self._add(idx, now)


TRUTHS = {"fsrs6": TruthFSRS6, "sbd": TruthSBD, "actr": TruthACTR}
