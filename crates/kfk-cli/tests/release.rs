//! the release steps a machine does (`tests/release.sh`): the next version in sequence, what the changes since the
//! last one say, and stamping the version into the tree
use std::process::Command;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/release.sh");
const LOG: &str = "# Changelog\n\nVersions. Newest first.\n\n## v0.0.1 (2026-11-24)\n\nThe first release.\n";

/// (exit status, standard output without its last newline, standard error)
fn run(script: &str, args: &[&str]) -> (i32, String, String) {
    let o = Command::new("bash").arg(script).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).trim_end().to_string(), String::from_utf8_lossy(&o.stderr).to_string())
}

#[test]
fn versions_count_up_in_sequence_and_roll_over_at_99() {
    for (now, next) in [("v0.0.1", "v0.0.2"), ("v0.0.9", "v0.0.10"), ("v0.0.98", "v0.0.99"), ("v0.0.99", "v0.1.0"), ("v0.1.0", "v0.1.1"), ("v0.99.99", "v1.0.0"), ("v9.99.99", "v10.0.0"), ("v0.08.09", "v0.8.10"), ("v0.0.0", "v0.0.1")] {
        assert_eq!(run(SCRIPT, &["next", now]), (0, next.to_string(), String::new()), "{now}");
    }
    assert_eq!(run(SCRIPT, &["next", "v99.99.99"]).0, 1);
    for bad in ["", "0.0.1", "v1.2", "v1.2.3.4", "v0.0.100", "v0.0.x", "v-1.0.0", "latest"] {
        let (rc, out, err) = run(SCRIPT, &["next", bad]);
        assert!(rc == 2 && out.is_empty() && err.contains("is not a version"), "{bad:?}: {rc} {out} {err}");
    }
    for wrong in [vec![], vec!["publish"], vec!["said"], vec!["notes"], vec!["notes", "latest"]] {
        assert_eq!(run(SCRIPT, &wrong).0, 2, "{wrong:?}");
    }
}

/// a copy of the script in a throwaway tree with a manifest and a changelog of its own
fn tree(name: &str, changelog: &str) -> (String, String) {
    let d = std::env::temp_dir().join(format!("kfk-release-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("tests")).unwrap();
    std::fs::create_dir_all(d.join("changes")).unwrap();
    std::fs::copy(SCRIPT, d.join("tests/release.sh")).unwrap();
    std::fs::write(d.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"0.0.1\"\nedition = \"2021\"\n\n[profile.release]\nopt-level = 2\n").unwrap();
    std::fs::write(d.join("CHANGELOG.md"), changelog).unwrap();
    (d.to_str().unwrap().to_string(), d.join("tests/release.sh").to_str().unwrap().to_string())
}

#[test]
fn stamping_writes_the_version_and_gathers_what_the_changes_say_into_its_section() {
    let (d, script) = tree("stamp", LOG);
    let read = |f: &str| std::fs::read_to_string(format!("{d}/{f}")).unwrap();
    let write = |f: &str, text: &str| std::fs::write(format!("{d}/{f}"), text).unwrap();
    let there = |f: &str| std::path::Path::new(&format!("{d}/{f}")).exists();
    // two pull requests wrote up what they change, each in a file of its own
    write("changes/b-second.md", "- Another.\n");
    write("changes/a-first.md", "\n- **One thing.** It does this\n  over two lines.\n\n");
    write("changes/README.md", "how to write one\n");
    let two = "- **One thing.** It does this\n  over two lines.\n- Another.";
    let (rc, notes, err) = run(&script, &["stamp", "v0.0.2", "2026-12-01", "- not used: something was written up"]);
    assert_eq!((rc, notes.as_str(), err.as_str()), (0, two, ""));
    assert!(read("Cargo.toml").contains("[workspace.package]\nversion = \"0.0.2\"\nedition = \"2021\"") && read("Cargo.toml").contains("opt-level = 2"));
    assert_eq!(read("CHANGELOG.md"), format!("# Changelog\n\nVersions. Newest first.\n\n## v0.0.2 (2026-12-01)\n\n{two}\n\n## v0.0.1 (2026-11-24)\n\nThe first release.\n"));
    // what was gathered is used up; the note on how to write one stays
    assert!(!there("changes/a-first.md") && !there("changes/b-second.md") && there("changes/README.md"));
    // the next release found nothing written up: its section is the lines it was given
    let (rc, notes, _) = run(&script, &["stamp", "v0.0.3", "2026-12-02", "- Fix the footer (#12)\n- Mend the header\n"]);
    assert_eq!((rc, notes.as_str()), (0, "- Fix the footer (#12)\n- Mend the header"));
    assert!(read("CHANGELOG.md").starts_with("# Changelog\n\nVersions. Newest first.\n\n## v0.0.3 (2026-12-02)\n\n- Fix the footer (#12)\n- Mend the header\n\n## v0.0.2 (2026-12-01)\n\n- **One thing.**"));
    assert!(read("Cargo.toml").contains("version = \"0.0.3\""));
    // and one with nothing at all to say still has an entry
    assert_eq!(run(&script, &["stamp", "v0.0.4", "2026-12-03"]).1, "- Maintenance.");
    // the notes of a version can be read back, which is how a release that was tagged but not published is published
    assert_eq!(run(&script, &["notes", "v0.0.2"]), (0, two.to_string(), String::new()));
    assert_eq!(run(&script, &["notes", "v0.0.1"]).1, "The first release.");
    let (rc, out, err) = run(&script, &["notes", "v0.0.9"]);
    assert!(rc == 1 && out.is_empty() && err.contains("has no v0.0.9"), "{rc} {out} {err}");
    // a version is stamped once; a wrong call or a manifest without a version changes nothing and uses nothing up
    write("changes/later.md", "- Later.\n");
    let before = (read("Cargo.toml"), read("CHANGELOG.md"));
    assert!(run(&script, &["stamp", "v0.0.3", "2026-12-09"]).2.contains("already has v0.0.3"));
    for bad in [vec!["stamp"], vec!["stamp", "0.0.5", "2026-12-03"], vec!["stamp", "v0.0.5", "tomorrow"]] {
        assert_eq!(run(&script, &bad).0, 2, "{bad:?}");
    }
    assert_eq!(before, (read("Cargo.toml"), read("CHANGELOG.md")));
    write("Cargo.toml", "[workspace]\n");
    assert!(run(&script, &["stamp", "v0.0.5", "2026-12-04"]).2.contains("no version under [workspace.package]"));
    assert!(read("CHANGELOG.md") == before.1 && there("changes/later.md"));
    // a changelog with no section yet gets its first one at the end
    let (d, script) = tree("first", "# Changelog\n\nNewest first.\n");
    assert_eq!(run(&script, &["stamp", "v0.0.1", "2026-12-05", "- The first release"]).1, "- The first release");
    assert_eq!(std::fs::read_to_string(format!("{d}/CHANGELOG.md")).unwrap(), "# Changelog\n\nNewest first.\n\n## v0.0.1 (2026-12-05)\n\n- The first release\n");
}

fn git(d: &str, args: &[&str]) {
    let o = Command::new("git").current_dir(d).args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn what_the_changes_say_is_one_line_each_and_a_pull_request_goes_by_its_title() {
    let (d, script) = tree("said", LOG);
    git(&d, &["init", "-q"]);
    let commit = |message: &str| git(&d, &["commit", "-q", "--allow-empty", "-m", message]);
    commit("The first release");
    git(&d, &["tag", "v0.0.1"]);
    commit("Fix the footer\n\nwith a body\nthat is not shown");
    commit("Merge pull request #12 from someone/views\n\nGive each view a page\n\nand more that is not shown");
    commit("Release v0.0.2");
    // a real merge: the pull request is listed, the commits it brought in are not
    git(&d, &["checkout", "-q", "-b", "side"]);
    commit("work on the side");
    git(&d, &["checkout", "-q", "-"]);
    git(&d, &["merge", "-q", "--no-ff", "-m", "Merge pull request #13 from someone/side\n\nPause from the page", "side"]);
    commit("Merge pull request #14 from someone/untitled");
    commit("Release vendored copies of the fonts");
    // a message that tries to write a heading into the changelog stays one line
    commit("Fix\r## v0.0.9 (2026-01-01)\r\r- planted");
    let (rc, out, err) = run(&script, &["said", "v0.0.1..HEAD"]);
    assert_eq!((rc, err.as_str()), (0, ""));
    assert_eq!(out, "- Fix the footer\n- Give each view a page (#12)\n- Pause from the page (#13)\n- Merge pull request #14 from someone/untitled\n- Release vendored copies of the fonts\n- Fix ## v0.0.9 (2026-01-01) - planted");
    // nothing but release commits since the last version: nothing to release
    git(&d, &["tag", "v0.0.3"]);
    commit("Release v0.0.4");
    assert_eq!(run(&script, &["said", "v0.0.3..HEAD"]), (0, String::new(), String::new()));
    assert_ne!(run(&script, &["said", "v9.9.9..HEAD"]).0, 0);
}
