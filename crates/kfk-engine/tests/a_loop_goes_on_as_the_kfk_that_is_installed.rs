mod common;
use common::*;
use kfk_store::How;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn add(s: &Store, title: &str, kind: &str, parent: Option<i64>) -> Task {
    let id = s.add_task(&Task { title: title.into(), kind: kind.into(), parent, spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), ..Default::default() }).unwrap();
    s.task(id).unwrap()
}

/// puts another file in the place of `bin`, whole, as an installer does: written beside it, then moved over it
fn install(bin: &Path, text: &str) -> Option<Seen> {
    let beside = bin.with_extension("new");
    fs::write(&beside, text).unwrap();
    fs::rename(&beside, bin).unwrap();
    seen(bin)
}

#[test]
fn another_file_in_the_place_of_the_binary_is_told_once_it_has_stood_there_for_a_while() {
    let s = Store::temp();
    let bin = PathBuf::from(format!("{}/kfk", s.kh));
    // nothing is there yet; and a directory is no file to run
    assert!(seen(&bin).is_none() && seen(Path::new(&s.kh)).is_none());
    fs::write(&bin, "the kfk of before").unwrap();
    let was = seen(&bin);
    assert!(was.is_some() && seen(&bin) == was);
    let (rest, t0) = (Duration::from_secs(2), Instant::now());
    let later = |ms: u64| t0 + Duration::from_millis(ms);
    // the same file is the same one, however long it is looked at
    let mut watch = Watch::of(was);
    assert!(!watch.replaced(seen(&bin), t0, rest) && !watch.replaced(seen(&bin), later(60_000), rest));
    // another is moved into its place: told once it has stood there for the time that was asked, and from then on
    let new = install(&bin, "the kfk that is installed now");
    assert!(new.is_some() && new != was);
    assert!(!watch.replaced(new, t0, rest) && !watch.replaced(new, later(1_900), rest));
    assert!(watch.replaced(new, later(2_000), rest) && watch.replaced(new, later(9_000), rest));
    // One that is still being written (copied over the old one) is another file at every look: the time counts from
    // the look that found it as it stays.
    let mut watch = Watch::of(was);
    assert!(!watch.replaced(new, t0, rest));
    fs::OpenOptions::new().append(true).open(&bin).unwrap().write_all(b", and the rest of it").unwrap();
    let whole = seen(&bin);
    assert!(whole != new && !watch.replaced(whole, later(1_500), rest) && !watch.replaced(whole, later(3_400), rest));
    assert!(watch.replaced(whole, later(3_500), rest));
    // one that is not there for a moment is counted anew when it is back
    let mut watch = Watch::of(was);
    assert!(!watch.replaced(whole, t0, rest) && !watch.replaced(None, later(1_000), rest));
    assert!(!watch.replaced(whole, later(2_500), rest) && !watch.replaced(whole, later(4_400), rest) && watch.replaced(whole, later(4_500), rest));
    // asked to wait for nothing, it is told at the first look
    assert!(Watch::of(was).replaced(whole, t0, Duration::ZERO));
    // where the file could not be seen when the process started, nothing can be told of what is there now
    assert!(!Watch::of(None).replaced(whole, t0, Duration::ZERO) && !Watch::of(None).replaced(None, t0, Duration::ZERO));
}

#[test]
fn a_file_that_could_not_be_gone_on_as_is_not_told_again_and_another_after_it_is() {
    let s = Store::temp();
    let bin = PathBuf::from(format!("{}/kfk", s.kh));
    fs::write(&bin, "the kfk of before").unwrap();
    let (was, t0) = (seen(&bin), Instant::now());
    let broken = install(&bin, "one that does not run");
    let mut watch = Watch::of(was);
    assert!(watch.replaced(broken, t0, Duration::ZERO));
    watch.stay();
    assert!(!watch.replaced(broken, t0, Duration::ZERO) && !watch.replaced(broken, t0 + Duration::from_secs(3600), Duration::ZERO));
    let mended = install(&bin, "one that runs");
    assert!(mended != broken && watch.replaced(mended, t0, Duration::ZERO));
    // (the file of before is another one too, by now: it would be told if it were put back)
    watch.stay();
    assert!(!watch.replaced(mended, t0, Duration::ZERO) && watch.replaced(was, t0, Duration::ZERO));
    // where nothing was told, nothing changes: the file of the start is the one that is there
    let mut watch = Watch::of(was);
    watch.stay();
    assert!(!watch.replaced(was, t0, Duration::ZERO) && watch.replaced(mended, t0, Duration::ZERO));
}

#[test]
fn a_file_is_asked_in_a_quiet_round_only_and_the_time_it_stood_counts_through_the_rounds_that_are_not() {
    let s = Store::temp();
    let bin = PathBuf::from(format!("{}/kfk", s.kh));
    fs::write(&bin, "the kfk of before").unwrap();
    let (was, rest, t0) = (seen(&bin), Duration::from_secs(2), Instant::now());
    let later = |ms: u64| t0 + Duration::from_millis(ms);
    let new = install(&bin, "the kfk that is installed now");
    // a runner of the loop is at work: the file is not asked, however long it has stood there
    let mut watch = Watch::of(was);
    assert!(!watch.due(new, t0, rest, false) && !watch.due(new, later(2_000), rest, false) && !watch.due(new, later(3_600_000), rest, false));
    // the first quiet round asks it: it has stood there for long enough, through the rounds that were not quiet
    assert!(watch.due(new, later(3_600_050), rest, true));
    // a quiet round asks no file that has not stood there for the time yet, and never the file of the start
    let mut watch = Watch::of(was);
    assert!(!watch.due(new, t0, rest, true) && !watch.due(new, later(1_900), rest, true) && watch.due(new, later(2_000), rest, true));
    assert!(!Watch::of(was).due(was, later(9_000), rest, true));
}

#[test]
fn a_file_takes_a_loop_over_only_by_saying_so_in_one_line_and_nothing_else() {
    // what a kfk says (`kfk _exec <ticket> <jobs> --fits`), with the end of line it prints
    assert!(takes_over(Some("kfk 0.0.28 takes the loop over\n")) && takes_over(Some(&format!("kfk 12.0.1 {TAKES}"))));
    // a file that did not end well in time has said nothing that counts: a kfk of before v0.0.28, which does not
    // know the question, and one that stops on the settings file
    assert!(!takes_over(None));
    // one that ends well and says nothing (an empty file, run as a script), or something else, or more than that
    for said in ["", "\n", "takes the loop over", "kfk 0.0.28", "kfk 0.0.28 takes the loop over, perhaps", "usage: kfk <command>\nkfk 0.0.28 takes the loop over", "kfk 0.0.28 takes the loop over\nand goes on", "kfk says\nthat it takes the loop over"] {
        assert!(!takes_over(Some(said)), "{said:?}");
    }
}

#[test]
fn a_process_is_told_what_file_it_was_started_from_and_looks_for_itself_where_it_was_not() {
    let s = Store::temp();
    let bin = PathBuf::from(format!("{}/kfk", s.kh));
    fs::write(&bin, "the kfk of before").unwrap();
    let was = seen(&bin).unwrap();
    // what is told is read back as the same file
    assert_eq!(Seen::heard(&was.told()), Some(was));
    assert_eq!(was.told().split(':').count(), 5);
    // another is put there before the process that was started has looked: told, it knows that it is the one of
    // before, and so that the file that is there now is another
    let new = install(&bin, "the kfk that is installed now");
    assert_eq!(started_as(Some(&was.told()), &bin), Some(was));
    assert!(Watch::of(started_as(Some(&was.told()), &bin)).replaced(new, Instant::now(), Duration::ZERO));
    // not told, or told something that is not it: it takes the file that is there for its own, and is never told
    // of that one
    for told in [None, Some(""), Some("1:2:3:4"), Some("1:2:3:4:5:6"), Some("1:2:3:4:x"), Some("-1:2:3:4:5"), Some("a kfk")] {
        assert_eq!(started_as(told, &bin), new, "{told:?}");
    }
    assert!(!Watch::of(started_as(None, &bin)).replaced(new, Instant::now(), Duration::ZERO));
    // and where nothing is there either, nothing is known
    assert_eq!(started_as(None, Path::new("/nonexistent/kfk")), None);
    // a link is followed: the file it leads to is the one that is seen, and another put there is another
    let link = PathBuf::from(format!("{}/link", s.kh));
    std::os::unix::fs::symlink(&bin, &link).unwrap();
    assert_eq!(seen(&link), new);
    let newer = install(&bin, "and the one after it");
    assert!(seen(&link) == newer && newer != new);
}

#[test]
fn a_loop_is_told_of_its_rounds_and_which_of_them_are_quiet_no_runner_of_its_own_at_work_and_the_fleet_not_held() {
    let s = Store::temp();
    let m = add(&s, "milestone", "milestone", None);
    let (a, b) = (add(&s, "a", "", Some(m.id)), add(&s, "b, paused", "", Some(m.id)));
    assert!(pause(&s, b.id, How::IfIdle).unwrap().paused);
    assert!(hold_fleet(&s, How::IfIdle).unwrap().held);
    // what each look found: how many tasks were running under the ticket, and whether the fleet was held
    let looks = Arc::new(Mutex::new(vec![]));
    let (kh, found, root) = (s.kh.clone(), looks.clone(), m.id);
    let exec = std::thread::spawn(move || {
        let (s, by) = (Store::open(&kh).unwrap(), Store::open(&kh).unwrap());
        let mut round = |quiet: bool| {
            let running = by.descendants(root).unwrap().iter().filter(|t| t.status == "running").count();
            found.lock().unwrap().push((quiet, running, by.fleet_hold().unwrap().is_some()));
        };
        exec_stream(&s, root, 4, &mut round, &mut |id| stand_in(&kh, id, "slow:done")).unwrap();
    });
    // while the fleet is held the loop waits. It is told of its rounds, and none of them is a quiet one: a kfk
    // down may be about to end it
    until("it is told of a round while the fleet is held", || !looks.lock().unwrap().is_empty());
    std::thread::sleep(Duration::from_millis(1000));
    assert!(!exec.is_finished() && looks.lock().unwrap().iter().all(|look| !look.0 && look.2), "{:?}", looks.lock().unwrap());
    s.lift_hold().unwrap();
    // a is run, by a runner that takes a moment; then only b is left, which is paused: the loop waits, and looks
    until("a ran", || s.task(a.id).unwrap().status == "done");
    let so_far = looks.lock().unwrap().len();
    until("it looks while it waits for the task that is paused", || looks.lock().unwrap().len() > so_far + 1);
    assert_eq!(resume(&s, b.id).unwrap(), "T-2 resumed");
    exec.join().unwrap();
    assert_eq!([s.task(a.id).unwrap().status, s.task(b.id).unwrap().status], ["done", "done"]);
    // No quiet round found a runner of the loop's own at work, or the fleet held; there were such rounds, before a
    // was started and while b was paused. And it was told of a round in which a was at work, which was not quiet.
    let looks = looks.lock().unwrap();
    let quiet: Vec<_> = looks.iter().filter(|look| look.0).collect();
    assert!(quiet.len() > 2 && quiet.iter().all(|look| (look.1, look.2) == (0, false)), "{looks:?}");
    assert!(looks.contains(&(false, 1, false)), "{looks:?}");
}
