//! kfk land: which finished work is ready to go to the main branch
use crate::cli::land::LandArgs;
use crate::ctx::Ctx;
use anyhow::{bail, Result};

pub fn land(c: &Ctx, a: LandArgs) -> Result<i32> {
    let only = a.id.map(|id| c.s.find(&id)).transpose()?;
    if let Some(t) = only.as_ref().filter(|t| t.kind != "milestone") {
        bail!("{} is a {}: work lands by the milestone (kfk land lists them)", t.label, t.kind_name());
    }
    let all = kfk_land::list(&c.s, only.as_ref(), a.all, &kfk_util::alive_as)?;
    if a.json {
        println!("{}", serde_json::to_string_pretty(&all)?);
    } else {
        all.lines(kfk_util::now()).iter().for_each(|l| println!("{l}"));
    }
    Ok(0)
}
