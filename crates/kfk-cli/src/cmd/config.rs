use crate::ctx::Ctx;
use anyhow::{bail, Result};
use kfk_store::{settings::settings_path, DEFAULTS};
use kfk_util::{abs_dir, table, tidy_path};

/// Settings are kept in the file `settings.json` of the data home, which names what was set; this command reads
/// and writes it, and the file can be written by hand as well.
pub fn config(c: &Ctx, key: Option<String>, value: Option<String>, unset: bool) -> Result<i32> {
    match (key, value, unset) {
        (None, _, false) => {
            // (a default that is no text at all is said in words: `(default )` reads as if something were missing)
            let rows: Vec<Vec<String>> = DEFAULTS.iter().map(|(k, d)| { let v = c.s.cfg(k); let note = if v == *d { String::new() } else if d.is_empty() { "(empty by default)".to_string() } else { format!("(default {d})") }; vec![k.to_string(), v, note] }).collect();
            println!("{}", table(&["key", "value", ""], &rows));
            println!("\nsettings file: {} (it names what was set; everything else is at its default)", settings_path(&c.s.kh));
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
            c.s.set_cfg(&k, &v)?;
            println!("{k} = {}", c.s.cfg(&k));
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
