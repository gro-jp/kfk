//! the tables; nothing is ever deleted from tasks, runs or events
pub const SCHEMA: &str = "
create table if not exists config(k text primary key, v text);
create table if not exists accounts(slot integer primary key, label text, minted text, off integer default 0,
  windows text default '{}', asof real);
create table if not exists seats(seat text primary key, role text, slot integer, sid text, pid integer, since real,
  ctx integer, model text default '', effort text default '', state text default 'stopped',
  restarts text default '[]', idle_since real, note text default '');
create table if not exists tasks(id integer primary key autoincrement, parent integer, owner text default '',
  title text not null, spec text default '', dod text default '', chk text default '', repo text default '',
  base text default '', class text default 'impl', model text default '', effort text default '',
  timeout_s integer, max_attempts integer, deps text default '', status text default 'todo',
  attempts integer default 0, runner integer, result text default '', created real, updated real,
  kind text default '', num integer default 0, label text default '', old text default '', tests text default '',
  eval text default '', paused integer default 0);
create table if not exists runs(id integer primary key autoincrement, task integer, attempt integer, slot integer,
  model text, effort text, pid integer, status text, started real, ended real, dir text default '', wd text default '',
  check_rc integer, in_tok integer default 0, cw_tok integer default 0, cr_tok integer default 0,
  out_tok integer default 0, cost real default 0, turns integer default 0, note text default '');
create table if not exists events(id integer primary key autoincrement, ts real, task integer, actor text,
  kind text, data text);
create table if not exists sessions(sid text primary key, seat text, role text, slot integer, model text, effort text,
  started real, ended real, path text default '', bytes_done integer default 0, last text default '');
create table if not exists spend(sid text, hour integer, in_tok integer default 0, cw_tok integer default 0,
  cr_tok integer default 0, out_tok integer default 0, turns integer default 0, primary key(sid, hour));
create table if not exists loops(task integer primary key, pid integer, born integer);
create table if not exists hold(one integer primary key, since real, how text);
create table if not exists model_windows(model text not null, slot integer not null, window integer not null,
  primary key(model, slot));
create table if not exists notices(what text primary key, since real, seen real, sent real, tried real);
create table if not exists landings(task integer not null, repo text not null, top text not null,
  branch text not null, sha text not null, at real, primary key(task, repo));
create table if not exists starts(task integer not null, repo text not null, branch text not null, sha text not null,
  at real, primary key(task, repo, branch));
create index if not exists tasks_parent on tasks(parent, status);
create table if not exists limits(slot integer not null, win text not null, hour integer not null, high real not null,
  last real not null, resets real, primary key(win, slot, hour)) without rowid;
create index if not exists runs_task on runs(task);
";

/// columns and indexes added after the first release; `alter table` fails harmlessly where they already exist
pub const ADDED: &[&str] = &[
    "alter table seats add column note text default ''",
    "alter table tasks add column kind text default ''",
    "alter table tasks add column num integer default 0",
    "alter table tasks add column label text default ''",
    "alter table tasks add column old text default ''",
    "alter table tasks add column tests text default ''",
    "alter table tasks add column eval text default ''",
    "alter table tasks add column paused integer default 0",
    "create unique index if not exists tasks_label on tasks(label) where label!=''",
    "alter table runs add column runner integer",
    // When a process started, which with its process id names one process for good (v0.0.8). A task's runner is
    // recorded as "<process id>:<start>": a kfk from before, which writes `runner` alone, cannot leave another
    // runner's start standing beside its own process id.
    "alter table tasks add column runner_born text",
    "alter table runs add column pid_start integer",
    "alter table runs add column runner_start integer",
    // What an attempt's agent and check are given in their environment and hand on to everything they start: by
    // it, what the attempt left running is found, whatever session or group it is in by then.
    "alter table runs add column mark text",
    // What an attempt has at work now, its agent and then its check, as "<process id>:<start>". The process on
    // record (`pid`) is the attempt's own, which leads the group they are in; should that one be killed, they are
    // still known for sure by this.
    "alter table runs add column work text",
    // how often a runner of this task has died without a verdict since the task was last decided on
    "alter table tasks add column deaths integer default 0",
    // What kfk itself last wrote into `result` while it could not run the task: what it waits for, or why it could
    // not. As long as `result` is still that, it is kfk's to take off again; what anyone else wrote is not.
    "alter table tasks add column said text",
    // Which worktree of its own the task is on, counted from none: a task whose worktree cannot be worked in is given
    // another one, with a branch of its own, and what there was stays as it is.
    "alter table tasks add column tree integer default 0",
    // Since when an attempt's check has said "not yet" (exit 75): its agent is gone, and only the check is run again
    // until it says yes or no. Such an attempt holds no place among the agents.
    "alter table runs add column pending_since real",
    // What an account said when it was last asked with one small request, for each model family it was asked for:
    // a JSON map from the family to {at, state} (`kfk_usage::Probes`). A kfk from before does not read it.
    "alter table accounts add column probed text default '{}'",
    // The seat was put on its slot by its owner, by name: kfk leaves it there while that account is not full.
    "alter table seats add column pinned integer default 0",
    // When diwan last asked every account for the node, at its limit, and found no other place for it: it does not
    // ask them all again for it before probe_every_s has passed. A kfk from before does not read it.
    "alter table seats add column stuck real",
    // A node's session is replaced by a new one before it grows old (v0.0.18, docs/sessions.md). How often the
    // session the seat has now was compacted; where its replacement stands (`renew::stage`) and why; what the
    // session left for the next one (`kfk handoff`) and when; what its node last said as a turn ended, and what it
    // was last told as one began, and when. How often the session had been compacted when a turn of its node last
    // began or ended: what was added since is the turn's own. Which session the hand-off was written in, and
    // whether a session has been replaced since that wrote none (the hand-off is an older one then). A kfk from
    // before reads none of them.
    "alter table seats add column compactions integer default 0",
    "alter table seats add column renew integer default 0",
    "alter table seats add column renew_why text",
    "alter table seats add column handoff text",
    "alter table seats add column handoff_at real",
    "alter table seats add column said text",
    "alter table seats add column said_at real",
    "alter table seats add column told text",
    "alter table seats add column told_at real",
    "alter table seats add column compactions_seen integer default 0",
    "alter table seats add column handoff_sid text",
    "alter table seats add column handoff_old integer default 0",
    // A fleet is taken down gracefully (v0.0.19, docs/shutdown.md). Since when a turn of the seat's node has been
    // open, by what its hooks say (null: none is); the hold on the fleet that its node was told of in the middle of
    // a turn, by when that hold was set; and how many runners at a time the loop of a ticket was asked for, with
    // which `kfk up` starts it again. A kfk from before reads none of them.
    "alter table seats add column turn real",
    "alter table seats add column wound real",
    "alter table loops add column jobs integer default 0",
    // Each role has its own rule for its context (v0.0.20, docs/sessions.md). What the model of the seat's node
    // takes at most, as its status line says, and how large the context of the session it has was when it was first
    // seen. Of every session: that first size, when it first wrote to a ticket and how large its context was then
    // (the difference is what picking the work up cost it), and how often it was compacted in the middle of a turn
    // and how often between turns. Of an attempt: how often its agent's session was compacted. A kfk from before
    // reads none of them.
    "alter table seats add column window integer",
    "alter table seats add column ctx0 integer",
    "alter table sessions add column ctx0 integer",
    "alter table sessions add column acted real",
    "alter table sessions add column acted_ctx integer",
    "alter table sessions add column compactions integer default 0",
    "alter table sessions add column idle_compactions integer default 0",
    "alter table runs add column compactions integer default 0",
    // What the node of a seat was started to compact at, as its own environment says (a setting that was changed
    // since does not reach a node that runs), and how large the context of its session was at its first step on the
    // work: what the session has grown by is measured from there (v0.0.22).
    "alter table seats add column cap integer",
    "alter table seats add column acted_ctx integer",
    // A loop that `kfk down` ended is marked (v0.0.22): by that `kfk up` knows it from one that was killed, or that
    // crashed, which it does not start again.
    "alter table loops add column down integer",
    // The hold on the fleet says which process set it (`kfk down`, with when that process started), so that a
    // `kfk up` that lifts it can wait for a `kfk down` that is still at work to see so; and that the `kfk down`
    // that set it marks the loops it ends (v0.0.22). A hold of a kfk before says neither.
    "alter table hold add column pid integer",
    "alter table hold add column born integer",
    "alter table hold add column marks integer",
    // The ticket whose work a task reviews: by it the rounds of review of one piece of work are counted.
    "alter table tasks add column reviews integer",
    // Which kind of account a slot holds: `sub`, a subscription's token, or `key`, an API key. Of an attempt and of a
    // node's session: the kind of the account it began on. Of an attempt also where its session said it had its key
    // from (`apiKeySource` of Claude Code's first line). Null: not known, as a kfk from before wrote the row, no
    // process ever ran, or Claude Code did not say.
    "alter table accounts add column kind text default 'sub'",
    "alter table runs add column kind text",
    "alter table runs add column src text",
    "alter table sessions add column kind text",
    // Its owner's yes to paying for what agents do on an API key: the last run there was when it was given (what is
    // spent is counted from the next one on), up to how many dollars, and the address that the key may be sent to; and
    // why kfk took it back, where it did. Beside `off`, which stays 1 for such an account: an earlier kfk, which goes by
    // that column, starts nothing on it, and nor does whatever of this one places anything but an agent.
    "alter table accounts add column paid_after integer",
    "alter table accounts add column paid_usd real",
    "alter table accounts add column paid_to text",
    "alter table accounts add column unpaid text",
    // Up to how many dollars an attempt on an API key may cost, as it was found when it began: its agent keeps that limit,
    // whatever the setting is by then, and as much is set aside for it. Null for every other attempt.
    "alter table runs add column allowed real",
    // When the process of a seat's node started: a process id alone can be another program's by now.
    "alter table seats add column born integer",
    // A yes ends with the key it was for, and with an owner's `off`: also where a kfk from before does either, which
    // knows nothing of these columns. (Both write `off`, whatever it was; giving a yes does not.)
    "create trigger if not exists paid_ends after update of off on accounts when new.kind='key' begin update accounts set paid_after=null, paid_usd=null, paid_to=null, unpaid=null where slot=new.slot; end",
];

/// Settings renamed after the first release, each as (the name before, the name now). It is one list, written out
/// for the two places where a name of before can still stand:
/// - `RENAMES`, the pairs: a settings file that names a setting as it was called before is read under the name it
///   has now (`settings::parse`);
/// - `RENAMED`, the same as statements: a value set under the old name in the `config` table of an earlier kfk
///   moves to the new one, before the rows are carried into the file.
///
/// To rename a setting, give it its new name in `DEFAULTS` and add the pair here. One that is renamed again gets a
/// pair from each of its earlier names to the name it has now.
macro_rules! renamed {
    ($(($before:literal, $now:literal)),* $(,)?) => {
        pub const RENAMES: &[(&str, &str)] = &[$(($before, $now)),*];
        pub const RENAMED: &[&str] = &[$(concat!("update or ignore config set k='", $now, "' where k='", $before, "'")),*];
    };
}
renamed![("mizan_every", "diwan_every")];
