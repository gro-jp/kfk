//! where the fleet starts: the directory that is named, the default that is saved, or the one the owner is asked for
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_util::{abs_dir, can_be_made, dir_answer, dir_offers, tidy_path, DirAnswer, DirOffer};
use std::io::{BufRead, Write};

/// how many answers the question of `kfk up` takes before it gives up
const ANSWERS: usize = 5;

/// what is typed at a question; `None` when there is nothing to read from (a pipe that has ended, /dev/null)
fn answer(question: &str) -> Result<Option<String>> {
    print!("{question}");
    std::io::stdout().flush()?;
    let mut a = String::new();
    Ok((std::io::stdin().lock().read_line(&mut a)? > 0).then_some(a))
}

/// The directory the fleet starts in: the one that is named (`--dir`: a path from the root, `~/...`, or one from
/// here such as `.`), else the default that is saved in the settings. It must be a directory. Where there is none
/// to take (nothing is saved yet, or what was named or saved is not there), the owner is asked, and never
/// answered for: a fleet that starts somewhere else than was meant works in the wrong repository. What is offered
/// depends on what there is (`kfk_util::dir_offers`); a path can always be typed instead, and is looked at the
/// same way. With nothing to read an answer from, that is an error that says what to do.
///
/// kfk may be called in a directory that has been removed since (`mkdir d && cd d && rmdir ../d`). Nothing is
/// taken from it then: it is not offered, and a path that counts from it is refused (`kfk_util::abs_dir`), with
/// `--dir` as an error and at the question with the question again. Read from the root instead, `--dir .` would
/// start the fleet in `/` and save that.
pub fn start_dir(c: &Ctx, named: Option<String>) -> Result<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let here = std::env::current_dir().ok().map(|p| p.to_string_lossy().into_owned());
    let full = |named: &str| abs_dir(named, here.as_deref(), &home);
    // (a default that a hand wrote into the file as a path from here cannot be told without a here: it is none
    // to offer, and an error only where it is the one to start in)
    let set = Some(c.s.cfg("project_dir")).filter(|d| !d.trim().is_empty());
    let saved = set.as_deref().and_then(|d| full(d).ok());
    // what is asked for, and whether it is the saved default that is asked for
    let (mut wanted, mut is_default) = match (named, set.as_deref()) {
        (Some(n), _) => (Some(full(&n)?), false),
        (None, Some(d)) => (Some(full(d).map_err(|e| anyhow!("the default directory (kfk config project_dir): {e}"))?), true),
        (None, None) => (None, true),
    };
    let mut left = ANSWERS;
    loop {
        // the directory that is asked for and cannot be used: its path, and whether something else is there
        let mut not_there = None;
        if let Some(w) = &wanted {
            match std::fs::canonicalize(w) {
                Ok(p) if p.is_dir() => return Ok(p.to_string_lossy().into_owned()),
                Ok(p) => not_there = Some((p.to_string_lossy().into_owned(), true)),
                // (asked of the path as it is written out: with a `/` at its end, a link that leads nowhere would
                // be said not to be there)
                Err(_) => not_there = Some((tidy_path(w), std::fs::symlink_metadata(tidy_path(w)).is_ok())),
            }
        }
        match &not_there {
            None => println!("kfk: no directory to start in is set yet. cos and the orchestrators work in it, and new tasks take it as their repository."),
            Some((p, other)) => println!("kfk: {}{p} is not {}.", if is_default { "the default directory " } else { "" }, if *other { "a directory" } else if is_default { "there any more" } else { "there" }),
        }
        let default = saved.as_deref().filter(|d| std::path::Path::new(d).is_dir() && not_there.as_ref().map(|n| n.0.as_str()) != Some(*d));
        // (here is where the default leads also when the default is a link to it, or another spelling of it: the
        // system names here by its real path. It is offered once then, as the default.)
        let real = |p: &str| std::fs::canonicalize(p).ok();
        let here_is_default = default.is_some_and(|d| real(d).is_some() && real(d) == here.as_deref().and_then(real));
        let here_offer = if here_is_default { default } else { here.as_deref() };
        let offers = dir_offers(not_there.as_ref().map(|n| (n.0.as_str(), n.1 || !can_be_made(&n.0, &|p| std::fs::symlink_metadata(p).ok().map(|_| std::path::Path::new(p).is_dir())))), default, here_offer);
        for (n, (offer, path)) in offers.iter().enumerate() {
            println!("  {}  {}", n + 1, match offer {
                DirOffer::Default => format!("start in the default{}: {path}", if here_is_default { ", which is here" } else { "" }),
                DirOffer::Here => format!("start here: {path}"),
                DirOffer::Create => format!("make {path} and start there"),
            });
        }
        loop {
            // (input that never names a directory, `yes | kfk up` for one, would be asked for ever)
            if left == 0 {
                bail!("no directory was named in {ANSWERS} answers. Say where to start: kfk up --dir <path>");
            }
            left -= 1;
            let Some(a) = answer(if offers.is_empty() { "the path of a directory: " } else { "a number, or the path of another directory: " })? else {
                println!();
                bail!("no answer: there is nothing to read one from. Say where to start: kfk up --dir <path>");
            };
            match dir_answer(&a, offers.len()) {
                DirAnswer::Offer(n) => {
                    let (offer, path) = &offers[n];
                    if *offer == DirOffer::Create {
                        std::fs::create_dir_all(path).map_err(|e| anyhow!("{path} could not be made: {e}"))?;
                    }
                    return Ok(std::fs::canonicalize(path)?.to_string_lossy().into_owned());
                }
                DirAnswer::Path(p) => match full(&p) {
                    Ok(w) => {
                        (wanted, is_default) = (Some(w), false);
                        break;
                    }
                    // a path from the directory kfk was called in, which is gone: said, and asked again
                    Err(e) => println!("kfk: {e}"),
                },
                DirAnswer::NoSuch(n) => println!("kfk: there is no {n} to choose"),
                DirAnswer::Nothing => {}
            }
        }
    }
}
