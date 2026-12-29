//! the Analytics page: how the fleet stands, the numbers of a period, and their course
use super::chart::chart;
use super::parts::*;
use crate::chart::PERIODS;
use crate::i18n::format::day;
use crate::i18n::{msg, number, percent, tr};
use crate::lane::Lane;
use crate::model::{Analytics, Now, Shown};
use kfk_report::{Column, ModelUse, Trend};
use maud::{html, Markup};

pub fn analytics_page(v: &Analytics) -> Markup {
    html! {
        // (before what it dresses, or the charts would be seen bare for a moment)
        link rel="stylesheet" href="/assets/analytics.css";
        h1 { (tr("Analytics")) }
        div #live hx-get=(format!("/part/analytics?days={}", v.days)) hx-trigger=(format!("every 60s {WHEN_QUIET}")) hx-swap="innerHTML" { (analytics_part(v)) }
        script src="/assets/analytics.js" defer {}
    }
}

pub fn analytics_part(v: &Analytics) -> Markup {
    html! {
        (strip(&v.now))
        // plain links: the period is in the address, and the page works without a script
        nav.seg aria-label=(tr("Period")) { @for days in PERIODS {
            a #{"days-" (days)} href=(format!("/analytics?days={days}")) aria-current=[(days == v.days).then_some("true")] {
                @if days == 1 { (msg("{count} hours", &[("count", "24")])) } @else { (msg("{count} days", &[("count", &days.to_string())])) }
            }
        } }
        @match &v.shown {
            None => { (empty(tr("Nothing is on record yet. Figures appear here once an agent or a node has worked."))) }
            Some(shown) => {
                p.hint { (counted(&shown.trend).join(" ")) }
                (tiles(&shown.trend.whole, shown.trend.before.as_ref()))
                (charts(shown))
                p { a href=(format!("/history?days={}", v.days)) { (tr("By node, by class and by milestone: History")) } }
            }
        }
    }
}

/// How the fleet stands now, with the way to where each is told in full. (Its lanes are not announced from here: the
/// Overview does that.)
fn strip(n: &Now) -> Markup {
    let count = |n: usize| number(n as i64);
    html! {
        div.fleet-strip {
            a href="/nodes" data-watch="nodes" { (msg("{up} of {total} nodes up", &[("up", &n.up.map_or("?".into(), count)), ("total", &count(n.nodes))])) }
            a href="/agents" data-watch="agents" { (msg("{busy} of {total} agents at work", &[("busy", &count(n.busy)), ("total", &number(n.max_agents))])) }
            @for (lane, tickets) in [(Lane::Stuck, n.stuck), (Lane::NeedsYou, n.needs)] {
                a href=(format!("/board#lane-{}", lane.slug())) data-watch=(lane.slug()) { (lane_badge(lane)) " " (count(tickets)) }
            }
            @if n.accounts > 0 {
                a href="/accounts" data-watch="accounts" { (msg("{full} of {total} accounts at a limit", &[("full", &count(n.full)), ("total", &count(n.accounts))])) }
            }
        }
    }
}

/// what the numbers of the period go by, in sentences
fn counted(t: &Trend) -> Vec<String> {
    let mut says = vec![msg("From {from} until now. The last column is still filling.", &[("from", &date(t.starts[0]))])];
    if t.cut {
        says.push(msg("The record begins on {date}, so there are no columns before it.", &[("date", &day(t.begins))]));
    }
    if t.before.is_some() {
        says.push(tr("“Before” is the same stretch of time one period earlier.").into());
    }
    says.push(tr("An agent run counts when it ends. Overview and History count it by when it began, and count a review that passed as a task.").into());
    says
}

fn tiles(c: &Column, before: Option<&Column>) -> Markup {
    let or_none = |shown: Option<String>| shown.unwrap_or_else(|| "–".into());
    let price = |c: &Column| or_none(c.per_pass().map(qty));
    let first = |c: &Column| or_none(c.first_share().map(|x| percent(x, 0)));
    let share = |c: &Column| or_none(c.coordination().map(|x| percent(x, 0)));
    // the value of the time before is said as it is: a rise is not good or bad by itself, and the reader can see it
    let note = |was: &dyn Fn(&Column) -> String, rest: String| before.map(|b| msg("Before: {value}", &[("value", &was(b))])).into_iter().chain([rest]).collect::<Vec<_>>().join(" · ");
    let runs = msg("Agent runs: {runs}", &[("runs", &number(c.runs()))]);
    let runs = if c.reviews > 0 { format!("{runs} · {}", msg("Reviews that passed, not counted here: {count}", &[("count", &number(c.reviews))])) } else { runs };
    let (passed, of_price, of_first, of_share) = (number(c.tasks), price(c), first(c), share(c));
    html! {
        div.stats {
            (stat(tr("tasks passed"), &passed, html! { (passed) }, &note(&|b| number(b.tasks), runs)))
            (stat(tr("weighted tokens"), &qty(c.total()), tok(c.total()), &note(&|b| qty(b.total()), msg("Agents: {agents} · Nodes: {nodes}", &[("agents", &qty(c.agents)), ("nodes", &qty(c.nodes()))]))))
            (stat(tr("per passed task"), &of_price, html! { (of_price) }, &note(&price, msg("{tokens} counting agents only", &[("tokens", &or_none(c.per_pass_agents().map(qty)))]))))
            (stat(tr("passed at the first try"), &of_first, html! { (of_first) }, &note(&first, msg("First tries judged: {judged} · Passed: {passed}", &[("judged", &number(c.judged)), ("passed", &number(c.first))]))))
            (stat(tr("coordination share"), &of_share, html! { (of_share) }, &note(&share, tr("of all tokens went to cos and orchestrators").into())))
        }
        p.hint { (tr("Weighted tokens use input tokens as the unit. Cache writes count 1.25×, cache reads 0.1× and output 5×.")) }
    }
}

fn charts(shown: &Shown) -> Markup {
    html! {
        div.charts {
            @for c in &shown.charts { (chart(c, &shown.time)) }
            (models(&shown.trend.models))
        }
    }
}

/// Bars that lie, the longest first. It is a table, so it needs none beside it.
fn models(models: &[ModelUse]) -> Markup {
    let most = models.first().map_or(1, ModelUse::total);
    html! {
        section.chart aria-labelledby="h-models" {
            h2 #h-models { (tr("Weighted tokens by model")) }
            @if models.is_empty() { (empty(tr("Nothing was recorded in this period."))) }
            @else {
                div.tablewrap #rows-models role="region" aria-labelledby="h-models" tabindex="0" {
                    table.rank aria-labelledby="h-models" {
                        caption.sr-only { (tr("Weighted tokens by model")) }
                        thead { tr { @for label in ["Model", "Agents", "Nodes", "Total"] { th scope="col" { (tr(label)) } } } }
                        tbody { @for m in models { tr {
                            th scope="row" {
                                (if m.model.is_empty() { tr("unknown") } else { &m.model })
                                i aria-hidden="true" style=(format!("width:{:.2}%", 100.0 * m.total() as f64 / most as f64)) {}
                            }
                            @for n in [m.agents, m.nodes, m.total()] { td.num { (tok(n)) } }
                        } } }
                    }
                }
                p.hint { (tr("A node counts under the model its session began with.")) }
            }
        }
    }
}
