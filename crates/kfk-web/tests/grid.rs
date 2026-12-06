mod common;
use common::*;
use kfk_web::lane::Lane;
use kfk_web::model::*;
use std::collections::HashMap;

fn ask(pairs: &[(&str, &str)]) -> Ask {
    Ask::read(&pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>())
}

#[test]
fn what_is_open_in_the_tree_is_read_from_the_address_and_written_back() {
    // these and no others
    let o = Open::read(Some("M-2, G-1,,T-3.1,<b>,x y,a-label-that-is-far-too-long-to-be-one"), Some("ignored"));
    assert!(o.has("G-1") && o.has("M-2") && o.has("T-3.1") && !o.has("M-1") && !o.has("<b>") && !o.has("x y"));
    assert_eq!((o.query().as_str(), o.with("M-1").as_str(), o.with("G-1").as_str()), ("open=G-1,M-2,T-3.1", "open=G-1,M-1,M-2,T-3.1", "open=G-1,M-2,T-3.1"));
    // nothing
    let none = Open::read(None, None);
    assert!(none == Open::default() && !none.has("G-1") && none.query().is_empty() && none.with("G-1") == "open=G-1");
    // everything, and everything but some
    let all = Open::read(Some("*"), None);
    assert!(all.has("G-1") && all.has("anything") && all.query() == "open=*" && all.with("G-1") == "open=*");
    let but = Open::read(Some("*"), Some("M-3,M-1"));
    assert!(but.has("G-1") && !but.has("M-1") && !but.has("M-3"));
    assert_eq!((but.query().as_str(), but.with("M-1").as_str()), ("open=*&shut=M-1,M-3", "open=*&shut=M-3"));
}

#[test]
fn what_is_asked_of_the_grid_is_read_from_the_address_and_written_back() {
    let plain = ask(&[]);
    assert_eq!(plain, Ask { q: String::new(), only: None, sort: None, down: false, n: STEP });
    assert_eq!(plain.query(), "");
    let a = ask(&[("q", "  two   Words & more "), ("lane", "flight"), ("sort", "3"), ("dir", "desc"), ("n", "400")]);
    assert_eq!(a, Ask { q: "two Words & more".into(), only: Some(Lane::InFlight), sort: Some(3), down: true, n: 400 });
    assert_eq!(a.query(), "?q=two%20Words%20%26%20more&lane=flight&sort=3&dir=desc&n=400");
    assert_eq!(ask(&[("n", "all"), ("sort", "24")]).query(), "?sort=24&n=all");
    // what makes no sense is not asked: a column that is not there, a count that is not one, a lane with no name
    assert_eq!(ask(&[("sort", "25"), ("n", "0"), ("lane", "nowhere"), ("dir", "up")]), plain);
    assert_eq!(ask(&[("sort", "-1"), ("n", "many")]), plain);
    assert_eq!(enc("a b/ü?&=~._-"), "a%20b%2F%C3%BC%3F%26%3D~._-");
    // a heading sorts upwards first, downwards when asked again, and starts from the first row
    let (up, again, other) = (a.by(5), a.by(5).by(5), a.by(5).by(5).by(5));
    assert_eq!([(up.sort, up.down, up.n), (again.sort, again.down, again.n), (other.sort, other.down, other.n)], [(Some(5), false, STEP), (Some(5), true, STEP), (Some(5), false, STEP)]);
    assert_eq!((a.by(3).down, a.by(3).q.as_str(), a.by(3).only), (false, "two Words & more", Some(Lane::InFlight))); // it was sorted downwards by this one
    assert_eq!(a.show(usize::MAX).query(), "?q=two%20Words%20%26%20more&lane=flight&sort=3&dir=desc&n=all");
    assert_eq!(a.show(STEP).query(), "?q=two%20Words%20%26%20more&lane=flight&sort=3&dir=desc");
}

#[test]
fn the_grid_is_filtered_sorted_and_cut_by_the_server() {
    let w = world();
    let part = task(&w.s, "a Part of the failed child", Some(w.failed_kid), "o2");
    w.s.set_field(part, "deps", "T-1").unwrap();
    w.s.set_field(part, "check", "cargo test").unwrap();
    w.s.set_field(w.kid, "model", "Opus").unwrap();
    w.s.pause(w.kid, kfk_store::How::Finish).unwrap();
    let f = forest(&w.s).unwrap();
    let all = f.items.len();
    let labels = |v: &GridView| v.rows.iter().map(|i| i.task.label.clone()).collect::<Vec<_>>();
    // as the tickets were made, all of them
    let v = grid(&f, &ask(&[]));
    assert_eq!((v.rows.len(), v.matching, v.total, v.labels[&w.goal]), (all, all, all, "G-1"));
    assert_eq!(labels(&v)[..3], ["G-1", "M-1", "T-1"]);
    // every word of the filter, in any field, in any case: a title, a kind, a state, a hold, an owner, the tickets
    // above, a dependency, the brief
    let found = |q: &str| labels(&grid(&f, &ask(&[("q", q)])));
    assert_eq!(found("PART failed"), ["T-2.1"]);
    assert_eq!(found("goal"), ["G-1"]); // the kind, and the title
    assert_eq!(found("sub o2 t-1 cargo"), ["T-2.1"]);
    assert_eq!(found("paused"), ["T-1"]);
    assert!(found("needs you").contains(&"M-5".to_string()) && found("the dod").len() == all - 1 && found("no-such-word").is_empty());
    assert_eq!(found("m-1 g-1 task"), ["T-1", "T-2", "T-2.1"]); // what they are under
    // one lane, and the filter within it
    let lane = grid(&f, &ask(&[("lane", "done")]));
    assert_eq!((labels(&lane), lane.matching, lane.total), (vec!["M-6".to_string()], 1, all));
    assert!(grid(&f, &ask(&[("lane", "done"), ("q", "flight")])).rows.is_empty());
    // the first rows of an order, and how many there are in all
    let cut = grid(&f, &ask(&[("sort", "0"), ("n", "3")]));
    assert_eq!((labels(&cut), cut.matching), (vec!["G-1".to_string(), "M-1".to_string(), "M-2".to_string()], all));
    // each column gives an order; downwards is the same order turned round
    let first = |col: usize, dir: &str| labels(&grid(&f, &ask(&[("sort", &col.to_string()), ("dir", dir)])))[0].clone();
    for col in 0..COLUMNS.len() {
        let (up, down) = (grid(&f, &ask(&[("sort", &col.to_string())])), grid(&f, &ask(&[("sort", &col.to_string()), ("dir", "desc")])));
        assert_eq!(labels(&up), labels(&down).into_iter().rev().collect::<Vec<_>>(), "column {col}");
        assert_eq!(up.rows.len(), all);
    }
    // labels as a person counts, kinds by level, titles by letter whatever the case ("a failed", "a Part", "a running")
    assert_eq!([first(0, "desc"), first(1, ""), first(1, "desc"), first(2, "")], ["T-4", "G-1", "T-2.1", "T-2"]);
    assert_eq!(labels(&grid(&f, &ask(&[("sort", "2"), ("q", "child")]))), ["T-2", "T-2.1", "T-1", "T-4", "T-3"]);
    // states in the order of the board, with what was dropped last; a hold, an owner, the ticket above, a model
    assert_eq!([first(3, ""), first(3, "desc"), first(5, "desc"), first(6, "desc"), first(7, "desc"), first(11, "desc")], ["M-2", "M-7", "T-1", "T-2.1", "T-2.1", "T-1"]);
    // numbers as numbers: what holds the most; and a ticket under no goal before those under one
    assert_eq!([first(16, "desc"), first(8, ""), first(18, "")], ["G-1", "G-1", "G-1"]);
}

#[test]
fn the_grid_searches_the_words_and_dates_that_are_on_the_page() {
    use kfk_web::i18n::Lang;
    let w = world();
    let t = task(&w.s, "İzin Işık", None, "o1");
    w.s.pause(t, kfk_store::How::Finish).unwrap();
    let f = forest(&w.s).unwrap();
    let matches = |q: &str| grid(&f, &ask(&[("q", q)])).rows.iter().any(|i| i.task.id == t);
    Lang::Tr.with(|| {
        assert!(matches("izin ışık DURAKLATILDI"));
        assert!(matches(&written(w.s.task(t).unwrap().updated)));
    });
    Lang::Ja.with(|| assert!(matches("一時停止 マイルストーン")));
    // Titles are mostly English. In the Turkish view an I is still found by i and by ı, a Turkish word by its
    // letters in either alphabet, and "Implement" sorts with the other i words, before "Zebra".
    let ci = task(&w.s, "Fix CI pipeline", None, "o1");
    let api = task(&w.s, "Add API rate limit", None, "o1");
    let (zebra, implement) = (task(&w.s, "Zebra crossing", None, "o1"), task(&w.s, "Implement login", None, "o1"));
    let f = forest(&w.s).unwrap();
    let found = |q: &str| grid(&f, &ask(&[("q", q)])).rows.iter().map(|i| i.task.id).collect::<Vec<_>>();
    for lang in [Lang::En, Lang::Ja, Lang::Tr] {
        lang.with(|| {
            for q in ["ci", "CI", "PIPELINE", "cı pıpelıne"] {
                assert_eq!(found(q), [ci], "{lang:?} {q}");
            }
            assert_eq!((found("api"), found("implement"), found("İMPLEMENT")), (vec![api], vec![implement], vec![implement]), "{lang:?}");
            assert!(["IZIN işik", "izin IŞIK", "İZİN ışık"].iter().all(|q| found(q).contains(&t)) && !found("isik").contains(&t), "{lang:?}");
            let order = grid(&f, &ask(&[("sort", "2")])).rows.iter().map(|i| i.task.id).filter(|id| [zebra, implement].contains(id)).collect::<Vec<_>>();
            assert_eq!(order, [implement, zebra], "{lang:?}");
        });
    }
    let empty = kfk_store::Store::temp();
    task(&empty, "Only one", None, "");
    assert_eq!(kfk_web::page::count(&grid(&forest(&empty).unwrap(), &ask(&[]))), "One ticket");
}
