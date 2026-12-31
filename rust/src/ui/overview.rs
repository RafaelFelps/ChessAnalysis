//! Visão geral do perfil: a nota, de onde ela vem, a evolução do rating e por onde começar.
use dioxus::prelude::*;
use shakmaty::Color;
use std::{f64::consts::TAU, rc::Rc};

use super::{
    Heading, PhaseBar, Pill,
    board::{Arrow, Board, RED},
    components::{button::*, card::*, progress::Progress},
    date,
    profile::{MUTED, move_label},
    profile_state::ProfileState,
    state::State,
    time_class,
};
use crate::{
    analysis::fixed,
    game::from_fen,
    profile::{Example, Level, PHASES, RatingPoint, Report, Skill, Theme, Week},
};

/// Nome, peça, fundo e cor do texto
const fn look(level: Level) -> (&'static str, &'static str, &'static str, &'static str) {
    match level {
        Level::Bronze => ("Bronze", "/pieces/wP.svg", "#e0a070,#a8622f", "#2a1404"),
        Level::Silver => ("Prata", "/pieces/wN.svg", "#e4e7ea,#9aa1a8", "#1d2024"),
        Level::Gold => ("Ouro", "/pieces/wR.svg", "#f6cf57,#d09a14", "#2a1d00"),
        Level::Platinum => ("Platina", "/pieces/wQ.svg", "#bfeee6,#5fb3a8", "#06231f"),
        Level::Diamond => ("Diamante", "/pieces/wK.svg", "#c9dcff,#7a8ff0", "#0b1230"),
    }
}

/// Com sinal: "+40", "−12", "0"
fn signed(n: i64) -> String {
    match n {
        0 => "0".into(),
        n if n > 0 => format!("+{n}"),
        n => format!("−{}", -n),
    }
}

#[component]
pub fn OverviewTab(report: Rc<Report>) -> Element {
    let ProfileState { overview, open, .. } = use_context();
    let overview = overview.read();
    let Some(o) = overview.as_ref() else { return rsx! {} };
    let week = open.read().as_ref().and_then(|s| s.plan.first().cloned());
    let style = &report.style;
    rsx! {
        if let Some(score) = o.score { Hero { score, skills: o.skills.clone(), strengths: o.strengths.clone(), weaknesses: o.weaknesses.clone() } }
        Heading { "De onde vem a sua nota" }
        Skills { skills: o.skills.clone() }
        if !o.ratings.is_empty() { RatingCard { ratings: o.ratings.clone() } }
        div { class: "mt-3 grid grid-cols-1 gap-3 md:grid-cols-2",
            if !o.accuracy.is_empty() { AccuracyCard { values: o.accuracy.clone(), step: o.accuracy_step } }
            Card { class: "gap-0 px-4 py-3.5",
                h3 { class: "mb-2 text-[15px] font-bold", "Precisão por fase" }
                div { class: "grid gap-2",
                    for (label, acc) in PHASES.into_iter().zip(report.phases) {
                        if let Some(acc) = acc { PhaseBar { key: "{label}", label, pct: acc, value: format!("{}%", fixed(acc, 0)) } }
                    }
                }
                h3 { class: "mt-4 mb-2 text-[15px] font-bold", "Aproveitamento por cor" }
                div { class: "grid gap-2",
                    for (label, s) in [("Brancas", &style.white), ("Pretas", &style.black)] {
                        if s.games > 0 { PhaseBar { key: "{label}", label, pct: f64::from(s.score), value: format!("{}%", s.score) } }
                    }
                }
            }
            if let Some(game) = o.costliest.clone() { CostliestCard { game } }
            if let Some(week) = week { StartCard { week } }
        }
    }
}

#[component]
fn Hero(score: u32, skills: Vec<Skill>, strengths: Vec<String>, weaknesses: Vec<String>) -> Element {
    let (name, piece, colors, ink) = look(Level::of(score));
    let next = Level::next(score).map(|(level, n)| {
        format!("{} {n} {} para {}.", if n == 1 { "Falta" } else { "Faltam" }, if n == 1 { "ponto" } else { "pontos" }, look(level).0)
    });
    let lost = |s: &Skill| s.value.map_or(0.0, |v| (100.0 - v) * f64::from(s.weight));
    let worst = skills.iter().max_by(|a, b| lost(a).total_cmp(&lost(b))).filter(|s| lost(s) > 0.0);
    let round = TAU * 62.0;
    rsx! {
        Card { class: "grid grid-cols-1 items-center justify-items-center gap-6 px-6 py-5 sm:grid-cols-[160px_1fr] sm:justify-items-stretch",
            div { class: "relative size-40", role: "img", "aria-label": "Nota {score} de 100",
                svg { class: "size-full -rotate-90", view_box: "0 0 148 148", fill: "none", stroke_width: "12",
                    circle { cx: "74", cy: "74", r: "62", stroke: "var(--secondary)" }
                    if score > 0 { circle { cx: "74", cy: "74", r: "62", stroke: "var(--primary)", stroke_linecap: "round", stroke_dasharray: "{round * f64::from(score) / 100.0} {round}" } }
                }
                div { class: "absolute inset-0 flex flex-col items-center justify-center",
                    b { class: "text-5xl leading-none tabular-nums", "{score}" }
                    span { class: "mt-1 {MUTED}", "de 100" }
                }
            }
            div { class: "w-full",
                span {
                    class: "inline-flex items-center gap-1.5 rounded-full py-0.5 pr-3.5 pl-1.5 text-[12.5px] font-bold tracking-wide uppercase",
                    style: "background:linear-gradient(100deg,{colors});color:{ink}",
                    title: "Bronze até 39, Prata 40 a 59, Ouro 60 a 74, Platina 75 a 89, Diamante a partir de 90",
                    img { class: "size-6", src: piece, alt: "" }
                    "Nível {name}"
                }
                h3 { class: "mt-2 text-[22px] font-bold", "Sua nota é {score}" }
                p { class: MUTED,
                    if let Some(next) = next { "{next} " }
                    if let Some(s) = worst { "O que mais segura a sua nota: {s.name.to_lowercase()}." }
                }
                div { class: "mt-3.5 grid gap-x-5 gap-y-3 sm:grid-cols-2",
                    Points { title: "Pontos fortes", good: true, items: strengths }
                    Points { title: "Pontos fracos", good: false, items: weaknesses }
                }
            }
        }
    }
}

#[component]
fn Points(title: &'static str, good: bool, items: Vec<String>) -> Element {
    if items.is_empty() {
        return rsx! {};
    }
    rsx! {
        div {
            h4 { class: if good { "mb-1 text-[13px] font-bold text-primary" } else { "mb-1 text-[13px] font-bold text-bad" }, "{title}" }
            ul { class: "grid gap-1.5",
                for text in items {
                    li { key: "{text}", class: if good { "border-l-[3px] border-primary py-0.5 pl-2.5 text-[13px]" } else { "border-l-[3px] border-bad py-0.5 pl-2.5 text-[13px]" }, "{text}" }
                }
            }
        }
    }
}

#[component]
fn Skills(skills: Vec<Skill>) -> Element {
    let mut known: Vec<(f64, &str)> = skills.iter().filter_map(|s| Some((s.value?, s.name))).collect();
    known.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (worst, best) = match known[..] {
        [low, .., high] if high.0 > low.0 => (low.1, high.1),
        _ => ("", ""),
    };
    rsx! {
        Card { class: "gap-0 px-4 py-1",
            for s in skills.iter() {
                div { key: "{s.name}", class: "grid grid-cols-[1fr_auto] items-center gap-x-5 gap-y-1.5 border-b py-3 md:grid-cols-[290px_1fr_60px_52px]",
                    div {
                        b { class: "text-[15px]", "{s.name}" }
                        if s.name == best { span { class: "ml-2 rounded border border-current px-1.5 py-px text-[10px] font-bold text-primary uppercase", "Ponto forte" } }
                        if s.name == worst { span { class: "ml-2 rounded border border-current px-1.5 py-px text-[10px] font-bold text-bad uppercase", "Ponto fraco" } }
                        p { class: MUTED, "{s.about}" }
                    }
                    div { class: "col-span-full row-start-2 md:col-span-1 md:row-start-auto",
                        Progress { class: "mb-1.5 bg-secondary", value: s.value.unwrap_or(0.0), max: 100.0 }
                        p { class: MUTED, "{s.fact}" }
                    }
                    small { class: "hidden text-right text-muted-foreground md:block", if s.value.is_some() { "vale {s.weight}%" } }
                    strong { class: "text-right text-2xl tabular-nums", {s.value.map_or("—".into(), |v| fixed(v, 0))} }
                }
            }
            p { class: "py-2.5 {MUTED}",
                "A nota soma as cinco habilidades, cada uma com o seu peso. Se as suas partidas não permitem medir uma delas, ela fica de fora. Níveis: Bronze até 39, Prata 40 a 59, Ouro 60 a 74, Platina 75 a 89, Diamante a partir de 90. Erro grave é o lance que perde 10 pontos ou mais de chance de vitória, segundo o Stockfish."
            }
        }
    }
}

// ---------- rating ----------

/// Limites do eixo e distância entre as linhas de grade, de 3 a 6 linhas
fn axis(low: f64, high: f64) -> (f64, f64, f64) {
    let step = [10.0, 25.0, 50.0, 100.0, 200.0, 500.0].into_iter().find(|s| (high - low) / s <= 3.0).unwrap_or(1000.0);
    let bottom = (low / step).floor() * step;
    (bottom, ((high / step).ceil() * step).max(bottom + step), step)
}

#[component]
fn RatingCard(ratings: Vec<(String, Vec<RatingPoint>)>) -> Element {
    let (profile, state) = (use_context::<ProfileState>(), use_context::<State>());
    let mut chosen = use_signal(|| 0);
    let mut hover = use_signal(|| None::<usize>);
    let mut width = use_signal(|| 1.0);
    let Some((_, points)) = ratings.get(chosen()) else { return rsx! {} };
    let points = Rc::new(points.clone());
    let last = points.len() - 1;
    let ends = points.iter().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.rating), m.1.max(p.rating)));
    let (bottom, top, step) = axis(ends.0, ends.1);
    let x = move |i: usize| i as f64 / last as f64 * 100.0;
    let y = move |r: f64| (top - r) / (top - bottom) * 100.0;
    let line: String = points.iter().enumerate().map(|(i, p)| format!("{},{} ", x(i), y(p.rating))).collect();
    let lines = ((top - bottom) / step).round() as usize;
    let under = move |e: &MouseEvent| (((e.element_coordinates().x / width() * last as f64).round()) as usize).min(last);
    let change = (points[last].rating - points[0].rating) as i64;
    let numbers = [
        (points[last].rating.to_string(), "na última partida", ""),
        (signed(change), "no período", if change < 0 { "text-bad" } else { "text-primary" }),
        (ends.1.to_string(), "maior", ""),
        (ends.0.to_string(), "menor", ""),
    ];
    rsx! {
        Card { class: "mt-3 gap-0 px-4 py-3.5",
            div { class: "mb-3 flex flex-wrap items-start justify-between gap-x-6 gap-y-2",
                div {
                    h3 { class: "text-[15px] font-bold", "Evolução do rating" }
                    p { class: MUTED, "Rating em cada partida analisada. Passe o mouse para ver a partida e clique para abri-la." }
                    if ratings.len() > 1 {
                        div { class: "mt-2 flex flex-wrap gap-1.5",
                            for (i, (class, list)) in ratings.iter().enumerate() {
                                Pill { key: "{class}", active: chosen() == i, onclick: move |_| { hover.set(None); chosen.set(i) }, "{time_class(class)} " small { class: "font-normal opacity-75", "{list.len()}" } }
                            }
                        }
                    }
                }
                div { class: "flex gap-6 text-right",
                    for (value, label, color) in numbers {
                        div { key: "{label}", b { class: "text-[19px] leading-tight tabular-nums {color}", "{value}" } p { class: MUTED, "{label}" } }
                    }
                }
            }
            div { class: "grid grid-cols-[auto_1fr] gap-x-2",
                div { class: "relative w-9 text-right text-[11px] text-muted-foreground tabular-nums",
                    for k in 0..=lines { span { key: "{k}", class: "absolute right-0 -translate-y-1/2", style: "top:{100.0 - k as f64 / lines as f64 * 100.0}%", "{bottom + step * k as f64}" } }
                }
                div {
                    class: "relative h-36 cursor-pointer",
                    "aria-label": "Gráfico do rating: clique para abrir a partida",
                    onmousemove: move |e| {
                        let i = Some(under(&e));
                        if *hover.peek() != i {
                            hover.set(i);
                        }
                    },
                    onmouseleave: move |_| hover.set(None),
                    onresize: move |e| if let Ok(size) = e.get_border_box_size() { width.set(size.width) },
                    onclick: { let points = points.clone(); move |e: MouseEvent| profile.open_game(state, &points[under(&e)].url, usize::MAX) },
                    for k in 0..=lines { span { key: "{k}", class: "pointer-events-none absolute inset-x-0 h-px bg-border", style: "top:{k as f64 / lines as f64 * 100.0}%" } }
                    svg { class: "pointer-events-none relative block size-full overflow-visible", view_box: "0 0 100 100", preserve_aspect_ratio: "none",
                        polygon { points: "0,100 {line}100,100", fill: "var(--primary)", opacity: "0.14" }
                        polyline { points: "{line}", fill: "none", stroke: "var(--primary)", stroke_width: "2.5", stroke_linejoin: "round", "vector-effect": "non-scaling-stroke" }
                    }
                    if let Some((i, p)) = hover().and_then(|i| Some((i, points.get(i)?))) {
                        span { class: "pointer-events-none absolute inset-y-0 w-px bg-muted-foreground", style: "left:{x(i)}%" }
                        span { class: "pointer-events-none absolute size-3 -translate-1/2 rounded-full border-2 border-card bg-primary", style: "left:{x(i)}%;top:{y(p.rating)}%" }
                        span {
                            class: "pointer-events-none absolute -top-2 rounded-md bg-foreground px-2 py-0.5 text-xs whitespace-nowrap text-background",
                            // do lado com mais espaço
                            style: if x(i) < 50.0 { "left:calc({x(i)}% + 10px)" } else { "right:calc({100.0 - x(i)}% + 10px)" },
                            b { "{p.rating}" } " · vs {p.opponent} · {date(p.end_time, true)}"
                        }
                    }
                }
            }
            div { class: "mt-1.5 ml-11 flex justify-between text-[11px] text-muted-foreground",
                span { {date(points[0].end_time, true)} }
                span { {date(points[last].end_time, true)} }
            }
        }
    }
}

// ---------- os outros cartões ----------

#[component]
fn AccuracyCard(values: Vec<f64>, step: usize) -> Element {
    let ends = values.iter().fold((f64::MAX, f64::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
    let last = values.len() - 1;
    // folga de 10% nos lados e nunca menos de 10 pontos de altura, para não exagerar diferenças pequenas
    let (middle, height) = ((ends.0 + ends.1) / 2.0, (ends.1 - ends.0).max(10.0));
    let dots: Vec<(f64, f64, String)> = values
        .iter()
        .enumerate()
        .map(|(i, v)| (10.0 + 80.0 * i as f64 / last.max(1) as f64, 55.0 - 60.0 * (v - middle) / height, fixed(*v, 1).replace('.', ",")))
        .collect();
    let below = |i: usize| [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter_map(|k| values.get(k)).all(|v| *v > values[i]);
    let line: String = dots.iter().map(|(x, y, _)| format!("{x},{y} ")).collect();
    rsx! {
        Card { class: "gap-0 px-4 py-3.5",
            h3 { class: "text-[15px] font-bold", "Evolução da precisão" }
            p { class: MUTED, "Média a cada {step} partidas, da mais antiga à mais nova" }
            div { class: "relative mt-2 min-h-32 flex-1",
                svg { class: "absolute inset-0 size-full", view_box: "0 0 100 100", preserve_aspect_ratio: "none",
                    polyline { points: "{line}", fill: "none", stroke: "var(--primary)", stroke_width: "3", stroke_linejoin: "round", "vector-effect": "non-scaling-stroke" }
                }
                for (i, (x, y, label)) in dots.iter().enumerate() {
                    span { key: "{i}", class: "absolute size-2.5 -translate-1/2 rounded-full bg-primary", style: "left:{x}%;top:{y}%",
                        // embaixo quando a linha vem de cima, para não passar pelo número
                        b { class: "absolute left-1/2 -translate-x-1/2 text-xs tabular-nums", class: if below(i) { "top-3" } else { "bottom-3" }, "{label}" }
                    }
                }
            }
        }
    }
}

#[component]
fn CostliestCard(game: Example) -> Element {
    let (profile, state) = (use_context::<ProfileState>(), use_context::<State>());
    let Some(e) = game.error.clone() else { return rsx! {} };
    let Some(pos) = from_fen(&e.fen) else { return rsx! {} };
    let reply = e.refutation.as_ref().map(|r| format!(" e veio {r}")).unwrap_or_default();
    let mate = if e.theme == Theme::MissMate { ", com mate forçado" } else { "" };
    rsx! {
        Card { class: "flex-row flex-wrap gap-4 px-4 py-3.5",
            div { class: "size-44 flex-none [&_.coord]:hidden", Board { pos, flipped: e.color == Color::Black.char(), arrows: Vec::from_iter(Arrow::from_uci(&e.uci, RED)) } }
            div { class: "min-w-44 flex-1",
                p { class: MUTED, "Seu lance mais caro" }
                h3 { class: "mt-0.5 mb-1.5 text-lg font-bold", span { class: "text-bad", "{move_label(e.move_number, e.color, &e.san)}" } "{reply}" }
                p { class: MUTED,
                    "Contra {game.opponent}, a sua chance de vitória foi de {fixed(e.w_before, 0)}% para {fixed(e.w_after, 0)}%."
                    if let Some(best) = &e.best_san { " O melhor era " b { class: "text-foreground", "{best}" } "{mate}." }
                }
                Button { class: "mt-2.5", variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| profile.open_game(state, &game.url, e.ply + 1), "Ver na partida" }
            }
        }
    }
}

#[component]
fn StartCard(week: Week) -> Element {
    let ProfileState { mut tab, .. } = use_context();
    rsx! {
        Card { class: "gap-0 px-4 py-3.5",
            p { class: MUTED, "Por onde começar" }
            h3 { class: "mt-0.5 mb-1.5 text-lg font-bold", {week.title.split_once(": ").map_or(week.title.as_str(), |t| t.1)} }
            p { class: MUTED, "{week.why} É a primeira semana do seu plano." }
            p { class: "mt-2 text-[13px]", b { "Hábito: " } "{week.habit}" }
            div { Button { class: "mt-2.5", variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| tab.set("plan".into()), "Ver plano de 30 dias" } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eixo_do_rating_cobre_os_dados() {
        assert_eq!(axis(1736.0, 1777.0), (1725.0, 1800.0, 25.0));
        assert_eq!(axis(1500.0, 1500.0), (1500.0, 1510.0, 10.0));
        assert_eq!(axis(900.0, 1890.0), (500.0, 2000.0, 500.0));
    }
}
