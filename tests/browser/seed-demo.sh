#!/bin/bash
# Fill a throwaway data home with tickets at every level and in every lane, two of them with an agent "at work",
# and serve it.   seed-demo.sh <web address>     (run by tests/browser.sh, which exports what this needs)
# It empties the data home first, so it takes none but one under the directory browser.sh made for this run.
# The runner of the two running tasks is $KFK_DEMO_RUNNER (a process that lives as long as the checks do).
set -euo pipefail
K=${KFK_BIN:?}; H=${KFK_HOME:?}; ADDR=${1:?the address to serve on}
case "$H" in "${KFK_BROWSER_TMP:?}"/?*) ;; *) echo "seed-demo.sh: $H is not under $KFK_BROWSER_TMP: this script empties the data home it is given" >&2; exit 2 ;; esac
rm -rf "$H"; mkdir -p "$H/repo"
echo '{}' > "$KFK_TOKEN_FILE"
(cd "$H/repo" && git init -q && git -c user.email=t@t -c user.name=t commit -q --allow-empty -m init)
"$K" config project_dir "$H/repo" >/dev/null; "$K" config web_addr "$ADDR" >/dev/null
# (a number that the file names, here at its default, so that nothing else changes: the Settings page marks such a
# setting as set, and the checks then see that mark as well)
"$K" config timeout_s 1200 >/dev/null
# (and the switch that gives the Settings page its fields and buttons, so that the checks meet them: it is off as
# kfk is installed)
"$K" config web_settings on >/dev/null
q() { sqlite3 "$H/kfk.db" "$1"; }
add() { "$K" task add "$@" --repo "$H/repo" >/dev/null; }
add "Create the website" --kind goal --spec "A public site for the product, with sign-up."
add "Release to production" --kind goal --spec "The first production release."
add "Landing page live" --parent G-1 --owner o1 --spec "Hero, pricing, footer." --dod "The page is served at /" --check 'test -f index.html'
add "Sign-up works" --parent G-1 --owner o2 --spec "Email sign-up with confirmation." --dod "A new user can sign up" --check 'true'
add "GCP deployed" --parent G-2 --owner o3 --spec "Cloud Run service behind the load balancer." --dod "curl returns 200" --check 'true'
add "Monitoring" --parent G-2 --owner o3 --spec "Dashboards and alerts." --dod "An alert fires on 5xx" --check 'true'
add "Hero section" --parent M-1 --class mech --spec "Write the hero block in index.html" --dod "h1 present" --check 'grep -q "<h1" index.html' --tests "The headline is visible at 320px wide" --eval "No layout shift; text contrast AA"
add "Pricing table" --parent M-1 --spec "Three plans" --dod "three columns" --check 'true' --dep T-1
add "Footer links" --parent M-1 --class mech --spec "Footer" --dod "links" --check 'true'
add "Test login screen" --parent M-2 --spec "Playwright test for login" --dod "test passes" --check 'true' --tests "Wrong password shows an error
Locked account shows the unlock link" --eval "Runs in under 30 seconds"
add "Confirmation email" --parent M-2 --class hard --spec "Send and verify" --dod "mail arrives" --check 'true'
add "Email template" --parent T-5 --class mech --spec "HTML template" --dod "renders" --check 'true'
add "Token verification" --parent T-5 --spec "Verify endpoint" --dod "200 on valid token" --check 'true' --dep T-5.1
add "Build the container" --parent M-3 --spec "Dockerfile" --dod "image builds" --check 'true'
add "Terraform for Cloud Run" --parent M-3 --class hard --spec "IaC" --dod "plan is clean" --check 'true' --dep T-6
add "A task on its own" --spec "No milestone above it" --dod "done" --check 'true'
add "Old stream without a goal" --kind milestone --owner o1 --spec s --dod d --check true
q "update tasks set status='done', result='branch kfk/T1, check passed on attempt 1 (haiku/low, slot login)' where label='T-1'"
"$K" task fail T-6 --result "check still failing after 3 attempts" >/dev/null
"$K" task block T-4 --result "needs owner: which test account may the login test use?" >/dev/null
"$K" task cancel T-3 --result "not needed" >/dev/null
sleep 900 > /dev/null 2>&1 < /dev/null & echo $! > "$H/agent.pid"   # stands in for an agent; browser.sh ends it
q "update tasks set status='running', runner=${KFK_DEMO_RUNNER:-$$}, attempts=1 where label in ('T-2','T-5.1')"
q "insert into runs(task,attempt,slot,model,effort,pid,status,started,dir,wd) select id,1,-1,'sonnet','medium',null,'running',strftime('%s','now')-250,'','' from tasks where label='T-2'"
q "insert into runs(task,attempt,slot,model,effort,pid,status,started,dir,wd,in_tok,out_tok) select id,1,-1,'haiku','low',$(cat "$H/agent.pid"),'running',strftime('%s','now')-40,'','',1200,300 from tasks where label='T-5.1'"
q "insert into runs(task,attempt,slot,model,effort,status,started,ended,check_rc,note,in_tok,cw_tok,cr_tok,out_tok,turns) select id,1,-1,'haiku','low','pass',strftime('%s','now')-3600,strftime('%s','now')-3500,0,'check passed',900,4000,22000,700,6 from tasks where label='T-1'"
q "insert into runs(task,attempt,slot,model,effort,status,started,ended,check_rc,note,in_tok,out_tok,turns) select id,n,-1,'opus','high','fail',strftime('%s','now')-2000+n*300,strftime('%s','now')-1900+n*300,1,'check exit 1',5000,1500,9 from tasks, (select 1 n union select 2 union select 3) where label='T-6'"
"$K" task pause M-4 >/dev/null
# Give the node, account, terminal and transcript pages something to show without starting a node.
q "insert into accounts(slot,label,minted,asof) values(0,'you@example.com','2026-01-01',strftime('%s','now'))"
q "insert into seats(seat,role,slot,model,effort,state) values('cos','cos',0,'sonnet','medium','stopped')"
python3 - "$H" <<'PYDEMO'
import json, pathlib, sqlite3, sys, time
home = pathlib.Path(sys.argv[1])
lines = [{"type": "user", "message": {"content": "Review the landing page."}},
         {"type": "assistant", "message": {"content": [{"type": "thinking", "thinking": "Reviewing the brief."}]}},
         {"type": "result", "result": "The review is complete."}]
log = home / "demo.jsonl"
log.write_text("".join(json.dumps(line) + "\n" for line in lines))
with sqlite3.connect(home / "kfk.db") as db:
    db.execute("update accounts set windows=? where slot=0", (json.dumps({"five_hour": {"util": 42, "reset": time.time()+3600}}),))
    db.execute("insert into sessions(sid,seat,role,slot,model,effort,started,ended,path) values('demo','cos','cos',0,'sonnet','medium',?,?,?)",
               (time.time() - 200, time.time() - 60, str(log)))
    db.execute("insert into spend(sid,hour,in_tok,out_tok,turns) values('demo',?,1200,400,3)", (int(time.time()) // 3600,))
    run_dir = home / "runs" / "3"
    run_dir.mkdir(parents=True, exist_ok=True)
    (run_dir / "stream.jsonl").write_bytes(log.read_bytes())
    db.execute("update runs set dir=? where id=3", (str(run_dir),))
PYDEMO
"$K" web start | tail -1
