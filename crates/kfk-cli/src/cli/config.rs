//! the settings: kfk config
use clap::Args;

const EX_CONFIG: &str = "\
Examples:
  kfk config                  # every key and its value
  kfk config max_agents       # one value
  kfk config max_agents 4     # set it
  kfk config max_agents -u    # at its default again
  kfk config agent_flags -- \"--permission-mode acceptEdits\"";

/// show or set configuration
///
/// Without a key: every key with its value, the default where the value is
/// another, and last the path of the settings file. Settings are kept in the
/// file settings.json of the data home, which names what was set; everything
/// else is at its default. The file may be written by hand as well: a change
/// made either way reaches the kfk processes that are running (web_addr after
/// kfk web stop and kfk web start; tmux_session is changed while the fleet is
/// down). A file that kfk cannot read stops every kfk that starts, with the
/// reason; one that is running goes on with the settings it read last.
///
/// The data home is $KFK_HOME; without it the directory named in the file
/// $XDG_CONFIG_HOME/kfk/home (~/.config/kfk/home where that is not set);
/// without that ~/.kfk. kfk status prints it.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_CONFIG, verbatim_doc_comment)]
pub struct ConfigArgs {
    /// the setting, as kfk config lists them; alone: its value
    ///
    /// A key that is no setting is refused, also when it is only read
    /// (exit status 1); for a name that a setting had before, kfk says
    /// the name it has now.
    #[arg(verbatim_doc_comment)]
    pub key: Option<String>,
    /// its new value: a number, on or off, or text, as that key takes
    ///
    /// What a key takes is told from its default, and a value that does
    /// not fit is refused. A number has one spelling, which kfk says
    /// back: 1e3 is 1000, 92.50 is 92.5. A value that begins with a dash
    /// is given after --. The directory of project_dir is kept as a full
    /// path (one from here is refused where the current directory cannot
    /// be told), also when it is no directory, with a note: kfk up asks
    /// where to start until it is one.
    #[arg(verbatim_doc_comment)]
    pub value: Option<String>,
    /// take the key out of the settings file: it is at its default again
    ///
    /// It takes a key and no value. kfk then says what the key is:
    /// <key> = <value> (the default), or <key> is empty (the default).
    #[arg(short, long, verbatim_doc_comment)] pub unset: bool,
}
