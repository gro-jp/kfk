//! as whom the work of a repository is to be sent to GitHub, and what stays out: the setting `land_as`
use crate::git::{on_github, sent_to, slug};
use anyhow::{bail, Result};
use kfk_store::{Store, TaskFilter};
use std::collections::{BTreeMap, BTreeSet};

const HOW: &str = "it takes owner=login, owner/name=login and owner/name=no, with a space between them";

/// What is said of the repositories of an owner, or of one of them (`owner/name`), in small letters: the login that its
/// work is sent as, or none for what stays out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LandAs(BTreeMap<String, Option<String>>);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sent<'a> {
    As(&'a str),
    Out,
    Unnamed,
}

impl Sent<'_> {
    pub fn words(&self) -> String {
        match self {
            Sent::As(login) => format!("sent as {login}"),
            Sent::Out => "stays out".into(),
            Sent::Unnamed => "not named, so not sent".into(),
        }
    }
}

/// an owner's or a login's name, or that of a repository, as GitHub has them
fn is_name(name: &str, more: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c) || more.contains(c)) && name.chars().any(|c| c != '.')
}

impl LandAs {
    pub fn parse(text: &str) -> Result<LandAs> {
        let mut said = BTreeMap::new();
        for entry in text.split_whitespace() {
            let (what, who) = entry.split_once('=').unwrap_or_default();
            let (owner, name) = what.split_once('/').map_or((what, None), |(owner, name)| (owner, Some(name)));
            if !(is_name(owner, "") && name.is_none_or(|n| is_name(n, ".")) && is_name(who, "")) {
                bail!("land_as: {entry:?} is not understood: {HOW}");
            }
            let login = (!who.eq_ignore_ascii_case("no")).then(|| who.to_string());
            if said.insert(what.to_lowercase(), login).is_some() {
                bail!("land_as names {} twice", what.to_lowercase());
            }
        }
        Ok(LandAs(said))
    }
    /// what it says of `owner/name`; of an owner alone, what holds for those that are not named
    pub fn of(&self, name: &str) -> Sent<'_> {
        let name = name.to_lowercase();
        let owner = name.split('/').next().unwrap_or_default();
        match self.0.get(&name).or_else(|| self.0.get(owner)) {
            Some(Some(login)) => Sent::As(login),
            Some(None) => Sent::Out,
            None => Sent::Unnamed,
        }
    }
    /// whether it names that repository, and not only its owner
    pub(crate) fn names(&self, name: &str) -> bool {
        self.0.contains_key(&name.to_lowercase())
    }
    /// What it lets go that another does not, or as somebody else. (What neither names goes by its owner, which is
    /// asked about too.)
    fn more_than(&self, other: &LandAs) -> Option<String> {
        let more = |what: &&String| matches!(self.of(what), Sent::As(_)) && self.of(what) != other.of(what);
        self.0.keys().chain(other.0.keys()).find(more).map(|what| format!("{what} would be {}", self.of(what).words()))
    }
}

/// the repositories on GitHub that a ticket names, by `owner/name`
fn known(s: &Store) -> Result<Vec<String>> {
    let dirs: BTreeSet<String> = s.tasks(&TaskFilter { limit: i64::MAX, ..Default::default() })?.into_iter().map(|t| t.repo).filter(|dir| !dir.is_empty()).collect();
    let names = dirs.iter().rev().filter_map(|dir| sent_to(dir)).filter(|url| on_github(url)).map(|url| slug(&url));
    // (GitHub does not tell small letters from capital ones; the first directory's spelling stands)
    Ok(names.map(|name| (name.to_lowercase(), name)).collect::<BTreeMap<_, _>>().into_values().collect())
}

/// Set `land_as`, and say what it means for every repository that kfk knows. A name that is none of them is refused: it
/// would keep nothing out. So is, in a session, what lets more go than before.
pub fn set_land_as(s: &Store, to: &str, in_session: bool) -> Result<Vec<String>> {
    let new = LandAs::parse(to)?;
    // (what a hand wrote that is not understood lets nothing go)
    let old = LandAs::parse(&s.cfg("land_as")).unwrap_or_default();
    if let Some(more) = new.more_than(&old).filter(|_| in_session) {
        bail!("{more}: as whom work is sent is for its owner to say, in a terminal of their own (what keeps a repository out is taken from anyone)");
    }
    let known = known(s)?;
    let is_known = |what: &str| known.iter().map(|k| k.to_lowercase()).any(|k| k == what || k.split('/').next() == Some(what));
    if let Some(what) = new.0.keys().find(|what| !is_known(what)) {
        if known.is_empty() {
            bail!("land_as names {what}, and kfk knows no repository on github.com yet: it knows those that a ticket names");
        }
        bail!("land_as names {what}, which is no {} that kfk knows: {}", if what.contains('/') { "repository" } else { "owner of a repository" }, known.join(", "));
    }
    s.set_cfg("land_as", to.trim())?;
    let width = known.iter().map(String::len).max().unwrap_or_default();
    Ok(known.iter().map(|name| format!("  {name:<width$}  {}", new.of(name).words())).collect())
}
