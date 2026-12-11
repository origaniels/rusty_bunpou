"""Fitting memory models to a review log, replaying a log into model states, and metrics."""
import numpy as np
import torch
from models import _t


def sequences(log, until=None, max_len=None):
    """Per-card padded tensors from a log of (card, time, ok): times [n, L], ok [n, L], mask.
    `max_len` keeps only each card's first reviews (for training, like the FSRS optimizer)."""
    by = {}
    for c, t, ok in log:
        if until is not None and t >= until:
            continue
        by.setdefault(c, []).append((t, ok))
    cards = sorted(by)
    if max_len:
        by = {c: v[:max_len] for c, v in by.items()}
    L = max(len(v) for v in by.values())
    T = np.zeros((len(cards), L))
    O = np.zeros((len(cards), L))
    M = np.zeros((len(cards), L), bool)
    for i, c in enumerate(cards):
        v = by[c]
        T[i, :len(v)] = [x[0] for x in v]
        O[i, :len(v)] = [x[1] for x in v]
        M[i, :len(v)] = True
    return cards, torch.tensor(T), torch.tensor(O), torch.tensor(M)


def forward(model, T, O, M):
    """Predicted recall before every review after the first, and the final state per card."""
    G = torch.where(O > 0.5, 3.0, 1.0)
    st = model.init(G[:, 0])
    P = torch.full(T.shape, float("nan"))
    ps = []
    for k in range(1, T.shape[1]):
        m = M[:, k]
        e = (T[:, k] - T[:, k - 1]).clamp(min=0)
        p = model.R(st, e)
        ps.append(torch.where(m, p, torch.zeros_like(p)))
        new = model.step(st, e, G[:, k])
        st = torch.where(m[:, None], new, st)
    if ps:
        P = torch.cat([torch.full((T.shape[0], 1), float("nan")), torch.stack(ps, 1)], 1)
    return P, st


def fit(model, seqs, iters=150, lr=0.03, prior=None, prior_w=0.0, verbose=False):
    """Adam on the log loss of every non-first review; `prior` (list of tensors) pulls the
    weights towards a pretrained model, more weakly the more reviews there are."""
    _, T, O, M = seqs
    ps = model.params()
    for p in ps:
        p.requires_grad_(True)
    opt = torch.optim.Adam(ps, lr=lr)
    sel = M.clone()
    sel[:, 0] = False
    n = sel.sum()
    for it in range(iters):
        P, _ = forward(model, T, O, M)
        p = P[sel].clamp(1e-5, 1 - 1e-5)
        y = O[sel]
        loss = -(y * torch.log(p) + (1 - y) * torch.log(1 - p)).mean()
        if prior is not None:
            loss = loss + prior_w / n * sum(((a - b) ** 2).sum() for a, b in zip(ps, prior))
        opt.zero_grad()
        loss.backward()
        opt.step()
        model.clamp_()
        if verbose and it % 25 == 0:
            print(it, float(loss))
    for p in ps:
        p.requires_grad_(False)
    return model


def fit_pooled(model, seqs_list, iters=200, lr=0.03, batch=6, seed=0):
    """Pretraining on many users: each step is one Adam step on `batch` random users."""
    rng = np.random.default_rng(seed)
    ps = model.params()
    opt = torch.optim.Adam(ps, lr=lr)
    for it in range(iters):
        pick = [seqs_list[i] for i in rng.choice(len(seqs_list), batch, replace=False)]
        L = max(s[1].shape[1] for s in pick)
        pad = lambda x, v: torch.cat([x, torch.full((x.shape[0], L - x.shape[1]), v, dtype=x.dtype)], 1)
        T = torch.cat([pad(s[1], 0.0) for s in pick])
        O = torch.cat([pad(s[2], 0.0) for s in pick])
        M = torch.cat([pad(s[3], False) for s in pick])
        for p in ps:
            p.requires_grad_(True)
        P, _ = forward(model, T, O, M)
        sel = M.clone()
        sel[:, 0] = False
        p = P[sel].clamp(1e-5, 1 - 1e-5)
        y = O[sel]
        loss = -(y * torch.log(p) + (1 - y) * torch.log(1 - p)).mean()
        opt.zero_grad()
        loss.backward()
        opt.step()
        model.clamp_()
    for p in ps:
        p.requires_grad_(False)
    return model


@torch.no_grad()
def replay(model, log, n, until=None):
    """Memory state of every card from its full history (what a migration must compute)."""
    cards, T, O, M = sequences(log, until)
    _, st = forward(model, T, O, M)
    mem = torch.zeros(n, model.ds)
    mem[torch.tensor(cards)] = st
    return mem


def metrics(p, y):
    p = np.clip(np.asarray(p), 1e-5, 1 - 1e-5)
    y = np.asarray(y, float)
    ll = float(-(y * np.log(p) + (1 - y) * np.log(1 - p)).mean())
    bins = np.minimum((p * 20).astype(int), 19)
    err, w = 0.0, 0
    for b in range(20):
        m = bins == b
        if m.sum():
            err += m.sum() * (p[m].mean() - y[m].mean()) ** 2
            w += m.sum()
    rmse = float(np.sqrt(err / w))
    # AUC by ranks
    order = np.argsort(p)
    ranks = np.empty(len(p))
    ranks[order] = np.arange(1, len(p) + 1)
    pos = y.sum()
    neg = len(y) - pos
    auc = float((ranks[y == 1].sum() - pos * (pos + 1) / 2) / (pos * neg)) if pos and neg else float("nan")
    return ll, rmse, auc


@torch.no_grad()
def predict_window(model, log, t0, t1):
    """Predictions for the reviews in [t0, t1), each from the full history before it."""
    cards, T, O, M = sequences(log, until=t1)
    P, _ = forward(model, T, O, M)
    sel = M & (T >= t0)
    sel[:, 0] = False
    return P[sel].numpy(), O[sel].numpy()
