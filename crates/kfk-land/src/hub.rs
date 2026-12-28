//! GitHub, asked through `gh` as a login that is named: never as the one that `gh` is switched to, and only with
//! questions (GET). A token goes from `gh` to `gh` in the environment of the one process that asks, and nowhere else.
use anyhow::{anyhow, bail, Result};
use kfk_engine::kill_group;
use kfk_util::heard;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::time::Duration;

/// `gh` asks nothing of a person, says nothing of itself, and reports to nobody how it is used.
const ALONE: [(&str, &str); 4] = [("GH_PROMPT_DISABLED", "1"), ("GH_NO_UPDATE_NOTIFIER", "1"), ("GH_TELEMETRY", "false"), ("NO_COLOR", "1")];
/// All that `gh` is given of the environment: where it keeps its logins, and how the network is reached from here. (A
/// token that is there is somebody's, and most likely not that of the login that is meant.)
const KEPT: [&str; 17] = [
    "PATH", "HOME", "USER", "LOGNAME", "TMPDIR", "XDG_CONFIG_HOME", "GH_CONFIG_DIR", "SSL_CERT_FILE", "SSL_CERT_DIR", "HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "NO_PROXY", "https_proxy", "http_proxy",
    "all_proxy", "no_proxy",
];

pub struct Hub {
    bin: String,
    limit: Duration,
    /// the token of each login that was asked for, or why there is none
    tokens: RefCell<HashMap<String, Result<String, String>>>,
    /// why nothing more is asked: no answer came at all
    down: RefCell<Option<String>>,
}

impl Hub {
    pub fn new(bin: &str) -> Hub {
        Hub { bin: bin.into(), limit: Duration::from_secs(20), tokens: Default::default(), down: Default::default() }
    }
    /// each question for so long at the longest
    pub fn within(mut self, limit: Duration) -> Hub {
        self.limit = limit;
        self
    }

    /// No answer came, so none will come to the next question either: nothing more is asked.
    fn stop(&self, why: String) -> anyhow::Error {
        self.down.replace(Some(why.clone()));
        anyhow!(why)
    }

    /// How it went, what it printed, and what it said beside it. (Not in the directory that kfk is called in: `gh` would
    /// take what it is asked to be about the repository there.)
    fn gh(&self, token: Option<&str>, args: &[&str]) -> Result<(bool, String, String)> {
        let mut c = Command::new(&self.bin);
        c.args(args).env_clear().envs(KEPT.iter().filter_map(|k| Some((k, std::env::var_os(k)?)))).stderr(Stdio::piped());
        c.current_dir("/").envs(ALONE).envs(token.map(|t| ("GH_TOKEN", t)));
        let ended = heard(&mut c, self.limit).map_err(|e| self.stop(format!("{} cannot be run, and kfk asks through it (https://cli.github.com): {e}", self.bin)))?;
        let said = ended.map_err(|mut slow| kill_group(&mut slow, 1));
        let Ok(h) = said else { return Err(self.stop("gh did not answer in time".into())) };
        let text = |said: &[u8]| String::from_utf8_lossy(said).trim().to_string();
        Ok((h.status.success(), text(&h.out), text(&h.err)))
    }

    /// The token of a login. That it is one of that login is asked once.
    fn token(&self, login: &str) -> Result<String> {
        if let Some(known) = self.tokens.borrow().get(login) {
            return known.clone().map_err(|e| anyhow!(e));
        }
        let token = self.find_token(login);
        self.tokens.borrow_mut().insert(login.into(), token.as_ref().map(String::clone).map_err(|e| e.to_string()));
        token
    }
    fn find_token(&self, login: &str) -> Result<String> {
        let (ok, token, _) = self.gh(None, &["auth", "token", "--user", login, "--hostname", "github.com"])?;
        if !ok || token.is_empty() {
            bail!("gh knows no login {login} on this machine (gh auth login)");
        }
        let user = self.ask(&token, "user")?.unwrap_or_default();
        let of = user["login"].as_str().unwrap_or("nobody it names");
        if !of.eq_ignore_ascii_case(login) {
            bail!("what gh keeps for {login} is a token of {of}");
        }
        Ok(token)
    }

    /// What is at a path of GitHub's API, as that login; none where there is nothing that it can see.
    pub(crate) fn get(&self, login: &str, at: &str) -> Result<Option<Value>> {
        if let Some(why) = self.down.borrow().as_ref() {
            bail!("{why}");
        }
        self.ask(&self.token(login)?, at)
    }
    fn ask(&self, token: &str, at: &str) -> Result<Option<Value>> {
        let (ok, out, err) = self.gh(Some(token), &["api", "--hostname", "github.com", "--method", "GET", at])?;
        let err = err.replace(token, "<token>").split_whitespace().collect::<Vec<_>>().join(" ");
        match (ok, err.rsplit_once("(HTTP ")) {
            (true, _) => serde_json::from_str(&out).map(Some).map_err(|_| anyhow!("gh answered with something that is not JSON")),
            (false, Some((_, code))) if code.starts_with("404") => Ok(None),
            (false, Some(_)) => Err(anyhow!(err)),
            // (not an answer of GitHub's)
            (false, None) => Err(self.stop(if err.is_empty() { "gh failed and said nothing".into() } else { err })),
        }
    }
}

/// A branch's name as a part of an address. (Nor does it leave anything that `gh` puts something else for: `{owner}`.)
pub fn in_an_address(name: &str) -> String {
    name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
