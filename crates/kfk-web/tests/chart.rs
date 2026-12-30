//! the arithmetic of a chart, and what of it stands in the page without a script
use kfk_util::day_starts;
use kfk_web::chart::*;
use kfk_web::i18n::format::{day, day_short, short};
use kfk_web::i18n::Lang;
use kfk_web::page::chart;

const CSS: &str = include_str!("../src/assets/analytics.css");
const HOUR: f64 = 3600.0;

fn series(key: &'static str, name: &'static str, values: &[Option<f64>]) -> Series {
    Series { key, name, whole: "12".into(), values: values.to_vec() }
}
fn stacked(series: Vec<Series>) -> Chart {
    Chart { key: "runs", title: "Agent runs by outcome", says: vec![], form: Form::Stacked, unit: Unit::Whole, series, limit: None, beside: None, empty: "None in this period." }
}
fn days(n: u64) -> Time {
    Time { step: Step::Day, starts: day_starts(kfk_util::now(), 1, n) }
}

#[test]
fn a_scale_takes_the_smallest_clean_step_that_reaches_the_peak_in_five() {
    for ((peak, least), (step, steps)) in [((4.1, 1.0), (1.0, 5)), ((12.0, 1.0), (5.0, 3)), ((12_345.0, 1.0), (5_000.0, 3)), ((2_100_000.0, 1.0), (500_000.0, 5)), ((0.0, 1.0), (1.0, 1)), ((5.0, 1.0), (1.0, 5)), ((6.0, 1.0), (2.0, 3))] {
        assert_eq!(Scale::over(peak, least), Scale { step, steps }, "{peak}");
    }
    let tenths = Scale::over(0.3, 0.1);
    assert_eq!((tenths.steps, tenths.ticks().len()), (3, 4), "not a fourth step for the last digit of a float");
    for i in 1..4000 {
        let peak = f64::from(i) * 0.37 * 10f64.powi(i % 9);
        let s = Scale::over(peak, 1.0);
        assert!(s.steps <= 5 && s.top() >= peak * 0.999_999 && s.top() - s.step < peak, "{peak}: {s:?}");
    }
    let s = Scale::over(12.0, 1.0);
    assert_eq!((s.ticks(), s.height(7.5)), (vec![0.0, 5.0, 10.0, 15.0], 50.0));
}

#[test]
fn labels_shown_together_are_evenly_apart() {
    assert_eq!(fits(7, 6).into_iter().flatten().collect::<Vec<_>>(), [4, 8, 2, 8, 4, 8, 1]);
    for n in 1..=31 {
        for anchor in 0..n {
            let labels = fits(n, anchor);
            assert_eq!(labels[anchor], Some(1), "the anchor has its label at every width");
            for f in FITS {
                let shown: Vec<usize> = (0..n).filter(|i| labels[*i].is_some_and(|l| l <= f)).collect();
                // (with room for f labels, no two are nearer than an f-th of the axis)
                assert!(shown.windows(2).all(|p| (p[1] - p[0]) * f >= n), "{n} columns, anchor {anchor}, room for {f}: {shown:?}");
            }
        }
    }
}

#[test]
fn the_style_sheet_knows_every_number_of_labels() {
    for f in FITS {
        assert!(CSS.contains(&format!(".fit-{f} {{ display: block; }}")), "no rule shows .fit-{f}");
        assert!(f == 1 || CSS.contains(&format!("(min-width: {}em) {{ .ch-x .fit-{f} ", 5.5 * f as f64)), "{f} labels are not given 5.5em each");
    }
}

#[test]
fn a_line_is_not_drawn_across_a_gap() {
    let scale = Scale { step: 1.0, steps: 4 };
    assert_eq!(path(&[Some(0.0), Some(2.0), None, Some(4.0)], &scale), "M0.5 100.00L1.5 50.00M3.5 0.00");
    assert_eq!(path(&[None, None], &scale), "");
}

#[test]
fn a_value_between_two_gaps_is_a_dot_and_so_is_the_newest() {
    let (some, none) = (Some(1.0), None);
    let at = |values: &[Option<f64>]| dots(values).into_iter().map(|d| d.0).collect::<Vec<_>>();
    assert_eq!(at(&[some, none, some, some, none]), [0, 3]);
    assert_eq!(at(&[some, some, some]), [2]);
    assert_eq!(at(&[none, some, none, some, none]), [1, 3]);
    assert_eq!(at(&[some]), [0]);
    assert!(at(&[none, none]).is_empty());
}

#[test]
fn an_axis_is_written_in_one_unit() {
    let all = |lang: Lang, pairs: &[(f64, f64)]| lang.with(|| pairs.iter().map(|(n, top)| short(*n, *top)).collect::<Vec<_>>());
    assert_eq!(all(Lang::En, &[(1.5e6, 2.5e6), (5e5, 2.5e6), (2000.0, 4000.0), (2000.0, 1e4), (0.0, 2.5e6), (0.4, 0.6)]), ["1.5M", "0.5M", "2,000", "2k", "0", "0.4"]);
    assert_eq!(all(Lang::Ja, &[(5e7, 2e8), (15_000.0, 25_000.0), (2000.0, 4000.0)]), ["0.5億", "1.5万", "2,000"]);
    assert_eq!(all(Lang::Tr, &[(1.5e6, 2.5e6), (20_000.0, 40_000.0), (2000.0, 4000.0), (0.4, 0.6)]), ["1,5 Mn", "20 bin", "2.000", "0,4"]);
}

#[test]
fn a_period_is_cut_into_hours_days_or_weeks() {
    let now = kfk_util::now();
    for (days, step, columns, back) in [(1, Step::Hour, 24, 1.0), (7, Step::Day, 7, 7.0), (30, Step::Day, 30, 30.0), (90, Step::Week, 13, 91.0)] {
        let (time, earlier) = period(days, now);
        assert_eq!((time.step, time.starts.len(), earlier), (step, columns, back * 86400.0));
        assert!(time.starts.windows(2).all(|p| p[0] < p[1]) && time.starts[columns - 1] <= now);
    }
    assert!(PERIODS.contains(&USUAL));
}

#[test]
fn midnight_is_labelled_with_its_day() {
    let midnight = day_starts(kfk_util::now(), 1, 1)[0];
    let hours = Time { step: Step::Hour, starts: [-2.0, -1.0, 0.0, 1.0].map(|h| midnight + h * HOUR).to_vec() };
    assert_eq!((hours.anchor(), hours.label(1), hours.label(2), hours.label(3)), (2, "23:00".to_string(), day_short(midnight), "01:00".to_string()));
    let noon = Time { step: Step::Hour, starts: [12.0, 13.0].map(|h| midnight + h * HOUR).to_vec() };
    assert_eq!((noon.anchor(), noon.label(1)), (1, "13:00".to_string()), "without a midnight the newest is the one");
    let days = days(3);
    assert_eq!((days.anchor(), days.label(0)), (2, day_short(days.starts[0])));
    // the last column is not over; a week is named by its first day; an hour with its date
    let weeks = Time { step: Step::Week, starts: vec![midnight, midnight + HOUR] };
    for (lang, week, last, hour) in [(Lang::En, "Week from ", ", so far", " 23:00"), (Lang::Ja, "からの週", "（途中）", "日 23:00"), (Lang::Tr, " haftası", " (şu ana kadar)", " 23:00")] {
        lang.with(|| {
            assert!(weeks.name(0).contains(week) && weeks.name(0).contains(&day(midnight)) && !weeks.name(0).contains(last), "{}", weeks.name(0));
            assert!(weeks.name(1).contains(week) && weeks.name(1).ends_with(last), "{}", weeks.name(1));
            assert!(hours.name(1).ends_with(hour) && days.name(2).ends_with(last) && days.name(0) == day(days.starts[0]));
        });
    }
}

#[test]
fn a_chart_carries_its_values_as_a_table() {
    let time = days(4);
    let c = Chart { says: vec!["One.".into(), "Two.".into()], ..stacked(vec![series("pass", "Pass", &[Some(3.0), Some(0.0), Some(1200.0), Some(1.0)]), series("fail", "Fail", &[Some(1.0), Some(0.0), Some(0.0), Some(2.0)])]) };
    assert_eq!((c.total(0), c.peak()), (4.0, 1200.0));
    let html = chart(&c, &time).into_string();
    // a row for each column, in the same order: the page script reads the box beside the pointer out of it
    let rows: Vec<i64> = html.split("<tr data-at=\"").skip(1).map(|r| r.split('"').next().unwrap().parse().unwrap()).collect();
    assert_eq!(rows, time.starts.iter().map(|t| *t as i64).collect::<Vec<_>>());
    let columns = html.split("<div class=\"ch-cols\" aria-hidden=\"true\">").nth(1).unwrap().split("<div class=\"ch-x\"").next().unwrap();
    assert_eq!(columns.matches("<div>").count(), 4);
    // a part that is nought is not drawn, and the first of the series stands at the foot
    assert_eq!((columns.matches("<i class=\"c-pass\"").count(), columns.matches("<i class=\"c-fail\"").count()), (3, 2));
    assert!(columns.starts_with("<div><i class=\"c-pass\""));
    for needle in ["<th scope=\"col\">Total</th>", "<td class=\"num\">1,200</td>", "<th class=\"c-pass\" scope=\"col\">Pass</th>", "<li class=\"c-fail\"><i aria-hidden=\"true\"></i><span>Fail <b>12</b></span></li>", "<p class=\"hint\">One. Two.</p>",
        "<details class=\"ch-values\" id=\"values-runs\">", "Values: Agent runs by outcome", "aria-labelledby=\"sum-runs\" tabindex=\"0\""] {
        assert!(html.contains(needle), "the chart lacks {needle:?}");
    }
    // the tint of the column that is not over lies under the lines of the scale, or they would end before it
    assert!(html.contains("<div class=\"ch-plot\" id=\"plot-runs\"><i class=\"ch-open\" aria-hidden=\"true\"></i><div class=\"ch-rules\""));
    // Turkish writes 12,5 for 12.5, and a browser drops a rule that says so: heights are written as a browser reads them
    let tr = Lang::Tr.with(|| chart(&c, &time).into_string());
    assert!(tr.contains("<td class=\"num\">1.200</td>"));
    for style in tr.split("style=\"").skip(1).map(|s| s.split('"').next().unwrap()) {
        assert!(!style.contains(','), "{style}");
    }
}

#[test]
fn lines_have_their_limit_in_the_plot_and_in_the_foot_of_the_table() {
    let time = days(4);
    let busy = Chart { form: Form::Lines, unit: Unit::Tenth, limit: Some(8.0), ..stacked(vec![series("plain", "At most", &[Some(3.0), Some(2.0), Some(4.0), Some(1.0)]), series("agents", "On average", &[Some(0.25), Some(1.0), None, Some(0.5)])]) };
    assert_eq!(busy.peak(), 4.0, "lines do not add up");
    let html = chart(&busy, &time).into_string();
    assert!(html.contains("<section class=\"chart ch-line\"") && html.contains("style=\"bottom:100.00%\"><span>Limit now 8</span>"));
    assert!(html.contains("<tfoot><tr><th scope=\"row\">Limit now</th><td class=\"num\" colspan=\"2\">8</td></tr></tfoot>"));
    assert!(html.contains("<td class=\"num\">0.3</td>") && html.contains("<td class=\"num\">–</td>") && !html.contains(">Total<"));
    let svg = &html[html.find("<svg").unwrap()..html.find("</svg>").unwrap()];
    assert!(!svg.contains("<text") && svg.matches("<path").count() == 2, "words in the drawing would be stretched with it: {svg}");
    // one series needs no legend; a column of the table that is not drawn
    let price = Chart { form: Form::Lines, beside: Some(("Tasks passed", vec![7, 0, 1, 2])), ..stacked(vec![series("plain", "per passed task", &[Some(10.0), None, Some(20.0), None])]) };
    let html = chart(&price, &time).into_string();
    assert!(!html.contains("ch-legend") && html.contains("<th scope=\"col\">Tasks passed</th>") && html.contains("<td class=\"num\">–</td><td class=\"num\">0</td>"));
    assert_eq!(html.matches("<i class=\"ch-dot c-plain\"").count(), 2);
}

#[test]
fn a_share_is_drawn_against_the_whole_and_nought_is_a_reading() {
    let used = |values: &[Option<f64>]| Chart { form: Form::Lines, unit: Unit::Percent, empty: "Nothing is known of this period. kfk has kept these figures only since it shows them.", ..stacked(vec![series("limit", "Fullest account", values)]) };
    let html = chart(&used(&[None, Some(12.4), Some(0.0)]), &days(3)).into_string();
    let axis: Vec<&str> = html.split("<div class=\"ch-y\" aria-hidden=\"true\">").nth(1).unwrap().split("</div>").next().unwrap().split("<span>").skip(1).map(|s| s.split('<').next().unwrap()).collect();
    assert_eq!(axis, ["0%", "20%", "40%", "60%", "80%", "100%"]);
    assert!(html.contains("<td class=\"num\">–</td>") && html.contains("<td class=\"num\">12%</td>") && html.contains("<td class=\"num\">0%</td>") && html.contains("bottom:0.00%"));
    // an account that has used nothing is known to have used nothing
    assert!(chart(&used(&[Some(0.0), Some(0.0)]), &days(2)).into_string().contains("ch-body"));
    let none = chart(&used(&[None, None]), &days(2)).into_string();
    assert!(none.contains("<p class=\"empty\">Nothing is known of this period.") && !none.contains("ch-body") && !none.contains("<table"));
}

#[test]
fn nothing_recorded_is_said_and_not_drawn() {
    let html = chart(&Chart { says: vec!["Not over yet: 1.".into()], ..stacked(vec![series("pass", "Pass", &[Some(0.0), Some(0.0)])]) }, &days(2)).into_string();
    assert!(html.contains("<p class=\"empty\">None in this period.</p>") && html.contains("<p class=\"hint\">Not over yet: 1.</p>") && !html.contains("ch-body") && !html.contains("<table"));
}
