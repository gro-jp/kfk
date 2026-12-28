//! kfk notify: where diwan says that the fleet is in trouble
use crate::cmd::ask::secret;
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_diwan as dw;

pub fn notify(c: &Ctx, action: &str) -> Result<i32> {
    match action {
        "status" => {
            let on = c.s.cfg("notify") == "on";
            println!("notices: {}", if on { "on, to the Slack webhook that kfk keeps with its tokens" } else { "off (kfk notify slack turns them on)" });
            for (ts, _, _, data) in c.s.events(None, &["notice"], 5)? {
                println!("  {} {}", kfk_util::stamp(ts, "%m-%d %H:%M"), data.replace('\n', " | "));
            }
            Ok(0)
        }
        "slack" => {
            let url = secret("the Slack webhook (https://hooks.slack.com/services/...; it is not shown): ")?;
            if !dw::webhook_ok(&url) {
                bail!("that is not a Slack webhook: one begins with https://hooks.slack.com/services/ (Slack makes one under Incoming Webhooks)");
            }
            c.v.put(dw::WEBHOOK, &url, dw::WEBHOOK_LABEL)?;
            c.s.set_cfg("notify", "on")?;
            println!("notices are on: the webhook is kept with kfk's tokens, and in no file of kfk");
            let first = "notices are on. diwan says here when the fleet is down, when no account has room for a node, and when a node cannot start.";
            test(c, first).map_err(|e| anyhow!("{e}\nnotices stay on with the webhook as you gave it: kfk notify test tries it again, kfk notify slack takes another one, kfk notify off forgets it"))
        }
        "test" => test(c, "this is a test of the notices."),
        "off" => {
            c.s.set_cfg("notify", "off")?;
            c.v.del(dw::WEBHOOK).map_err(|e| anyhow!("notices are off, but the webhook may still be kept: {e}. kfk notify off tries it again"))?;
            println!("notices are off, and the webhook is forgotten");
            Ok(0)
        }
        _ => bail!("notify: status | slack | test | off"),
    }
}

/// one line to the webhook now, so that its owner sees that it arrives
fn test(c: &Ctx, text: &str) -> Result<i32> {
    let Some(url) = c.v.get(dw::WEBHOOK) else { bail!("no webhook is kept: kfk notify slack") };
    dw::send(&dw::curl_bin(), &url, &format!("kfk: {text}")).map_err(|e| anyhow!("the test line was not sent: {e}"))?;
    println!("a test line was sent");
    Ok(0)
}
