"""Experiment 2: switching a learner from the app's FSRS-5 to another memory model.

Each learner studies with FSRS-5 defaults until day T0 (120: still learning new points, or 365:
everything learned), then the run forks: one branch stays on FSRS-5, the others switch to a new
model with one of these strategies, and all branches continue for 180 days on the same learner
(same true memory, same random answers up to T0).

  M0 reinterpret   keep the stored S/D, just use the new formulas (only FSRS-6: same state)
  M1 replay, keep  replay the whole log through the new model; due dates unchanged
  M2 replay, now   replay, and recompute every due date at once (overdue ones are due now)
  M3 replay, spread  as M2, but overdue cards are spread over 14 days, weakest first
  M4 replay, selective  as M3, but only cards the new model thinks are badly placed move
                   (its recall at the old due date < 0.80 or > 0.95)
  M5 short log     as M1, but only the last 90 days of the log are left (as if older history
                   had been archived): cards start from their first review in the window
"""
import copy, pickle, sys, time
import numpy as np
import torch
from multiprocessing import Pool
from models import FSRS, SBD, HLR, GRU, clone
from truth import TRUTHS
from sim import Scheduler, Learner, MAX_IVL, MAX_GROWTH
from fit import sequences, fit, replay

HORIZON = 180
SPREAD = 14


def new_due(sched, model, mem, idx, now):
    """Due dates the new model gives, from each card's last review, with the app's caps."""
    iv = model.interval(mem[idx], sched.target).numpy()
    iv = np.nan_to_num(iv, nan=1.0, posinf=MAX_IVL)
    iv = np.maximum(np.minimum(np.minimum(iv, MAX_IVL), sched.gap[idx] * MAX_GROWTH), 1.0)
    return sched.last[idx] + iv


def spread(sched, model, mem, idx, now):
    """Cards already overdue: one slot each over the next SPREAD days, lowest recall first."""
    if len(idx) == 0:
        return
    with torch.no_grad():
        r = model.R(mem[idx], torch.tensor(now - sched.last[idx])).numpy()
    order = idx[np.argsort(r)]
    sched.due[order] = now + np.arange(len(order)) * (SPREAD / len(order))


@torch.no_grad()
def switch(L, model, strategy, now):
    s = L.sched
    if strategy == "M0":
        mem = s.mem.clone()
    elif strategy == "M5":
        mem = replay(model, [e for e in L.log if e[1] >= now - 90], s.n)
    else:
        mem = replay(model, L.log, s.n)
    rev = np.where(s.state == 2)[0]  # cards in learning keep their short steps
    nd_all = new_due(s, model, mem, rev, now)
    old_iv = np.maximum(s.due[rev] - s.last[rev], 1e-3)
    ratio = np.abs(np.log2(np.maximum(nd_all - s.last[rev], 1e-3) / old_iv))
    info = dict(med_change=float(np.median(ratio)), far=float((ratio > np.log2(1.5)).mean()))
    if strategy in ("M2", "M3", "M4"):
        nd = new_due(s, model, mem, rev, now)
        if strategy == "M4":
            r_old = model.R(mem[rev], torch.tensor(s.due[rev] - s.last[rev])).numpy()
            move = (r_old < 0.80) | (r_old > 0.95)
            rev, nd = rev[move], nd[move]
        s.due[rev] = nd
        if strategy in ("M3", "M4"):
            spread(s, model, mem, rev[nd < now], now)
    s.set_model(model, mem)
    info["moved"] = len(rev) if strategy in ("M2", "M3", "M4") else 0
    return info


def summary(L, t0):
    days = range(t0, t0 + HORIZON)
    daily = np.array([L.daily[d] for d in days])
    before = np.mean([L.daily[d] for d in range(t0 - 30, t0)])
    first = [L.ret[d] for d in range(t0, t0 + 30)]
    allr = [L.ret[d] for d in days]
    ret = lambda rs: sum(a for a, _ in rs) / max(1, sum(b for _, b in rs))
    return dict(
        reviews=float(daily.sum()), before=float(before), peak14=float(daily[:14].max()),
        first14=float(daily[:14].sum()),
        ret30=ret(first), ret=ret(allr), know=float(np.nanmean([L.know[d] for d in days])),
        know_end=float(L.know[t0 + HORIZON - 1]),
    )


def job(args):
    fam, seed, t0, pre = args
    torch.set_num_threads(1)
    rng = np.random.default_rng(seed)
    base = Learner(TRUTHS[fam](456, rng), Scheduler(FSRS(version=5), 456, rng=rng), rng)
    base.run(0, t0)
    # sanity: replaying the log through FSRS-5 must give back the stored state exactly
    err = float((replay(FSRS(version=5), base.log, 456) - base.sched.mem).abs().max())
    seqs = sequences(base.log, max_len=64)
    targets = {
        "FSRS-6 default": lambda: FSRS(version=6),
        "FSRS-6 fitted": lambda: fit(FSRS(version=6), seqs, iters=150, lr=0.04),
        "SBD fitted": lambda: fit(clone(pre["SBD"]), seqs, iters=150, lr=0.03),
        "HLR fitted (bad)": lambda: fit(clone(pre["HLR"]), seqs, iters=150, lr=0.05),
        "GRU fine-tuned": lambda: fit(clone(pre["GRU"]), seqs, iters=60, lr=0.005,
                                      prior=[p.clone() for p in pre["GRU"].params()], prior_w=200.0),
    }
    out = {"replay_err": err}
    stay = copy.deepcopy(base)
    stay.rng = np.random.default_rng(seed + 7)
    stay.run(t0, t0 + HORIZON)
    out[("stay on FSRS-5", "-")] = summary(stay, t0)
    for name, make in targets.items():
        model = make()
        for strat in ["M0", "M1", "M2", "M3", "M4", "M5"]:
            if strat == "M0" and not name.startswith("FSRS-6"):
                continue
            L = copy.deepcopy(base)
            L.rng = np.random.default_rng(seed + 7)  # same answers' randomness in every branch
            info = switch(L, clone(model), strat, t0 + 0.01)
            L.run(t0, t0 + HORIZON)
            r = summary(L, t0)
            r.update(info)
            out[(name, strat)] = r
        # reference: this model from day 0 (no migration at all)
        rng2 = np.random.default_rng(seed)
        ref = Learner(TRUTHS[fam](456, rng2), Scheduler(clone(model), 456, rng=rng2), rng2)
        ref.run(0, t0 + HORIZON)
        out[(name, "from day 0")] = summary(ref, t0)
    return fam, seed, t0, out


if __name__ == "__main__":
    pre = pickle.load(open("pretrained.pkl", "rb"))
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 12
    t0s = [120, 365]
    jobs = [(f, 3000 + i, t0, pre) for t0 in t0s for f in TRUTHS for i in range(n)]
    t = time.time()
    with Pool(16) as pool:
        res = pool.map(job, jobs)
    pickle.dump(res, open("migrate.pkl", "wb"))
    print(f"{len(jobs)} learners in {time.time() - t:.0f}s; max replay error vs stored state:",
          max(o["replay_err"] for *_, o in res))
