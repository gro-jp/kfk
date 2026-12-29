//! A chart as HTML and CSS. Only a line needs a drawing, and that drawing holds no word: it is stretched to the width
//! of the plot, and words would be stretched with it. All of it is here without a script (see analytics.js).
//! Heights and places are written with `format!`, never with `number` or `percent`: Turkish writes a comma, and a
//! browser drops the rule.
use super::parts::empty;
use crate::chart::{dots, fits, path, Chart, Form, Scale, Time};
use crate::i18n::format::short;
use crate::i18n::{msg, number, tr};
use maud::{html, Markup};

pub fn chart(c: &Chart, t: &Time) -> Markup {
    let (key, n, peak) = (c.key, t.starts.len(), c.peak());
    let scale = c.unit.scale(c.limit.map_or(peak, |limit| peak.max(limit)));
    html! {
        section.chart.ch-line[c.form == Form::Lines] aria-labelledby=(format!("h-{key}")) {
            h2 #{"h-" (key)} { (tr(c.title)) }
            @if peak <= 0.0 { (empty(tr(c.empty))) }
            @else {
                @if c.series.len() > 1 {
                    ul.ch-legend { @for s in &c.series { li.{"c-" (s.key)} { i aria-hidden="true" {} span { (tr(s.name)) " " b { (s.whole) } } } } }
                }
                div.ch-body style=(format!("--n:{n}")) {
                    div.ch-y aria-hidden="true" { @for v in scale.ticks() { span { (short(v, scale.top())) } } }
                    div.ch-plot #{"plot-" (key)} {
                        // (each lies on the one before it: the tint of the open column under the lines of the scale)
                        i.ch-open aria-hidden="true" {}
                        div.ch-rules aria-hidden="true" { @for _ in scale.ticks() { i {} } }
                        @if c.form == Form::Stacked { (columns(c, &scale, n)) }
                        // (over the columns and under the lines)
                        @if let Some(limit) = c.limit {
                            div.ch-limit aria-hidden="true" style=(format!("bottom:{:.2}%", scale.height(limit))) { span { (tr("Limit now")) " " (c.unit.exact(Some(limit))) } }
                        }
                        @if c.form == Form::Lines { (lines(c, &scale, n)) }
                    }
                    div.ch-x aria-hidden="true" {
                        @for (i, fit) in fits(n, t.anchor()).into_iter().enumerate() { @if let Some(f) = fit { span.{"fit-" (f)} style=(format!("--i:{i}")) { (t.label(i)) } } }
                    }
                }
            }
            // (also where nothing is drawn: that something is not over yet is why)
            @if !c.says.is_empty() { p.hint { (c.says.join(" ")) } }
            @if peak > 0.0 {
                details.ch-values #{"values-" (key)} {
                    summary #{"sum-" (key)} { (msg("Values: {chart}", &[("chart", tr(c.title))])) }
                    div.tablewrap #{"rows-" (key)} role="region" aria-labelledby=(format!("sum-{key}")) tabindex="0" { (values(c, t)) }
                }
            }
        }
    }
}

/// The parts of a column stand on each other in the order of the series, the first at the foot. (They are plain boxes:
/// their heights are percentages of the plot's, and a box can have a round end at any width.)
fn columns(c: &Chart, scale: &Scale, n: usize) -> Markup {
    html! {
        div.ch-cols aria-hidden="true" { @for i in 0..n { div {
            @for s in &c.series { @if let Some(v) = s.values[i].filter(|v| *v > 0.0) { i.{"c-" (s.key)} style=(format!("height:{:.2}%", scale.height(v))) {} } }
        } } }
    }
}

fn lines(c: &Chart, scale: &Scale, n: usize) -> Markup {
    html! {
        svg.ch-lines viewBox=(format!("0 0 {n} 100")) preserveAspectRatio="none" aria-hidden="true" focusable="false" {
            @for s in &c.series { path.{"c-" (s.key)} d=(path(&s.values, scale)) {} }
        }
        // (a dot in the drawing would be stretched to an egg)
        @for s in &c.series { @for (i, v) in dots(&s.values) {
            i.ch-dot.{"c-" (s.key)} aria-hidden="true" style=(format!("--i:{i};bottom:{:.2}%", scale.height(v))) {}
        } }
    }
}

/// Everything the chart shows, in words. The script reads the box beside the pointer out of this table: a row for each
/// column in the same order, the class of a series on its heading, the limit in the foot.
fn values(c: &Chart, t: &Time) -> Markup {
    let (adds, beside) = (c.form == Form::Stacked, c.beside.as_slice());
    html! {
        table aria-labelledby=(format!("h-{}", c.key)) {
            caption.sr-only { (tr(c.title)) }
            thead { tr {
                th scope="col" { (tr("Period")) }
                @for s in &c.series { th.{"c-" (s.key)} scope="col" { (tr(s.name)) } }
                @if adds { th scope="col" { (tr("Total")) } }
                @for (name, _) in beside { th scope="col" { (tr(name)) } }
            } }
            tbody { @for (i, start) in t.starts.iter().enumerate() { tr data-at=(*start as i64) {
                th scope="row" { (t.name(i)) }
                @for s in &c.series { td.num { (c.unit.exact(s.values[i])) } }
                @if adds { td.num { (c.unit.exact(Some(c.total(i)))) } }
                @for (_, numbers) in beside { td.num { (number(numbers[i])) } }
            } } }
            @if let Some(limit) = c.limit { tfoot { tr { th scope="row" { (tr("Limit now")) } td.num colspan=(c.series.len()) { (c.unit.exact(Some(limit))) } } } }
        }
    }
}
