# Checks that need a real Claude Code session

These are not run by `cargo test`, the coverage gate or CI: they start real `claude` sessions, which needs a
signed-in Claude Code and spends tokens. Run them by hand before a release that touches what they prove. Each
uses a data home, a repository and a tmux server of its own under `/tmp`, and never a live fleet.

| Script | What it proves | Run it when you change | Cost |
| --- | --- | --- | --- |
| `survive.sh <kfk> claude` | A real Claude Code session runs `kfk exec` and is closed: the exec loop, its runner and the agent go on. | How `kfk exec` and `kfk run` start their processes (`kfk_engine::launch`, `detach.rs`), the exec loop | One short session |
| `pilot.sh <kfk>` | The whole path with real agents: four small tasks under a milestone, pause with `--finish` and `--stop`, resume from the web page, a killed runner, the report, and a server that a real agent leaves running (there for its check, said on the attempt, not stopped). 23 checks. | The runner, an attempt, pause and resume, recovery, how an agent's output is read | Seven short agent runs; a few minutes, more when an agent dawdles |

```sh
cargo build --release
tests/manual/survive.sh "$PWD/target/release/kfk" claude
tests/manual/pilot.sh "$PWD/target/release/kfk"
```

`survive.sh <kfk> shell` does the same with a plain shell in place of Claude Code; it passed before the loop was
made nobody's child, which is why it proves nothing by itself.

The end-to-end test (`tests/e2e.sh`) has a stand-in for what Claude Code does to its processes. It is a stand-in:
when the two disagree, this directory is right.
