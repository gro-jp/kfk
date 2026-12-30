#!/usr/bin/env python3
"""Write SQL that fills a kfk data home with N tickets in four levels, in every state, with attempts, and with a month
   of what cos and five orchestrators used (for the Analytics page).
   seed-scale.py <tickets> > seed.sql      (apply with sqlite3 to a data home the binary has created)"""
import random, sys, time

N = int(sys.argv[1])
random.seed(7)
now = time.time()
q = lambda s: "'" + s.replace("'", "''") + "'"
out = ["begin;"]
tid = 0
runs = 0
count = {"goal": 0, "milestone": 0, "task": 0}
WORDS = "login screen billing export parser cache deploy schema search index report queue webhook invoice profile audit backup metrics upload".split()


def title(kind):
    return f"{random.choice(['Add', 'Fix', 'Rework', 'Test', 'Document', 'Speed up'])} the {random.choice(WORDS)} {random.choice(WORDS)} ({kind})"


def status():
    return random.choices(["done", "todo", "running", "failed", "blocked", "cancelled"], [70, 15, 2, 5, 5, 3])[0]


def add(kind, parent, label, num, st, owner):
    global tid, runs
    tid += 1
    result = {"done": "branch kfk/x, check passed on attempt 1 (sonnet/medium, slot 1)", "failed": "check still failing after 3 attempts",
              "blocked": random.choice(["needs owner: which region do we deploy to first?", "no account has headroom for opus"])}.get(st, "")
    attempts = {"done": random.choice([1, 1, 1, 2]), "failed": 3, "running": 1}.get(st, 0) if kind in ("task", "sub") else 0
    created = now - random.uniform(0, 30 * 86400)
    out.append("insert into tasks(id,parent,owner,title,spec,dod,chk,class,status,attempts,runner,result,created,updated,kind,num,label,tests,eval,paused) values("
               f"{tid},{parent or 'null'},{q(owner)},{q(title(kind))},{q('The spec: ' + ' '.join(random.choices(WORDS, k=40)))},{q('Done when the check passes.')},"
               f"{q('cargo test -q')},{q(random.choice(['mech', 'impl', 'hard']))},{q(st)},{attempts},{'1' if st == 'running' else 'null'},{q(result)},{created},{created + 3600},"
               f"{q(kind)},{num},{q(label)},{q('It handles the empty case.')},{q('Readable, tested.')},{1 if random.random() < 0.01 else 0});")
    if kind in ("task", "sub"):
        for a in range(1, attempts + 1):
            runs += 1
            last = a == attempts
            rs = "running" if (st == "running" and last) else ("pass" if (st == "done" and last) else "fail")
            out.append("insert into runs(task,attempt,slot,model,effort,pid,status,started,ended,check_rc,in_tok,cw_tok,cr_tok,out_tok,cost,turns,note,runner) values("
                       f"{tid},{a},1,{q(random.choice(['haiku', 'sonnet', 'opus']))},'medium',null,{q(rs)},{created + 60 * a},{'null' if rs == 'running' else created + 60 * a + 300},"
                       f"{'null' if rs == 'running' else (0 if rs == 'pass' else 1)},{random.randint(500, 5000)},{random.randint(1000, 90000)},{random.randint(10000, 900000)},"
                       f"{random.randint(200, 9000)},{random.uniform(0.01, 2):.3f},{random.randint(3, 60)},'',{'1' if rs == 'running' else 'null'});")
    return tid


goals = max(1, N // 200)
per_goal = 8
per_milestone = max(1, (N - goals - goals * per_goal) // (goals * per_goal) - 1)
for g in range(goals):
    count["goal"] += 1
    gid = add("goal", None, f"G-{count['goal']}", count["goal"], random.choice(["todo", "todo", "done"]), "")
    for m in range(per_goal):
        count["milestone"] += 1
        owner = f"o{1 + count['milestone'] % 5}"
        mid = add("milestone", gid, f"M-{count['milestone']}", count["milestone"], random.choice(["todo", "todo", "done", "cancelled"]), owner)
        for t in range(per_milestone):
            if tid >= N - 3:
                break
            count["task"] += 1
            split = random.random() < 0.05
            st = "todo" if split else status()
            t_id = add("task", mid, f"T-{count['task']}", count["task"], st, owner)
            if split:
                for part in range(1, 4):
                    add("sub", t_id, f"T-{count['task']}.{part}", part, status(), owner)
# What the Analytics page shows beside that. By a generator of its own: the tickets above stay as they were, and with
# them what the checks of the tree and the grid look for.
more = random.Random(11)
for seat, role, model, busy in [("cos", "cos", "fable", 0.5)] + [(f"o{i}", "orch", "opus", 0.9 - 0.12 * i) for i in range(1, 6)]:
    out.append(f"insert into sessions(sid,seat,role,slot,model,effort,started) values('scale-{seat}',{q(seat)},{q(role)},1,{q(model)},'high',{now - 30 * 86400});")
    for back in range(30 * 24):
        if more.random() < busy:
            hour = int(now // 3600) - back
            out.append(f"insert into spend(sid,hour,in_tok,cw_tok,cr_tok,out_tok,turns) values('scale-{seat}',{hour},{more.randint(500, 9000)},{more.randint(9000, 90000)},{more.randint(100000, 5000000)},{more.randint(1000, 20000)},{more.randint(3, 60)});")
# how full the limits of two accounts were, but for the first ten days: nothing is known of those
for slot in 1, 2:
    for back in range(20 * 24):
        for win, turn in ("five_hour", 5), ("seven_day", 168):
            hour, util = int(now // 3600) - back, round(100 * (1 - back % turn / turn) / slot, 1)
            out.append(f"insert into limits(slot,win,hour,high,last,resets) values({slot},'{win}',{hour},{util},{util},{(hour + back % turn + 1) * 3600});")
# some of the attempts that failed did so for a reason that is no verdict on the work
for i, (st, rc) in enumerate([("limit", "null"), ("lost", "null"), ("fail", "75")]):
    out.append(f"update runs set status={q(st)}, check_rc={rc} where status='fail' and id%7={i};")
out.append("commit;")
print("\n".join(out))
print(f"-- {tid} tickets, {runs} attempts", file=sys.stderr)
