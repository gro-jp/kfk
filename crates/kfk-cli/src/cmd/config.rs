use crate::ctx::Ctx;
use anyhow::{bail, Result};
use kfk_store::{kept::{file_of, kept_at, Moved}, settings::settings_path, DEFAULTS};
use kfk_util::{abs_dir, table, tidy_path};

/// Settings are kept in one file, which names what was set: `settings.json` of the data home, or the file that a
/// link of that name there leads to. This command reads and writes it, and says where it is; the file can be
/// written by hand as well.
pub fn config(c: &Ctx, key: Option<String>, value: Option<String>, unset: bool, move_to: Option<String>) -> Result<i32> {
    let path = settings_path(&c.s.kh);
    if let Some(to) = move_to {
        if key.is_some() || unset {
            bail!("--move-to takes a file and no key: kfk config --move-to <file>");
        }
        if to.trim().is_empty() {
            bail!("no file was named: kfk config --move-to <file>");
        }
        // (kept as a path from the root, as a directory that is named is: a path from here starts where kfk is called)
        let here = std::env::current_dir().ok().map(|p| p.to_string_lossy().into_owned());
        let named_dir = to.ends_with('/');
        let to = tidy_path(&abs_dir(&to, here.as_deref(), &std::env::var("HOME").unwrap_or_default())?);
        // (A directory is not the file. Asked before anything is written: the slash at the end of a name is gone
        // once the path is tidied, and a file of the directory's name would be made where there is no such directory.)
        if named_dir || std::path::Path::new(&to).is_dir() {
            bail!("{to} names a directory: name the file, as in {}/settings.json", to.trim_end_matches('/'));
        }
        println!("settings file: {}", match c.s.keep_settings_at(&to)? {
            Moved::Moved => format!("{to} (moved there; {path} is a link to it)"),
            Moved::Taken => format!("{to} (it was there already, and is what this data home goes by now; {path} is a link to it)"),
            Moved::There => format!("{} (it is kept there already)", file_of(&c.s.kh)),
            // (nothing that was asked for was done: an error, so that what follows `&&` does not take the file to be there)
            Moved::Elsewhere(at) => bail!("the settings file is not moved: {path} is a link to {at}, and kfk leaves a link that is there as it is (it cannot tell who made it). To move the file all the same, bring it home first: kfk config --move-to {path}"),
            Moved::Home(was) => format!("{path} (in the data home again; {was} is left as it is, and no longer read)"),
        });
        return Ok(0);
    }
    match (key, value, unset) {
        (None, _, false) => {
            // (A default that is no text at all is said in words: `(default )` reads as if something were missing.
            // A key that the file names at its default is said too: a later kfk with another default does not move it.)
            let note = |k: &str, v: &str, d: &str| match (v == d, d.is_empty()) {
                (true, _) if c.s.is_set(k) => "(set; the default too)".to_string(),
                (true, _) => String::new(),
                (false, true) => "(empty by default)".to_string(),
                (false, false) => format!("(default {d})"),
            };
            let rows: Vec<Vec<String>> = DEFAULTS.iter().map(|(k, d)| { let v = c.s.cfg(k); let note = note(k, &v, d); vec![k.to_string(), v, note] }).collect();
            println!("{}", table(&["key", "value", ""], &rows));
            let at = kept_at(&c.s.kh).map_or(path.clone(), |at| format!("{at}, through the link {path}"));
            println!("\nsettings file: {at} (it names what was set; everything else is at its default)");
        }
        (Some(k), None, false) => {
            // a key that is no setting has no value to show: it is refused as it is when it is set or unset
            kfk_store::settings::default_of(&k)?;
            println!("{}", c.s.cfg(&k));
        }
        (Some(k), Some(mut v), false) => {
            // Nodes are started in this directory wherever kfk is called from: it is kept as a path from the root.
            // (Where kfk is called in a directory that is gone, a path from there is refused, and a full one is not.)
            // (blanks name no directory: read as one, they would be the directory kfk is called in)
            if k == "project_dir" && v.trim().is_empty() {
                v.clear();
            }
            let dir = k == "project_dir" && !v.is_empty();
            if dir {
                let here = std::env::current_dir().ok().map(|p| p.to_string_lossy().into_owned());
                v = tidy_path(&abs_dir(&v, here.as_deref(), &std::env::var("HOME").unwrap_or_default())?);
            }
            // (what is kept out by a name that is none is not kept out: this one is asked about first)
            let means = if k == "land_as" { kfk_land::set_land_as(&c.s, &v, crate::cmd::key::in_a_session())? } else { c.s.set_cfg(&k, &v)?; vec![] };
            println!("{k} = {}", c.s.cfg(&k));
            means.iter().for_each(|l| println!("{l}"));
            // it is kept all the same (the owner may make it afterwards), and not without a word: `kfk up` asks then
            if dir && !std::path::Path::new(&v).is_dir() {
                println!("kfk: note - {v} is not a directory now; kfk up will ask where to start until it is");
            }
        }
        (Some(k), None, true) => {
            c.s.unset_cfg(&k)?;
            let v = c.s.cfg(&k);
            println!("{k} {} (the default)", if v.is_empty() { "is empty".to_string() } else { format!("= {v}") });
        }
        _ => bail!("--unset takes a key and no value: kfk config <key> --unset"),
    }
    Ok(0)
}
