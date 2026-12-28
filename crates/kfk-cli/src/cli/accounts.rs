//! the account pool: kfk auth, kfk check, kfk off, kfk on, kfk label, kfk rm (kfk accounts takes nothing, and is
//! said in the list itself)
use clap::Args;

const EX_AUTH: &str = "\
Examples:
  kfk auth                       # a browser sign-in, into the next free slot
  kfk auth 2                     # sign in again, or replace, what slot 2 holds
  kfk auth -l you@example.com    # the label is given: kfk does not ask
  kfk auth 3 -p                  # into slot 3, a token from standard input
  kfk auth -K                    # an API key, billed by use; kfk asks for it";

/// sign in an account and store its token
///
/// In the next free slot, or in the slot named, replacing what is there:
/// that is how an account is signed in again, or another put in its place.
/// A browser sign-in follows (claude setup-token). kfk reads the token back,
/// verifies it with one small call, asks for the account's label and keeps
/// the token in the Keychain.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_AUTH, verbatim_doc_comment)]
pub struct AuthArgs {
    /// one slot, a list (3,12) or a range (10-20); none: the next free slot
    ///
    /// Slots are numbered from 0 to 99. The next free one is the lowest
    /// that holds no account and no token. Every slot that is named gets
    /// the account, whatever it holds; only an API key is not written over.
    /// With --api-key: one slot, that is empty or holds an API key, which
    /// the new one then replaces.
    #[arg(verbatim_doc_comment)]
    pub slots: Option<String>,
    /// take a token from standard input; no browser sign-in
    ///
    /// For a token that `claude setup-token` has given already: kfk asks
    /// for it and reads one line.
    #[arg(short, long, verbatim_doc_comment)] pub paste: bool,
    /// take the token from the transcript of a sign-in
    ///
    /// kfk keeps the transcript of a sign-in whose token it did not
    /// store, and names it then, with the command that takes it up
    /// again. Not looked at with --paste.
    #[arg(short, long, value_name = "FILE", verbatim_doc_comment)] pub from_log: Option<String>,
    /// the account's label, its email; without it kfk asks
    ///
    /// A word of letters, digits and . _ % + @ -. For a slot that is
    /// named and holds an account, the label it has is on offer when
    /// kfk asks, and Enter keeps it.
    #[arg(short, long, value_name = "EMAIL", verbatim_doc_comment)] pub label: Option<String>,
    /// take an API key of the Claude Console, billed by use
    ///
    /// kfk asks for the key and does not show it (or reads one line of
    /// standard input), tries it with one small call, and keeps it in the
    /// Keychain, for one slot. It is off until kfk on turns it on. For its
    /// owner alone: refused in a node, an agent or a Claude Code session.
    /// Without --label a slot keeps the label it has; a new one is `api-key`.
    #[arg(short = 'K', long, conflicts_with_all = ["paste", "from_log"], verbatim_doc_comment)] pub api_key: bool,
}

/// one small call per slot: does its token still work
///
/// Says ok, REJECTED or `call failed` for each, and takes in what the answer
/// says of the usage windows; or `not asked`, where the slot holds no token or
/// the token store cannot be read. Exit status 1 when one of them is not ok.
/// An API key is asked only where its slot is the one that is named, without
/// --model, and by its owner: each call on it is paid for. In a list, a range
/// or the pool it is left out, which is not ok only where its slot is named.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct CheckArgs {
    /// a slot, a list (3,12) or a range (10-20); none, or all: the pool
    ///
    /// With none in it, or none but accounts on an API key: the saved login.
    pub slots: Option<String>,
    /// ask on this model, as kfk asks before it places a node
    ///
    /// The small call is made on the model (haiku, sonnet, opus, fable,
    /// or a full model id), and its answer is kept for the model's
    /// family. For each slot: ok and its windows for the model, full for
    /// the family and until when, REJECTED, call failed and why, or not
    /// asked and why (the slot holds no token, the token store cannot be
    /// read, or the 60 seconds for all the questions were over before
    /// its turn). A request on fable reports a window of fable's own,
    /// which the call without --model (on haiku) does not. Not ok, full
    /// and not asked included, gives exit status 1.
    #[arg(short, long, verbatim_doc_comment)] pub model: Option<String>,
}

/// never choose this account for a new agent or seat
///
/// A node that runs on it stays there until its next start. kfk on <slot>
/// puts the account back. With every account off, new agents and nodes run
/// on the login that Claude Code itself has saved.
///
/// An account on an API key: no agent is started on it from now on. Those at
/// work there go on to their end, and are paid for.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct OffArgs {
    /// the slot of the account: its number in the pool (kfk accounts)
    pub slot: i64,
}

/// choose this account again for new agents and seats
///
/// For an account that kfk off took out of the choice, and for one on an API
/// key, which is off until you turn it on with an amount:
///
///   kfk on 3 --usd 20
///
/// Agents then run on the key of slot 3 when no subscription that is on has
/// room, or can be used (its sign-in is refused, or it holds no token), and you
/// pay for what they use. kfk goes by Claude Code's own estimate: it ends one
/// agent at key_run_usd dollars, sets as much aside for each that is at work,
/// and turns the key off once the amount is used. The last step of an agent can
/// go past that, and an estimate is no bill: the spend limit that you set in
/// the Claude Console is the one that holds. No node runs on a key. The key is
/// asked one small question first, which is paid for too. Given again, the
/// amount begins anew. Only for you, in a terminal of your own: a node, an
/// agent or a session of Claude Code is refused.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct OnArgs {
    /// the slot of the account: its number in the pool (kfk accounts)
    pub slot: i64,
    /// an API key only: how many US dollars agents may spend
    #[arg(short, long, value_name = "DOLLARS")] pub usd: Option<f64>,
}

/// give the account in a slot another label (its email)
///
/// For a label that was mistyped at the sign-in: no new sign-in is needed.
/// Its token and what is known of its usage stay. A node that runs on the
/// account has the new label from its next start.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct LabelArgs {
    /// the slot of the account
    pub slot: i64,
    /// its label from now on: the email of the account
    ///
    /// Or any word of letters, digits and . _ % + @ -
    #[arg(value_name = "EMAIL")]
    pub label: String,
}

/// remove an account from the pool
///
/// Its token is deleted from the Keychain; the token itself stays valid
/// until it expires, and an API key until it is revoked in the Claude
/// Console. Seats on the account are pinned no longer, and are
/// moved to the account that suits them best among the others, after the
/// accounts are asked about their models (to the saved login when no other
/// account is on); a node that is running is restarted there with its
/// session kept. When no other account will do, the account is removed all
/// the same and the command ends with an error: its seats get an account at
/// their next start.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct RmArgs {
    /// the slot of the account: its number in the pool (kfk accounts)
    pub slot: i64,
    /// do not ask; without it kfk waits for the word yes
    #[arg(short, long)] pub yes: bool,
}
