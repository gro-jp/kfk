mod common;
use common::*;
use kfk_web::lane::Lane;
use kfk_web::model::*;

#[test]
fn the_whole_tree_is_read_at_once_with_lanes_holds_and_counts() {
    let w = world();
    w.s.c.execute("update runs set in_tok=100, out_tok=10", []).unwrap(); // 150 weighted tokens an attempt
    let alone = task(&w.s, "a milestone with no goal", None, "o1");
    let f = forest(&w.s).unwrap();
    assert_eq!(f.top.iter().map(|i| f.items[*i].task.label.as_str()).collect::<Vec<_>>(), ["G-1", "M-8"]);
    let lane_of = |title: &str| f.items.iter().find(|i| i.task.title == title).unwrap().lane;
    assert_eq!([lane_of("milestone in flight"), lane_of("milestone planned"), lane_of("milestone queued"), lane_of("milestone stuck"), lane_of("milestone that asks"), lane_of("milestone done"), lane_of("milestone dropped"), lane_of("the goal")],
               [Lane::InFlight, Lane::Planned, Lane::Queued, Lane::Stuck, Lane::NeedsYou, Lane::Done, Lane::Dropped, Lane::NeedsYou]);
    // a goal counts its milestones (the dropped one aside), and what agents are doing anywhere beneath it
    let g = f.find("G-1").unwrap();
    assert_eq!((g.level(), g.kids.len(), g.done, g.total, g.running, g.runs, g.weighted), (1, 7, 1, 6, 1, 0, 300));
    assert_eq!((g.parent.clone(), g.goal.clone(), g.milestone.clone()), (None, None, None));
    let m = f.find("M-1").unwrap();
    assert_eq!((m.level(), m.done, m.total, m.running, m.weighted, m.parent.as_deref(), m.goal.as_deref(), m.milestone.clone()), (2, 0, 2, 1, 300, Some("G-1"), Some("G-1"), None));
    let t = f.find("T-2").unwrap();
    assert_eq!((t.level(), t.runs, t.weighted, t.parent.as_deref(), t.goal.as_deref(), t.milestone.as_deref(), t.held), (3, 1, 150, Some("M-1"), Some("G-1"), Some("M-1"), false));
    // who waits for the owner: the asking task, and every ticket that holds it
    assert_eq!(f.items.iter().filter(|i| i.asks).map(|i| i.task.label.as_str()).collect::<Vec<_>>(), ["G-1", "M-5", "T-4"]);
    assert_eq!((f.find("M-8").unwrap().goal.clone(), f.find("M-8").unwrap().task.id, f.find("nope").is_none()), (None, alone, true));
    // a pause on the goal holds everything beneath it that is not finished
    w.s.pause(w.goal, kfk_store::How::Finish).unwrap();
    let f = forest(&w.s).unwrap();
    assert!(f.items.iter().filter(|i| i.goal.is_some() || i.task.kind == "goal").all(|i| i.held));
    assert!(f.find("M-5").unwrap().lane == Lane::Paused && f.find("M-5").unwrap().asks); // paused, and still asking
    assert_eq!([f.find("G-1").unwrap().lane, f.find("T-1").unwrap().lane, f.find("M-6").unwrap().lane, f.find("M-7").unwrap().lane, f.find("M-8").unwrap().lane],
               [Lane::Paused, Lane::Paused, Lane::Done, Lane::Dropped, Lane::Planned]);
    w.s.resume(w.goal).unwrap();
    // work that was failing under a milestone that was then dropped no longer holds its goal up, but what it cost
    // is still the goal's cost
    w.s.set_status(w.ask, "cancelled", None).unwrap(); // M-5 held the only question for the owner
    w.s.set_status(w.flight, "cancelled", None).unwrap(); // M-1: its failed task stays failed, its running one runs on
    let f = forest(&w.s).unwrap();
    let g = f.find("G-1").unwrap();
    // its running task runs on, and while an agent is at work under the goal the goal is in flight
    assert_eq!((g.lane, g.asks, g.running, g.weighted, f.find("T-2").unwrap().lane), (Lane::InFlight, false, 1, 300, Lane::Stuck));
    w.s.c.execute("update tasks set status='failed', runner=null where id=?1", [w.kid]).unwrap(); // that agent has ended
    let f = forest(&w.s).unwrap();
    let g = f.find("G-1").unwrap();
    assert_eq!((g.lane, g.asks, g.running, g.weighted), (Lane::Stuck, false, 0, 300)); // stuck on M-4 alone
    // a question left open under a milestone that was closed as done by hand is nobody's question any more
    let late = task(&w.s, "left open under the done milestone", Some(w.s.find("M-6").unwrap().id), "o1");
    w.s.set_status(late, "blocked", Some("needs owner: which colour?")).unwrap();
    let f = forest(&w.s).unwrap();
    assert_eq!((f.find("G-1").unwrap().asks, f.find("M-6").unwrap().lane, f.find("T-5").unwrap().lane), (false, Lane::Done, Lane::NeedsYou));
    w.s.set_status(late, "cancelled", None).unwrap();
    // a sub task is the fourth level, and tickets that somehow hold each other do not send the reading round in circles
    let part = task(&w.s, "a part", Some(w.failed_kid), "o1");
    w.s.c.execute("update tasks set parent=?1 where id=?2", [part, w.flight]).unwrap();
    let f = forest(&w.s).unwrap();
    assert_eq!((f.find("T-2.1").unwrap().level(), f.items.len()), (4, 15));
    assert!(f.find("M-1").is_some() && f.find("T-1").is_some()); // every ticket is still read
    assert_eq!([level("goal"), level("milestone"), level("task"), level("sub")], [1, 2, 3, 4]);
}

#[test]
fn the_board_shows_the_chosen_levels_newest_first_in_the_owners_order() {
    let w = world();
    let f = forest(&w.s).unwrap();
    let labels = |levels: usize, lane: Lane| board(&f, levels).into_iter().find(|l| l.0 == lane).unwrap().1.iter().map(|i| i.task.label.clone()).collect::<Vec<_>>();
    assert_eq!(board(&f, 2).iter().map(|l| l.0.label()).collect::<Vec<_>>(), ["Planned", "Queued", "In flight", "Paused", "Stuck", "Needs you", "Done"]);
    // goals only; with milestones; with tasks; a level that does not exist is the nearest one that does
    assert_eq!((labels(1, Lane::NeedsYou), labels(1, Lane::InFlight)), (vec!["G-1".to_string()], vec![]));
    assert_eq!((labels(2, Lane::NeedsYou), labels(2, Lane::InFlight)), (vec!["M-5".to_string(), "G-1".to_string()], vec!["M-1".to_string()]));
    assert_eq!(labels(3, Lane::InFlight), ["T-1", "M-1"]);
    assert_eq!((labels(0, Lane::NeedsYou), labels(9, Lane::Stuck)), (labels(1, Lane::NeedsYou), labels(4, Lane::Stuck)));
    // a task with nothing above it is on the board as soon as milestones are; with goals alone it is not
    let alone = w.s.add_task(&kfk_store::Task { title: "a task on its own".into(), class: "impl".into(), ..Default::default() }).unwrap();
    let f = forest(&w.s).unwrap();
    let on = |levels: usize| board(&f, levels).iter().any(|l| l.1.iter().any(|i| i.task.id == alone));
    assert_eq!([on(1), on(2), on(3)], [false, true, true]);
    // a dropped ticket is on no lane of the board
    assert!(board(&f, 4).iter().all(|l| l.1.iter().all(|i| i.task.label != "M-7")));
}

#[test]
fn labels_sort_the_way_a_person_counts() {
    let mut v = vec!["T-10", "T-9", "G-2", "M-1", "T-2.1", "T-2", "T-2.10", "T-2.9", "M-12", "G-10"];
    v.sort_by_key(|l| label_key(l));
    assert_eq!(v, ["G-2", "G-10", "M-1", "M-12", "T-2", "T-2.1", "T-2.9", "T-2.10", "T-9", "T-10"]);
    assert!(label_key("odd") > label_key("M-1")); // something that is not a label sorts after the labels it cannot be
}
