"""Experiment 1: how well does each memory model predict a learner's answers?

Learners study the 456 grammar points with the app's current scheduler (FSRS-5 defaults) for a
year. Each model is fitted on the log up to a cut-off and predicts the answers after it.
Two splits: 'early' (fit on 60 days, predict days 60-120: a new user) and 'late' (fit on 270
days, predict 270-365). Pretrained models are fitted once on 90 other learners."""
import json, pickle, sys, time
import numpy as np
import torch
from multiprocessing import Pool
from models import FSRS, SBD, HLR, GRU, clone
from truth import TRUTHS
from sim import Scheduler, Learner
from fit import sequences, fit, fit_pooled, predict_window, metrics

DAYS = 365


def simulate(args):
    fam, seed = args
    torch.set_num_threads(1)
    rng = np.random.default_rng(seed)
    L = Learner(TRUTHS[fam](456, rng), Scheduler(FSRS(version=5), 456, rng=rng), rng)
    L.run(0, DAYS)
    return fam, seed, L.log


def pretrain(logs):
    torch.set_num_threads(16)
    seqs = [sequences(log, max_len=64) for log in logs]
    out = {}
    for name, m, iters in [("GRU", GRU(10), 1500), ("FSRS-6", FSRS(version=6), 300), ("SBD", SBD(), 300), ("HLR", HLR(), 300)]:
        t = time.time()
        out[name] = fit_pooled(m, seqs, iters=iters, lr=0.03 if name != "GRU" else 0.02)
        print(f"pretrained {name} in {time.time() - t:.0f}s", flush=True)
    return out


def evaluate(args):
    fam, seed, log, pre = args
    torch.set_num_threads(1)
    res = {}
    for split, cut, end in [("early", 60, 120), ("late", 270, 365)]:
        seqs = sequences(log, until=cut, max_len=64)
        n_train = int(seqs[3].sum())
        _, y = predict_window(FSRS(version=5), log, cut, end)
        y_tr = np.array([o for c, t, o in log if t < cut])
        cands = {
            "AVG (mean of past answers)": None,
            "FSRS-5 default (app now)": FSRS(version=5),
            "FSRS-6 default": FSRS(version=6),
            "FSRS-6 pretrained": clone(pre["FSRS-6"]),
            "FSRS-6 fitted": fit(FSRS(version=6), seqs, iters=150, lr=0.04),
            "SBD paper weights": SBD(),
            "SBD fitted": fit(clone(pre["SBD"]), seqs, iters=150, lr=0.03),
            "HLR fitted": fit(clone(pre["HLR"]), seqs, iters=150, lr=0.05),
            "GRU pretrained": clone(pre["GRU"]),
            "GRU fine-tuned": fit(clone(pre["GRU"]), seqs, iters=60, lr=0.005,
                                  prior=[p.clone() for p in pre["GRU"].params()], prior_w=200.0),
        }
        for name, m in cands.items():
            if m is None:
                p = np.full(len(y), y_tr.mean())
            else:
                p, _ = predict_window(m, log, cut, end)
            res[(split, name)] = metrics(p, y) + (len(y),)
    return fam, seed, res


if __name__ == "__main__":
    t0 = time.time()
    with Pool(16) as pool:
        popu = pool.map(simulate, [(f, 1000 + i) for f in TRUTHS for i in range(30)])
        print(f"population simulated in {time.time() - t0:.0f}s", flush=True)
        pre = pretrain([log for _, _, log in popu])
        pickle.dump(pre, open("pretrained.pkl", "wb"))
        print("GRU weights:", pre["GRU"].n_params())
        tests = pool.map(simulate, [(f, 2000 + i) for f in TRUTHS for i in range(20)])
        out = pool.map(evaluate, [(f, s, log, pre) for f, s, log in tests])
    rows = {}
    for fam, seed, res in out:
        for (split, name), v in res.items():
            rows.setdefault((split, name, fam), []).append(v)
    pickle.dump(rows, open("bench.pkl", "wb"))
    for split in ["early", "late"]:
        print(f"\n== {split}: log loss / RMSE(bins) / AUC, mean over 20 learners per family")
        names = list(dict.fromkeys(n for (s, n, f) in rows if s == split))
        print(f"{'model':30s}" + "".join(f"{f:>24s}" for f in TRUTHS) + f"{'all':>10s}")
        for n in names:
            cells, lls = [], []
            for f in TRUTHS:
                a = np.array(rows[(split, n, f)])[:, :3].mean(0)
                lls.append(a[0])
                cells.append(f"{a[0]:.4f}/{a[1]:.3f}/{a[2]:.3f}")
            print(f"{n:30s}" + "".join(f"{c:>24s}" for c in cells) + f"{np.mean(lls):>10.4f}")
    print(f"\ntotal {time.time() - t0:.0f}s")
