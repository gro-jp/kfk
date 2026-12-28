//! as whom the work of a repository is to be sent to GitHub, and what stays out: the setting `land_as`
use crate::git::{is_name, on_github, sent_to, Git};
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
    /// asked about too. To name a repository by itself lets it go where it is public: `There::open`.)
    fn more_than(&self, other: &LandAs) -> Option<String> {
        self.0.keys().chain(other.0.keys()).find_map(|what| match self.of(what) {
            now @ Sent::As(_) if now != other.of(what) => Some(format!("{what} would be {}", now.words())),
            Sent::As(_) if what.contains('/') && !other.names(what) => Some(format!("{what} would be named by itself, and so go where it is public too")),
            _ => None,
        })
    }
    /// a repository of that owner that is to stay out, and that none of these is
    fn lost<'a>(&'a self, owner: &str, known: &[String]) -> Option<&'a String> {
        let out = self.0.iter().filter(|(_, login)| login.is_none()).map(|(what, _)| what);
        out.filter(|what| what.split_once('/').is_some_and(|(o, _)| o == owner)).find(|what| !known.iter().any(|k| k.eq_ignore_ascii_case(what)))
    }
}

/// The repositories on GitHub that kfk knows, by `owner/name`: those that a ticket names, or that work is on record in.
pub(crate) fn known(s: &Store) -> Result<Vec<String>> {
    let tickets = s.tasks(&TaskFilter { limit: i64::MAX, ..Default::default() })?.into_iter().map(|t| t.repo);
    let dirs: BTreeSet<String> = tickets.chain(s.landings()?.into_iter().map(|l| l.repo)).filter(|dir| !dir.is_empty()).collect();
    let names = dirs.iter().rev().flat_map(|dir| sent_to(dir)).filter_map(|url| on_github(&url));
    // (GitHub does not tell small letters from capital ones; the first directory's spelling stands)
    Ok(names.map(|name| (name.to_lowercase(), name)).collect::<BTreeMap<_, _>>().into_values().collect())
}

/// As whom the work of a repository is sent there, by what the setting says, and by what name; an error says why it is
/// not sent.
pub(crate) fn whom(who: &LandAs, g: &Git, known: &[String]) -> Result<(String, String)> {
    if g.to.len() > 1 {
        bail!("not sent: a push to origin goes to {} repositories", g.to.len());
    }
    let Some(name) = g.to.first().and_then(|url| on_github(url)) else { bail!("not on github.com, so not sent") };
    if !g.from.eq_ignore_ascii_case(&name) {
        bail!("not sent: origin is fetched from {}, and a push goes to {name}", g.from);
    }
    let Sent::As(login) = who.of(&name) else { bail!(who.of(&name).words()) };
    let owner = name.split('/').next().unwrap_or_default().to_lowercase();
    if let Some(lost) = who.lost(&owner, known).filter(|_| !who.names(&name)) {
        bail!("not sent: land_as keeps {lost} out, and no repository here is called that: say what it is called now, or take it out");
    }
    Ok((login.into(), name))
}

/// Set `land_as`, and say what it means for every repository that kfk knows. A name that is none of them is refused: it
/// would keep nothing out. (One that was kept out before may stay so: its repository may not be there at the moment.)
/// So is, in a session, what lets more go than before.
pub fn set_land_as(s: &Store, to: &str, in_session: bool) -> Result<Vec<String>> {
    let new = LandAs::parse(to)?;
    // (what a hand wrote that is not understood lets nothing go)
    let old = LandAs::parse(&s.cfg("land_as")).unwrap_or_default();
    if let Some(more) = new.more_than(&old).filter(|_| in_session) {
        bail!("{more}: as whom work is sent is for its owner to say, in a terminal of their own (what keeps a repository out is taken from anyone)");
    }
    let known = known(s)?;
    let is_known = |what: &str| known.iter().map(|k| k.to_lowercase()).any(|k| k == what || k.split('/').next() == Some(what));
    let stays_out = |what: &String| new.0[what].is_none() && old.0.get(what) == Some(&None);
    if let Some(what) = new.0.keys().find(|what| !is_known(what) && !stays_out(what)) {
        if known.is_empty() {
            bail!("land_as names {what}, and kfk knows no repository on github.com yet: it knows those that a ticket names");
        }
        bail!("land_as names {what}, which is no {} that kfk knows: {}", if what.contains('/') { "repository" } else { "owner of a repository" }, known.join(", "));
    }
    s.set_cfg("land_as", to.trim())?;
    let width = known.iter().map(String::len).max().unwrap_or_default();
    Ok(known.iter().map(|name| format!("  {name:<width$}  {}", new.of(name).words())).collect())
}
