//! the release steps a machine does (`tests/release.sh`): the next version in sequence, and stamping it into the tree
use std::process::Command;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/release.sh");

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
    assert_eq!(run(SCRIPT, &[]).0, 2);
    assert_eq!(run(SCRIPT, &["publish"]).0, 2);
}

/// a copy of the script in a throwaway tree with a manifest and a changelog of its own
fn tree(changelog: &str) -> (String, String) {
    let d = std::env::temp_dir().join(format!("kfk-release-{}-{}", std::process::id(), changelog.len()));
    std::fs::create_dir_all(d.join("tests")).unwrap();
    std::fs::copy(SCRIPT, d.join("tests/release.sh")).unwrap();
    std::fs::write(d.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"0.0.1\"\nedition = \"2021\"\n\n[profile.release]\nopt-level = 2\n").unwrap();
    std::fs::write(d.join("CHANGELOG.md"), changelog).unwrap();
    (d.to_str().unwrap().to_string(), d.join("tests/release.sh").to_str().unwrap().to_string())
}

#[test]
fn stamping_writes_the_version_and_turns_what_was_unreleased_into_its_section() {
    let (d, script) = tree("# Changelog\n\nVersions. Newest first.\n\n## Unreleased\n\n- **One thing.** It does this\n  over two lines.\n- Another.\n\n## v0.0.1 (2026-11-24)\n\nThe first release.\n");
    let (rc, notes, err) = run(&script, &["stamp", "v0.0.2", "2026-12-01", "not used: something was written up"]);
    assert_eq!((rc, err.as_str()), (0, ""));
    assert_eq!(notes, "- **One thing.** It does this\n  over two lines.\n- Another.");
    let read = |f: &str| std::fs::read_to_string(format!("{d}/{f}")).unwrap();
    assert!(read("Cargo.toml").contains("[workspace.package]\nversion = \"0.0.2\"\nedition = \"2021\"") && read("Cargo.toml").contains("opt-level = 2"));
    assert_eq!(read("CHANGELOG.md"), "# Changelog\n\nVersions. Newest first.\n\n## v0.0.2 (2026-12-01)\n\n- **One thing.** It does this\n  over two lines.\n- Another.\n\n## v0.0.1 (2026-11-24)\n\nThe first release.\n");
    // the next release found nothing written up: it gets a section with the one line it was given
    let (rc, notes, _) = run(&script, &["stamp", "v0.0.3", "2026-12-02", "Fix the footer"]);
    assert_eq!((rc, notes.as_str()), (0, "- Fix the footer"));
    assert!(read("CHANGELOG.md").starts_with("# Changelog\n\nVersions. Newest first.\n\n## v0.0.3 (2026-12-02)\n\n- Fix the footer\n\n## v0.0.2 (2026-12-01)\n\n- **One thing.**"));
    assert!(read("Cargo.toml").contains("version = \"0.0.3\""));
    // and one with nothing at all to say still has an entry
    assert_eq!(run(&script, &["stamp", "v0.0.4", "2026-12-03"]).1, "- Maintenance.");
    // a version is stamped once; a wrong call or a manifest without a version changes nothing
    let before = (read("Cargo.toml"), read("CHANGELOG.md"));
    assert!(run(&script, &["stamp", "v0.0.3", "2026-12-09"]).2.contains("already has v0.0.3"));
    for bad in [vec!["stamp"], vec!["stamp", "0.0.5", "2026-12-03"], vec!["stamp", "v0.0.5", "tomorrow"]] {
        assert_eq!(run(&script, &bad).0, 2, "{bad:?}");
    }
    assert_eq!(before, (read("Cargo.toml"), read("CHANGELOG.md")));
    std::fs::write(format!("{d}/Cargo.toml"), "[workspace]\n").unwrap();
    assert!(run(&script, &["stamp", "v0.0.5", "2026-12-04"]).2.contains("no version under [workspace.package]"));
    assert_eq!(read("CHANGELOG.md"), before.1);
    // a changelog with no section yet gets its first one at the end
    let (d, script) = tree("# Changelog\n\nNewest first.\n");
    assert_eq!(run(&script, &["stamp", "v0.0.1", "2026-12-05", "The first release"]).1, "- The first release");
    assert_eq!(std::fs::read_to_string(format!("{d}/CHANGELOG.md")).unwrap(), "# Changelog\n\nNewest first.\n## v0.0.1 (2026-12-05)\n\n- The first release\n\n");
}
