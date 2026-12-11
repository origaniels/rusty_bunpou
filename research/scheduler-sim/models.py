"""Memory models, all in torch (float64), vectorised over cards.

Every model has the same interface so the simulator, the fitter and the migration code
can treat them alike:
    init(g)               -> state [k, ds]       state after a card's first review (grade g)
    step(state, e, g)     -> state               after a later review, e = days since previous
    R(state, t)           -> p                   predicted recall t days after the last review
    interval(state, T)    -> days                when predicted recall falls to T
Grades: 1 = wrong, 3 = right (the app's grammar quiz is binary).
"""
import math
import torch

torch.set_default_dtype(torch.float64)
F = torch.float64


def _t(x):
    return torch.as_tensor(x, dtype=F)


# ----------------------------------------------------------------------------------- FSRS
FSRS5_W = [0.40255, 1.18385, 3.173, 15.69105, 7.1949, 0.5345, 1.4604, 0.0046, 1.54575, 0.1192,
           1.01925, 1.9395, 0.11, 0.29605, 2.2698, 0.2315, 2.9898, 0.51655, 0.6621]
FSRS6_W = [0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666, 0.796,
           1.4835, 0.0614, 0.2629, 1.6483, 0.6014, 1.8729, 0.5425, 0.0912, 0.0658, 0.1542]
FSRS6_LO = [0.001] * 4 + [1.0, 0.001, 0.001, 0.001, 0.0, 0.0, 0.001, 0.001, 0.001, 0.001, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.1]
FSRS6_HI = [100.0] * 4 + [10.0, 4.0, 4.0, 0.75, 4.5, 0.8, 3.5, 5.0, 0.25, 0.9, 4.0, 1.0, 6.0, 2.0, 2.0, 0.8, 0.8]


class FSRS:
    """FSRS-5 (19 weights, fixed decay 0.5, as in the app's fsrs.rs) or FSRS-6 (21 weights)."""
    ds = 2

    def __init__(self, w=None, version=6):
        self.version = version
        w = w if w is not None else (FSRS6_W if version == 6 else FSRS5_W)
        self.w = _t(w).clone()
        self.name = f"FSRS-{version}"

    def params(self):
        return [self.w]

    def clamp_(self):
        if self.version == 6:
            with torch.no_grad():
                self.w.copy_(torch.clamp(self.w, _t(FSRS6_LO), _t(FSRS6_HI)))

    def decay(self):
        return self.w[20] if self.version == 6 else _t(0.5)

    def R(self, st, t):
        d = self.decay()
        factor = 0.9 ** (-1.0 / d) - 1.0
        return (1.0 + factor * t / st[:, 0]) ** (-d)

    def interval(self, st, T):
        d = self.decay()
        factor = 0.9 ** (-1.0 / d) - 1.0
        return st[:, 0] / factor * (T ** (-1.0 / d) - 1.0)

    def _d0(self, g):
        return self.w[4] - torch.exp(self.w[5] * (g - 1.0)) + 1.0

    def init(self, g):
        g = _t(g)
        s = self.w[(g - 1).long()].clamp(min=0.001)
        d = self._d0(g).clamp(1.0, 10.0)
        return torch.stack([s, d], 1)

    def step(self, st, e, g):
        w, s, d = self.w, st[:, 0], st[:, 1]
        g = _t(g)
        e = _t(e)
        r = self.R(st, e.clamp(min=0))
        # stability after a review on a later day
        hard = torch.where(g == 2, w[15], 1.0)
        easy = torch.where(g == 4, w[16], 1.0)
        s_rec = s * (1 + torch.exp(w[8]) * (11 - d) * s ** (-w[9]) * (torch.exp((1 - r) * w[10]) - 1) * hard * easy)
        s_fail = w[11] * d ** (-w[12]) * ((s + 1) ** w[13] - 1) * torch.exp((1 - r) * w[14])
        if self.version == 6:
            s_fail = torch.minimum(s_fail, s / torch.exp(w[17] * w[18]))
            inc = torch.exp(w[17] * (g - 3 + w[18])) * s ** (-w[19])
            inc = torch.where(g >= 2, inc.clamp(min=1.0), inc)
            s_short = s * inc
        else:
            s_fail = torch.minimum(s_fail, s)
            s_short = s * torch.exp(w[17] * (g - 3 + w[18]))
        s_long = torch.where(g == 1, s_fail, s_rec)
        s_new = torch.where(e < 1.0, s_short, s_long).clamp(0.001, 36500.0)
        # difficulty
        dp = d + (-w[6] * (g - 3)) * (10 - d) / 9
        d_new = (w[7] * self._d0(_t(4.0)) + (1 - w[7]) * dp).clamp(1.0, 10.0)
        return torch.stack([s_new, d_new], 1)


# ------------------------------------------------------------------------------------ SBD
SBD_BIN_W = [2.1210, 0.1721, 0.4579, 0.3157, 2.4905, 0.1583, 0.6506]


class SBD:
    """Stability / Brittleness / Difficulty, 7 weights (Schill 2026), binary variant.
    Weights are kept in log space except w1 and w3 (as in the paper's regularisation)."""
    ds = 3

    def __init__(self, w=None):
        w = _t(w if w is not None else SBD_BIN_W)
        self.lw = torch.log(w).clone()
        self.name = "SBD"

    def params(self):
        return [self.lw]

    def clamp_(self):
        with torch.no_grad():
            self.lw.clamp_(-6, 3)

    def W(self, i):  # 1-based, as in the paper
        return torch.exp(self.lw[i - 1])

    def _age(self, st, t):
        return t.clamp(min=0) ** (1.0 / self.W(1)) + torch.sqrt(st[:, 1] * st[:, 0])

    def R(self, st, t):
        t = _t(t)
        alpha = self.W(2) * st[:, 2] ** self.W(3)
        return (1 + self._age(st, t) / st[:, 0]) ** (-alpha)

    def interval(self, st, T):
        s, b, d = st[:, 0], st[:, 1], st[:, 2]
        alpha = self.W(2) * d ** self.W(3)
        a = s * (T ** (-1.0 / alpha) - 1)
        x = (a - torch.sqrt(b * s)).clamp(min=1e-6)
        return x ** self.W(1)

    def init(self, g):
        q = _t(g)
        s = self.W(6) * self.W(5) ** (q - 1)
        b = self.W(4) * self.W(5) ** (1 - q)
        d = self.W(7) + (3 - q).clamp(min=0)
        return torch.stack([s, b, d], 1)

    def step(self, st, e, g):
        q = _t(g)
        e = _t(e)
        s, b, d = st[:, 0], st[:, 1], st[:, 2]
        r = self.R(st, e).clamp(1e-6, 1 - 1e-6)
        alpha = self.W(2) * d ** self.W(3)
        s_new = torch.where(q >= 2, s * r ** (-1.0 / alpha), s * (1 - r) ** self.W(3))
        b_new = self.W(4) * self.W(5) ** (1 - q)
        d_new = d + (3 - q).clamp(min=0)
        return torch.stack([s_new.clamp(1e-4, 1e5), b_new, d_new], 1)


# ------------------------------------------------------------------------------------ HLR
class HLR:
    """Half-life regression (Settles & Meeder 2016): h = 2^(θ·[1, √(1+right), √(1+wrong)])."""
    ds = 2  # counts of right, wrong

    def __init__(self, theta=(-1.0, 1.6, -0.6)):
        self.th = _t(theta).clone()
        self.name = "HLR"

    def params(self):
        return [self.th]

    def clamp_(self):
        pass

    def _h(self, st):
        x = torch.stack([torch.ones_like(st[:, 0]), torch.sqrt(1 + st[:, 0]), torch.sqrt(1 + st[:, 1])], 1)
        return 2 ** (x @ self.th).clamp(-10, 12)

    def R(self, st, t):
        return 2 ** (-_t(t).clamp(min=0) / self._h(st))

    def interval(self, st, T):
        return -self._h(st) * math.log2(T)

    def init(self, g):
        g = _t(g)
        return torch.stack([(g > 1).to(F), (g == 1).to(F)], 1)

    def step(self, st, e, g):
        g = _t(g)
        return st + torch.stack([(g > 1).to(F), (g == 1).to(F)], 1)


# ------------------------------------------------------------------------------------ GRU
class GRU:
    """A small recurrent network (~470 weights) whose output is a forgetting curve: after each
    review it gives a stability S and a decay, R(t) = (1 + f t/S)^-decay with R(S) = 0.9.
    Like the benchmark's GRU, it is pretrained on many users and then fine-tuned on one."""

    def __init__(self, hidden=10, seed=0):
        g = torch.Generator().manual_seed(seed)
        self.h = hidden
        self.ds = hidden
        k = 1 / math.sqrt(hidden)
        u = lambda *sh: ((torch.rand(*sh, generator=g) * 2 - 1) * k).requires_grad_(False)
        self.Wi, self.Wh, self.bi, self.bh = u(3 * hidden, 3), u(3 * hidden, hidden), u(3 * hidden), u(3 * hidden)
        self.Wo, self.bo = u(2, hidden), _t([0.0, -1.0])
        self.name = "GRU"

    def params(self):
        return [self.Wi, self.Wh, self.bi, self.bh, self.Wo, self.bo]

    def n_params(self):
        return sum(p.numel() for p in self.params())

    def clamp_(self):
        pass

    def _cell(self, x, h):
        gi = x @ self.Wi.T + self.bi
        gh = h @ self.Wh.T + self.bh
        ir, iz, inn = gi.chunk(3, 1)
        hr, hz, hn = gh.chunk(3, 1)
        r = torch.sigmoid(ir + hr)
        z = torch.sigmoid(iz + hz)
        n = torch.tanh(inn + r * hn)
        return (1 - z) * n + z * h

    def _x(self, e, g):
        e, g = _t(e), _t(g)
        return torch.stack([torch.log1p(e.clamp(min=0)), (g > 1).to(F), torch.ones_like(e)], 1)

    def _curve(self, st):
        o = st @ self.Wo.T + self.bo
        s = torch.exp(o[:, 0].clamp(-8, 9) + 1.0)
        dec = 0.1 + torch.nn.functional.softplus(o[:, 1])
        return s, dec

    def R(self, st, t):
        s, dec = self._curve(st)
        f = 0.9 ** (-1 / dec) - 1
        return (1 + f * _t(t).clamp(min=0) / s) ** (-dec)

    def interval(self, st, T):
        s, dec = self._curve(st)
        f = 0.9 ** (-1 / dec) - 1
        return s / f * (T ** (-1 / dec) - 1)

    def init(self, g):
        g = _t(g)
        h0 = torch.zeros(len(g), self.h)
        x = torch.stack([torch.zeros_like(g), (g > 1).to(F), torch.zeros_like(g)], 1)
        return self._cell(x, h0)

    def step(self, st, e, g):
        return self._cell(self._x(e, g), st)

    def copy(self):
        m = GRU(self.h)
        for a, b in zip(m.params(), self.params()):
            a.data = b.detach().clone()
        return m


def clone(model):
    """An independent copy of a model with the same weights."""
    if isinstance(model, GRU):
        return model.copy()
    if isinstance(model, FSRS):
        return FSRS(model.w.detach().clone(), model.version)
    if isinstance(model, SBD):
        m = SBD()
        m.lw = model.lw.detach().clone()
        return m
    if isinstance(model, HLR):
        return HLR(model.th.detach().clone())
    raise TypeError(model)
