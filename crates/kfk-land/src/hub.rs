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

    /// how it went, what it printed, and the last line of what it said beside it
    fn gh(&self, token: Option<&str>, args: &[&str]) -> Result<(bool, String, String)> {
        let mut c = Command::new(&self.bin);
        c.args(args).env_clear().envs(KEPT.iter().filter_map(|k| Some((k, std::env::var_os(k)?)))).stderr(Stdio::piped());
        c.envs([("GH_PROMPT_DISABLED", "1"), ("GH_NO_UPDATE_NOTIFIER", "1"), ("NO_COLOR", "1")]).envs(token.map(|t| ("GH_TOKEN", t)));
        let ended = heard(&mut c, self.limit).map_err(|e| anyhow!("{} cannot be run, and kfk asks through it (https://cli.github.com): {e}", self.bin))?;
        let said = ended.map_err(|mut slow| kill_group(&mut slow, 1));
        let Ok(h) = said else { bail!("gh did not answer in time") };
        let (out, err) = (String::from_utf8_lossy(&h.out).trim().to_string(), String::from_utf8_lossy(&h.err).trim().to_string());
        Ok((h.status.success(), out, err.lines().last().unwrap_or("it said nothing").to_string()))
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
        let said = self.gh(Some(token), &["api", "--hostname", "github.com", "--method", "GET", at]);
        // (without an answer of GitHub's own there will be none to the next question either)
        let stop = |why: String| { self.down.replace(Some(why.clone())); anyhow!(why) };
        let (ok, out, err) = said.map_err(|e| stop(e.to_string()))?;
        let err = err.replace(token, "<token>");
        match (ok, err.rsplit_once("(HTTP ")) {
            (true, _) => serde_json::from_str(&out).map(Some).map_err(|_| anyhow!("gh answered with something that is not JSON")),
            (false, Some((_, code))) if code.starts_with("404") => Ok(None),
            (false, Some(_)) => Err(anyhow!(err)),
            (false, None) => Err(stop(err)),
        }
    }
}

/// a branch's name as a part of an address
pub fn in_an_address(name: &str) -> String {
    name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
