# Checks that are run by hand

These are not run by `cargo test`, the coverage gate or CI. Two of them start real `claude` sessions, which needs
a signed-in Claude Code and spends tokens; the third needs the kfk of the release before. Run them by hand before
a release that touches what they prove. Each uses a data home, a repository and a tmux server of its own under
`/tmp`, and never a live fleet.

| Script | What it proves | Run it when you change | Cost |
| --- | --- | --- | --- |
| `survive.sh <kfk> claude` | A real Claude Code session runs `kfk exec` and is closed: the exec loop, its runner and the agent go on. | How `kfk exec` and `kfk run` start their processes (`kfk_engine::launch`, `detach.rs`), the exec loop | One short session |
| `pilot.sh <kfk>` | The whole path with real agents: four small tasks under a milestone, pause with `--finish` and `--stop`, resume from the web page, a killed runner, the report, and a server that a real agent leaves running (there for its check, said on the attempt, not stopped). Each attempt is a process of its own with the real agent in its group. 24 checks. | The runner, an attempt, pause and resume, recovery, how an agent's output is read | Seven short agent runs; a few minutes, more when an agent dawdles |
| `upgrade.sh <old kfk> <new kfk>` | An upgrade without a stop: an agent that the old kfk started goes on while the binary is replaced by rename and the keeper restarted, and ends under the runner that began it; what the exec loop starts next is run by the new kfk; the loop itself goes on as the new kfk once it has nothing at work, as the same process (the last task is held back for a while to give it such a round; an old kfk of v0.0.28 or later: one of before stays what it was, and the script says which it saw); an attempt of the new kfk whose runner is killed is ended by that loop; and the old kfk reads and writes the settings through the link the new one made (`kfk config --move-to`). 12 checks. | Anything that passes between kfk's own processes (`_exec`, `_runner`, `_attempt`), the store's columns, recovery, where the settings file is kept and how it is written (`kept.rs`, `settings::write`) | Nothing: a stand-in for the agent |

```sh
cargo build --release
tests/manual/survive.sh "$PWD/target/release/kfk" claude
tests/manual/pilot.sh "$PWD/target/release/kfk"
tests/manual/upgrade.sh ~/.local/bin/kfk "$PWD/target/release/kfk"
tests/manual/upgrade.sh "$PWD/target/release/kfk" "$PWD/target/release/kfk"   # a loop that goes on as the new kfk
```

`survive.sh <kfk> shell` does the same with a plain shell in place of Claude Code; it passed before the loop was
made nobody's child, which is why it proves nothing by itself.

The end-to-end test (`tests/e2e.sh`) has a stand-in for what Claude Code does to its processes. It is a stand-in:
when the two disagree, this directory is right.
