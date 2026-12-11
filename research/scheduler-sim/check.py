import time, numpy as np, torch
from datetime import datetime, timedelta, timezone
from models import FSRS, SBD, HLR, GRU
from truth import TRUTHS
from sim import Scheduler, Learner
# 1. FSRS-6 matches py-fsrs
from fsrs import Scheduler as PS, Card, Rating
ps = PS(enable_fuzzing=False, learning_steps=(), relearning_steps=())
c = Card(); t = datetime(2026,1,1,tzinfo=timezone.utc)
m = FSRS(version=6); st=None; last=None
for k,(dt,r) in enumerate([(0,3),(0.2,3),(2,3),(7,1),(8,3),(30,3)]):
    now = t+timedelta(days=dt)
    c,_ = ps.review_card(c, Rating(r), now)
    st = m.init([r]) if st is None else m.step(st, torch.tensor([dt-last]), [r]); last=dt
    print(f"py-fsrs S={c.stability:.4f} D={c.difficulty:.4f} | mine S={float(st[0,0]):.4f} D={float(st[0,1]):.4f}")
# 2. one learner per truth under the app's current scheduler
for fam, Tr in TRUTHS.items():
    rng = np.random.default_rng(1)
    t0=time.time()
    L = Learner(Tr(456, rng), Scheduler(FSRS(version=5), 456, rng=rng), rng)
    L.run(0, 365)
    r = [L.ret[d] for d in range(200,365)]
    ivs = L.sched.due[L.sched.state==2]-L.sched.last[L.sched.state==2]
    print(fam, f"{time.time()-t0:.1f}s reviews {len(L.log)} per day(200-365) {np.mean([L.daily[d] for d in range(200,365)]):.1f} "
          f"retention {sum(a for a,_ in r)/sum(b for _,b in r):.3f} know {L.know[364]:.3f} median interval {np.median(ivs):.0f}d")
