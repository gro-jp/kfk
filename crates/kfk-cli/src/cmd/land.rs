//! kfk land: which finished work is ready to go to the main branch
use crate::cli::land::LandArgs;
use crate::ctx::Ctx;
use anyhow::{bail, Result};

pub fn land(c: &Ctx, a: LandArgs) -> Result<i32> {
    let only = a.id.map(|id| c.s.find(&id)).transpose()?;
    if let Some(t) = only.as_ref().filter(|t| t.kind != "milestone") {
        bail!("{} is a {}: work lands by the milestone (kfk land lists them)", t.label, t.kind_name());
    }
    if a.github && c.s.cfg("land_as").trim().is_empty() {
        bail!("GitHub is asked as a login that you name, by the owner of the repositories: kfk config land_as '<owner>=<login>'");
    }
    // (a test names another gh with KFK_GH)
    let hub = kfk_land::Hub::new(&std::env::var("KFK_GH").ok().filter(|x| !x.is_empty()).unwrap_or_else(|| "gh".into()));
    let all = kfk_land::list(&c.s, only.as_ref(), a.all, a.github.then_some(&hub), &kfk_util::alive_as)?;
    if a.json {
        println!("{}", serde_json::to_string_pretty(&all)?);
    } else {
        all.lines(kfk_util::now()).iter().for_each(|l| println!("{l}"));
    }
    Ok(0)
}
