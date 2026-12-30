#!/usr/bin/env python3
"""Ten weeks of made-up work for the picture of the Analytics page: a fleet that works on weekdays, less at night, and
gets more done as it grows, laid back from the hour and the weekday it is run at.   seed-month.py <kfk.db>
Written on top of the demo data (seed-demo.sh), as tests/screenshots.sh does. Only into a throwaway data home: the
database must lie under KFK_BROWSER_TMP."""
import math, os, random, sqlite3, sys, time

tmp = os.environ.get("KFK_BROWSER_TMP")
if not tmp or not os.path.realpath(sys.argv[1]).startswith(os.path.realpath(tmp) + os.sep):
    raise SystemExit("seed-month.py writes only into a throwaway data home (one under KFK_BROWSER_TMP)")

r, now, DAYS = random.Random(5), time.time(), 70
NODES = [("cos", "cos", "fable")] + [(f"o{i}", "orch", "opus") for i in range(1, 5)]

def busy(start):
    """how much is going on at an hour, up to 1"""
    at, grown = time.localtime(start), .35 + .65 * (1 - (now - start) / 86400 / DAYS)
    day = .25 + .75 * max(0, math.sin((at.tm_hour - 6) / 12 * math.pi)) if 6 <= at.tm_hour <= 20 else .2
    return grown * day * (.25 if at.tm_wday >= 5 else 1)

with sqlite3.connect(sys.argv[1], timeout=20) as db:
    tickets = iter(range(1000, 100_000))
    def task(reviews=None):
        n = next(tickets)
        db.execute("insert into tasks(id,owner,title,class,status,created,updated,kind,num,label,reviews) values(?,'o1','A task of the past','impl','done',?,?,'task',?,?,?)",
                   (n, now - DAYS * 86400, now - 86400, n, f"T-{n}", reviews))
        return n
    def run(ticket, attempt, status, rc, start, took, model, size):
        db.execute("insert into runs(task,attempt,slot,model,effort,status,started,ended,check_rc,in_tok,cw_tok,cr_tok,out_tok,turns,note) values(?,?,1,?,'medium',?,?,?,?,?,?,?,?,12,'')",
                   (ticket, attempt, model, status, start, start + took, rc, *(int(n * size) for n in (2_000, 60_000, 700_000, 9_000))))
    for seat, role, model in NODES:
        db.execute("insert into sessions(sid,seat,role,slot,model,effort,started) values(?,?,?,1,?,'high',?)", (f"past-{seat}", seat, role, model, now - DAYS * 86400))
    # how full the limits of the three example accounts were (by a generator of its own: the work stays as it was)
    more = random.Random(6)
    for slot, share in enumerate((.95, .7, .4)):
        five = week = 0
        for hour in range(DAYS * 24, -1, -1):
            five, week = five * (hour % 5 != slot), week * (hour % 168 != 50 * slot)
            used = busy(now - hour * 3600) * share * more.uniform(.5, 1.5)
            five, week = min(100, five + 24 * used), min(100, week + 1.9 * used)
            for win, util, left in ("five_hour", five, (hour - slot) % 5), ("seven_day", week, (hour - 50 * slot) % 168):
                db.execute("insert or replace into limits(slot,win,hour,high,last,resets) values(?,?,?,?,?,?)", (slot, win, int(now // 3600) - hour, util, util, now + (left - hour) * 3600))
    for hour in range(DAYS * 24, 0, -1):
        start = now - hour * 3600
        much = busy(start)
        for _ in range(int(much * 7) + (r.random() < much * 7 % 1)):
            ticket, at, model, attempt = task(), start + r.random() * 2400, r.choices(["sonnet", "opus", "haiku"], [6, 3, 1])[0], 1
            size, took = r.uniform(.4, 1.8) * (3 if model == "opus" else 1), r.uniform(300, 1500)
            while r.random() > .92 - .2 * hour / 24 / DAYS and attempt < 3 and at + took < now:
                run(ticket, attempt, *r.choices([("fail", 1), ("limit", None), ("fail", 75), ("lost", None)], [7, 2, 1, .4])[0], at, took * .6, model, size * .6)
                at, attempt = at + took * .7, attempt + 1
            if at + took >= now:
                continue
            run(ticket, attempt, "pass", 0, at, took, model, size)
            if r.random() < .18 and at + took + 900 < now:
                review = task(ticket)
                if r.random() < .3:
                    run(review, 1, "fail", 69, at + took + 60, 400, "opus", .5)
                run(review, 2, "pass", 0, at + took + 500, 400, "opus", .5)
        for seat, role, _ in NODES:
            if r.random() < much * 1.2:
                db.execute("insert or ignore into spend(sid,hour,in_tok,cw_tok,cr_tok,out_tok,turns) values(?,?,3000,?,?,?,20)",
                           (f"past-{seat}", int(start // 3600), int(r.uniform(20_000, 60_000)), int(r.uniform(5e5, 4e6)), int(r.uniform(3_000, 16_000))))
