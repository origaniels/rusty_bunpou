import pickle, sys
import numpy as np

res = pickle.load(open(sys.argv[1] if len(sys.argv) > 1 else "migrate.pkl", "rb"))
NAMES = {"M0": "M0 reinterpret S/D", "M1": "M1 replay, keep due", "M2": "M2 replay, due now",
         "M3": "M3 replay, spread 14d", "M4": "M4 replay, selective", "M5": "M5 last 90 days only", "from day 0": "(used from day 0)", "-": ""}
for t0 in sorted({r[2] for r in res}):
    rows = {}
    for fam, seed, tt, out in res:
        if tt != t0:
            continue
        stay = out[("stay on FSRS-5", "-")]
        for k, v in out.items():
            if k == "replay_err":
                continue
            d = dict(v)
            d["rev_rel"] = v["reviews"] / stay["reviews"]
            d["dknow"] = v["know"] - stay["know"]
            d["extra14"] = v["first14"] - stay["first14"]
            rows.setdefault(k, []).append(d)
    print(f"\n=== switch at day {t0} ({len(rows[('stay on FSRS-5', '-')])} learners; 180 days after)")
    print(f"{'model':16s} {'strategy':24s} {'rev/day':>8s} {'vs stay':>8s} {'+rev 14d':>9s} {'peak 14d':>9s} "
          f"{'ret 30d':>8s} {'ret 180d':>9s} {'know':>7s} {'Δknow':>7s} {'moved':>6s} {'Δivl×':>6s} {'>1.5×':>6s}")
    for (m, s), v in rows.items():
        a = lambda k: np.mean([x[k] for x in v])
        mv = (f"{a('moved'):6.0f} {2 ** a('med_change'):6.2f} {a('far'):6.0%}") if "moved" in v[0] else ""
        print(f"{m:16s} {NAMES[s]:24s} {a('reviews')/180:8.2f} {a('rev_rel'):8.2f} {a('extra14'):+9.0f} {a('peak14'):9.1f} "
              f"{a('ret30'):8.3f} {a('ret'):9.3f} {a('know'):7.3f} {a('dknow'):+7.3f} {mv}")
