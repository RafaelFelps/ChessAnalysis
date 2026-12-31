//! Aba Perfil: escolha das partidas e as abas do relatório.
use dioxus::prelude::*;
use shakmaty::{CastlingMode, Move};
use std::{cmp::Reverse, rc::Rc};

use super::{
    ConfirmButton, Heading, Headline, PhaseBar, SiteChoice,
    board::{Arrow, Board, GREEN, RED, toggle_mark},
    components::{button::*, card::*, checkbox::Checkbox, collapsible::*, icons::*, input::*, progress::Progress, table::*, tabs::*},
    date,
    overview::{LineCard, OverviewTab},
    plural,
    profile_state::{AMOUNTS, Choice, PUZZLES, Player, ProfileState},
    state::{State, last_nick},
    time_class,
    training::{Goal, TrainingState},
};
use crate::{
    analysis::fixed,
    game::{Ply, from_fen},
    profile::{AGAIN, Change, Day, Example, GameError, MIN_NEW, Opening, PHASES, PastPlan, Puzzle, REDO, Report},
    training::drill,
};

pub const MUTED: &str = "text-[13px] text-muted-foreground";
const DELETE: &str = "Apaga o relatório, o plano, o histórico dos planos e o progresso dos puzzles";
const ROW: &str = "w-full cursor-pointer rounded-lg bg-secondary px-2.5 py-2 text-left text-sm transition-colors hover:bg-accent";

fn classes(list: &[String]) -> String {
    list.iter().map(|c| time_class(c)).collect::<Vec<_>>().join(" + ")
}

// ---------- escolha das partidas ----------

#[component]
pub fn Setup() -> Element {
    let profile = use_context::<ProfileState>();
    let ProfileState { site, player, job, list, error, .. } = profile;
    // como na busca de partidas: o que é digitado nunca volta para o campo
    let mut saved = use_signal(String::new);
    let mut typed = use_signal(String::new);
    let mut busy = use_signal(|| false);
    use_effect(move || {
        let nick = last_nick(site());
        saved.set(nick.clone());
        typed.set(nick);
    });
    let nick = move || typed.read().trim().to_lowercase();
    // a escolha some se o nick ou o site mudar
    let found = player().filter(|p| p.site == site() && p.nick == nick());
    let find = move |e: FormEvent| {
        e.prevent_default();
        if !nick().is_empty() && !busy() && job.peek().is_none() {
            // sem isto, o campo volta ao nick antigo quando a tela muda depois da busca
            saved.set(typed.peek().clone());
            busy.set(true);
            spawn(async move {
                profile.find(site(), nick()).await;
                busy.set(false);
            });
        }
    };
    rsx! {
        div { class: "mx-auto max-w-[720px]",
            h1 { class: "mt-3 mb-2 text-[28px] leading-tight font-bold", "Análise de perfil" }
            p { class: "text-muted-foreground",
                "Analisa suas últimas partidas nos ritmos que você escolher e mostra por que você perde, quais erros repete, seu estilo de jogo, um plano de 7 dias e puzzles tirados dos seus próprios erros."
            }
            div { class: "mt-5", SiteChoice { site } }
            form { class: "mt-3.5 mb-4 flex gap-2", onsubmit: find,
                Input { class: "h-12 bg-card md:text-base", placeholder: "Seu nick no {site().name()}", required: true, value: saved(), disabled: job.read().is_some(), oninput: move |e: FormEvent| typed.set(e.value()) }
                Button { class: "h-12 px-5 text-[15px] font-bold", button_type: "submit", disabled: busy() || job.read().is_some(), if busy() { "Buscando…" } else { "Continuar" } }
            }
            if !error.read().is_empty() { p { class: "mb-4 text-bad", role: "alert", "{error}" } }
            if let Some(job) = job() {
                Card { class: "gap-2 p-4",
                    div { class: "flex items-center justify-between gap-3",
                        span { class: "text-muted-foreground tabular-nums", "{job.text}" }
                        Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| profile.stop(), "Parar" }
                    }
                    Progress { class: "bg-background", value: job.done as f64, max: job.total as f64 }
                    p { class: MUTED, "Você pode parar quando quiser: as partidas já analisadas ficam salvas e não são refeitas." }
                }
            } else {
                if let Some(player) = found { Options { key: "{player.site.key()}{player.nick}", player } }
                if !list.read().is_empty() {
                    Heading { "Análises salvas" }
                    for r in list() {
                        {
                            let (id, open_id) = (r.id(), r.id());
                            rsx! {
                                div { key: "{r.id()}", class: "mb-1.5 flex gap-1.5",
                                    button { r#type: "button", class: ROW, onclick: move |_| profile.open_saved(&open_id),
                                        b { "{r.username}" } " · {r.site.name()} · {classes(&r.classes)}"
                                        small { class: "block text-muted-foreground", {plural(r.games, "partida", "partidas")} " · {date(r.created_at, false)}" }
                                    }
                                    ConfirmButton { class: "h-auto", label: "Apagar", title: DELETE, onconfirm: move |()| profile.delete(&id) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Options(player: Player) -> Element {
    let profile = use_context::<ProfileState>();
    let ProfileState { classes: mut chosen, max, depth, .. } = profile;
    let counts = player.counts.clone();
    rsx! {
        Card { class: "gap-4 p-4",
            div { role: "group", "aria-label": "Quais ritmos analisar?",
                p { class: "mb-2 font-semibold", "Quais ritmos analisar?" }
                div { class: "flex flex-wrap gap-2",
                    for (key, n) in counts.clone() {
                        super::Pill {
                            key: "{key}",
                            active: chosen.read().contains(&key),
                            onclick: move |_| {
                                let mut list = chosen.write();
                                if list.contains(&key) { list.retain(|k| *k != key) } else { list.push(key) }
                            },
                            span { "{time_class(key)} " small { class: "font-normal opacity-75", {thousands(n)} } }
                        }
                    }
                }
            }
            Choices { legend: "Quantas partidas?", options: AMOUNTS, value: max }
            Choices { legend: "Profundidade", options: &[("Rápida (12)", 12), ("Normal (16)", 16), ("Profunda (20)", 20)], value: depth }
            div {
                Button {
                    class: "h-11 px-5 text-[15px] font-bold",
                    onclick: move |_| {
                        let classes = counts.iter().map(|c| c.0).filter(|k| chosen.peek().contains(k)).collect();
                        profile.start(Choice { player: player.clone(), classes, max: max(), depth: depth() as u32 });
                    },
                    "Analisar perfil"
                }
            }
            p { class: MUTED,
                "A profundidade daqui vale só para a análise de perfil. São muitas partidas de uma vez: quanto maior a profundidade, mais ela demora. Com mais de um ritmo marcado, são as últimas partidas somando todos eles. A primeira análise leva alguns minutos; as próximas só avaliam as partidas novas."
            }
        }
    }
}

#[component]
fn Choices(legend: &'static str, options: &'static [(&'static str, usize)], value: Signal<usize>) -> Element {
    rsx! {
        div { role: "group", "aria-label": legend,
            p { class: "mb-2 font-semibold", "{legend}" }
            div { class: "flex flex-wrap gap-2",
                for (label, v) in options { super::Pill { key: "{label}", active: value() == *v, onclick: move |_| value.set(*v), "{label}" } }
            }
        }
    }
}

/// 2479 vira "2.479"
fn thousands(n: u64) -> String {
    if n < 1000 { n.to_string() } else { format!("{}.{:03}", thousands(n / 1000), n % 1000) }
}

// ---------- relatório ----------

const TABS: [(&str, &str); 6] = [
    ("overview", "Visão geral"),
    ("losses", "Derrotas"),
    ("errors", "Erros repetidos"),
    ("style", "Estilo de jogo"),
    ("plan", "Plano de 7 dias"),
    ("puzzles", "Puzzles"),
];

#[component]
pub fn ProfileReport(report: Rc<Report>) -> Element {
    let profile = use_context::<ProfileState>();
    let r = &report;
    let open = profile.open.read();
    let Some(saved) = open.as_ref() else { return rsx! {} };
    let id = saved.id();
    rsx! {
        div { class: "mx-auto max-w-[1080px]",
            div { class: "flex items-start justify-between gap-3",
                div {
                    Button { class: "mb-3", variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| profile.close(), ArrowLeft {} "Sair da análise" }
                    h2 { class: "text-[22px] font-bold", "{saved.username} " span { class: "{MUTED} font-normal", "· {saved.site.name()} · {classes(&saved.classes)}" } }
                    p { class: MUTED, "{date(r.from, false)} a {date(r.to, false)} · profundidade {saved.depth}" if saved.failed > 0 { " · {saved.failed} partida(s) não puderam ser lidas" } }
                }
                ConfirmButton { label: "Apagar análise", title: DELETE, onconfirm: move |()| { profile.delete(&id); profile.close() } }
            }
            div { class: "my-3.5 grid grid-cols-[repeat(auto-fit,minmax(130px,1fr))] gap-2",
                Stat { value: r.games.to_string(), if r.games == 1 { "partida" } else { "partidas" } }
                Stat { value: r.wins.to_string(), if r.wins == 1 { "vitória" } else { "vitórias" } }
                Stat { value: r.losses.to_string(), if r.losses == 1 { "derrota" } else { "derrotas" } }
                Stat { value: r.draws.to_string(), if r.draws == 1 { "empate" } else { "empates" } }
                Stat { value: r.accuracy.map_or("—".into(), |a| fixed(a, 1).replace('.', ",")), "precisão média" }
            }
            Tabs { active: profile.tab,
                TabsList { class: "mb-1.5 w-full border-b group-data-[orientation=Horizontal]/tabs:h-10", variant: TabsVariant::Line,
                    for (value, label) in TABS {
                        TabsTrigger { key: "{value}", value, class: "after:bottom-[-1px]! after:h-[3px]! after:bg-primary", "{label}" }
                    }
                }
                TabsContent { value: "overview", OverviewTab { report: report.clone() } }
                TabsContent { value: "losses", Losses { report: report.clone() } }
                TabsContent { value: "errors", Errors { report: report.clone() } }
                TabsContent { value: "style", StyleTab { report: report.clone() } }
                TabsContent { value: "plan", Plan {} }
                TabsContent { value: "puzzles", Puzzles {} }
            }
        }
    }
}

#[component]
fn Stat(value: String, children: Element) -> Element {
    rsx! {
        Card { class: "gap-0 rounded-lg px-3.5 py-2.5",
            b { class: "block text-2xl leading-tight", "{value}" }
            span { class: MUTED, {children} }
        }
    }
}

/// Barra com rótulo e valor que abre a lista de partidas
#[component]
fn BarRow(label: Element, n: usize, max: usize, note: String, children: Element) -> Element {
    rsx! {
        Collapsible { class: "group/bar mb-1.5 rounded-lg border bg-card",
            CollapsibleTrigger { class: "grid w-full cursor-pointer grid-cols-[1fr_auto] gap-x-3 gap-y-1 rounded-lg px-3.5 py-2.5 text-left transition-colors hover:bg-secondary",
                span { class: "flex items-center gap-1.5 text-[15px] font-semibold",
                    ChevronRight { class: "size-4 text-muted-foreground transition-transform group-data-[state=open]/bar:rotate-90" }
                    {label}
                }
                b { class: "text-[17px]", "{n}" }
                span { class: "col-span-full", Progress { class: "bg-background", value: n as f64, max: max.max(1) as f64 } }
                span { class: "col-span-full {MUTED}", "{note}" }
            }
            CollapsibleContent { class: "overflow-hidden px-3.5 group-data-[state=open]/bar:pb-3", {children} }
        }
    }
}

pub fn move_label(number: u32, color: char, san: &str) -> String {
    format!("{number}{} {san}", if color == 'w' { "." } else { "..." })
}

fn error_text(e: &GameError) -> String {
    format!(
        "{} (melhor: {}) · chance de vitória de {}% para {}%",
        move_label(e.move_number, e.color, &e.san),
        e.best_san.as_deref().unwrap_or("?"),
        fixed(e.w_before, 0),
        fixed(e.w_after, 0)
    )
}

/// Lista de partidas clicáveis. `total`: quantas existem, se a lista foi cortada
#[component]
fn GameLinks(examples: Vec<Example>, total: usize, #[props(default)] losses: bool) -> Element {
    let (profile, state) = (use_context::<ProfileState>(), use_context::<State>());
    let shown = examples.len();
    rsx! {
        div { class: "grid gap-1.5",
            for (i, g) in examples.into_iter().enumerate() {
                button {
                    key: "{i}",
                    r#type: "button",
                    class: ROW,
                    // sem um erro para mostrar, abre no fim
                    onclick: { let (url, at) = (g.url.clone(), g.error.as_ref().map_or(usize::MAX, |e| e.ply + 1)); move |_| profile.open_game(state, &url, at) },
                    b { "vs {g.opponent}" }
                    small { class: "text-muted-foreground", " {time_class(&g.time_class)} · {date(g.end_time, false)}" }
                    span { class: "block",
                        match &g.error {
                            Some(e) if losses => format!("Decidiu: {}", error_text(e)),
                            Some(e) => error_text(e),
                            None => format!("Posição final: {}% de chance de vitória", fixed(g.final_win, 0)),
                        }
                    }
                }
            }
        }
        if total > shown { p { class: "mt-1.5 {MUTED}", "Mostrando {shown} de {total}." } }
    }
}

#[component]
fn Losses(report: Rc<Report>) -> Element {
    let l = &report.loss_report;
    let max = l.causes.iter().map(|c| c.count).max().unwrap_or(0);
    let decided: usize = l.by_phase.iter().sum();
    let phase_max = l.by_phase.into_iter().max().unwrap_or(0).max(1) as f64;
    rsx! {
        Headline { "{l.headline}" }
        if l.total > 0 {
            Heading { "Por que você perdeu" }
            p { class: "mb-2 {MUTED}", "Cada derrota conta em uma causa só. Clique para ver as partidas. \"Posição ganha\" é 75% ou mais de chance de vitória segundo o Stockfish." }
            for c in l.causes.clone() {
                BarRow { key: "{c.label}", label: rsx! { "{c.label}" }, n: c.count, max, note: format!("{}% das derrotas", fixed(100.0 * c.count as f64 / l.total as f64, 0)),
                    GameLinks { total: c.count, examples: c.examples, losses: true }
                }
            }
            Heading { "Como as derrotas terminaram" }
            p { for (i, (label, n)) in l.endings.iter().enumerate() { if i > 0 { " · " } b { "{n}" } " {label}" } }
            if l.had_won > 0 { p { class: "mt-2", "Em " b { "{l.had_won}" } " das {l.total} derrotas você teve posição ganha em algum momento." } }
            if decided > 0 {
                Heading { "Em que fase veio o erro decisivo" }
                div { class: "grid max-w-[560px] gap-2",
                    for (label, n) in PHASES.into_iter().zip(l.by_phase) { PhaseBar { key: "{label}", label, pct: 100.0 * n as f64 / phase_max, value: n.to_string() } }
                }
                p { class: "mt-2 {MUTED}", "Erro decisivo é o último erro grave cometido quando a partida ainda estava em jogo. {decided} de {l.total} derrotas têm um." }
            }
            if let Some(t) = report.time.as_ref().filter(|t| t.errors > 0) {
                Heading { "O relógio nos seus erros" }
                ul { class: "list-disc space-y-1 pl-5",
                    if let (Some(low), Some(ok)) = (t.low_rate, t.ok_rate) {
                        li { "Com pouco tempo você erra feio em " b { "{fixed(low, 1)}%" } " dos lances, contra " b { "{fixed(ok, 1)}%" } " com tempo normal." }
                    }
                    li { b { "{t.low}" } " de {t.errors} erros graves foram com o relógio no fim." }
                    if t.rushed > 0 { li { b { "{t.rushed}" } " foram lances apressados: jogados rápido demais, com tempo sobrando." } }
                }
            }
        }
    }
}

#[component]
fn Errors(report: Rc<Report>) -> Element {
    let mut themes = report.themes.clone();
    // prefere um tipo de erro concreto
    let Some(top) = themes.iter().find(|t| !t.theme.is_broad() && t.decisive > 0).or(themes.first()).cloned() else {
        return rsx! { Headline { "Nenhum erro grave nesse período." } };
    };
    themes.sort_by_key(|t| Reverse((t.count, t.decisive)));
    let max = themes[0].count;
    let moves_max = report.moves.iter().map(|m| m.games).max().unwrap_or(0);
    let decided = |n| if n == 1 { "decidiu 1 derrota".into() } else { format!("decidiu {n} derrotas") };
    rsx! {
        Headline { "O erro que mais custa partidas: {top.theme.text().0.to_lowercase()}, que {decided(top.decisive)}." }
        Heading { "Tipos de erro, do mais frequente ao menos frequente" }
        p { class: "mb-2 {MUTED}", "O número é a quantidade de erros graves (10 pontos ou mais de chance de vitória perdidos). \"Outros erros\" são os que não perdem material nem levam a mate direto." }
        for t in themes {
            BarRow { key: "{t.theme:?}", label: rsx! { {t.theme.text().0} }, n: t.count, max, note: format!("{} · em {}", decided(t.decisive), plural(t.games, "partida", "partidas")),
                p { class: "mb-2 rounded-lg bg-secondary px-3 py-2 text-sm", {t.theme.text().1} }
                GameLinks { total: t.count, examples: t.examples }
            }
        }
        Heading { "O mesmo erro na mesma posição" }
        if report.repeated.is_empty() {
            p { class: "text-muted-foreground", "Você não repetiu nenhum erro exatamente na mesma posição." }
        } else {
            p { class: "mb-2 {MUTED}", "Vermelho é o lance que você repete; verde é o melhor." }
            div { class: "grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-3.5",
                for p in report.repeated.clone() {
                    Card { key: "{p.error.fen}{p.error.uci}", class: "gap-2 rounded-lg p-3",
                        if let Some(pos) = from_fen(&p.error.fen) {
                            div { class: "flex",
                                Board { pos, flipped: p.error.color == 'b', arrows: [(Some(&p.error.uci), RED), (p.error.best_uci.as_ref(), GREEN)].into_iter().filter_map(|(u, c)| Arrow::from_uci(u?, c)).collect::<Vec<_>>() }
                            }
                        }
                        p { class: "text-sm",
                            b { {move_label(p.error.move_number, p.error.color, &p.error.san)} }
                            " em {p.count} partidas, {plural(p.losses, \"derrota\", \"derrotas\")}. O melhor é " b { {p.error.best_san.as_deref().unwrap_or("?")} } "."
                        }
                        p { class: MUTED, "{p.opening}" }
                    }
                }
            }
        }
        if !report.moves.is_empty() {
            Heading { "Lances que mais dão errado" }
            p { class: "mb-2 {MUTED}", "O mesmo lance jogado como erro grave em partidas diferentes." }
            for m in report.moves.clone() {
                BarRow {
                    key: "{m.color}{m.san}",
                    label: rsx! { span { "{m.san} " small { class: "font-normal text-muted-foreground", if m.color == 'w' { "de brancas" } else { "de pretas" } } } },
                    n: m.games,
                    max: moves_max,
                    note: plural(m.losses, "derrota", "derrotas"),
                    GameLinks { total: m.count, examples: m.examples }
                }
            }
        }
    }
}

#[component]
fn StyleTab(report: Rc<Report>) -> Element {
    let s = &report.style;
    rsx! {
        Headline { "{s.name}" }
        if s.axes.is_empty() {
            p { class: "mt-3 text-muted-foreground", "São necessárias pelo menos 5 partidas com 12 lances ou mais para medir o estilo." }
        } else {
            div { class: "mt-5 mb-2 grid max-w-[720px] gap-3.5",
                for a in &s.axes {
                    div { key: "{a.left}", class: "grid grid-cols-[130px_1fr_110px] items-center gap-3 text-sm",
                        span { class: "text-right", "{a.left}" }
                        span { class: "relative h-1.5 rounded-full bg-secondary",
                            span { class: "absolute top-[-5px] left-1/2 h-4 w-0.5 -translate-x-1/2 bg-muted-foreground" }
                            span { class: "absolute top-1/2 size-4 -translate-1/2 rounded-full border-2 border-background bg-primary", style: "left:{(50.0 + a.z * 18.0).clamp(3.0, 97.0)}%" }
                        }
                        span { "{a.right}" }
                    }
                }
            }
            p { class: MUTED, "O traço no meio é a média de jogadores do Lichess no mesmo ritmo." }
        }
        ul { class: "my-3 list-disc space-y-1 pl-5", for n in &s.notes { li { key: "{n}", "{n}" } } }
        div { class: "my-3.5 grid grid-cols-[repeat(auto-fit,minmax(130px,1fr))] gap-2",
            if let Some(c) = s.conversion { Stat { value: format!("{c}%"), "das {s.ahead} partidas com vantagem decisiva viraram vitória" } }
            if let Some(c) = s.resilience { Stat { value: format!("{c}%"), "das {s.behind} posições quase perdidas foram salvas" } }
            Stat { value: format!("{}%", s.white.score), "de aproveitamento de brancas ({s.white.games} partidas)" }
            Stat { value: format!("{}%", s.black.score), "de aproveitamento de pretas ({s.black.games} partidas)" }
        }
        Heading { "Precisão por fase" }
        div { class: "grid max-w-[560px] gap-2",
            for (label, acc) in PHASES.into_iter().zip(report.phases) {
                if let Some(acc) = acc { PhaseBar { key: "{label}", label, pct: acc, value: format!("{}%", fixed(acc, 0)) } }
            }
        }
        Heading { "Aberturas" }
        p { class: "mb-2 {MUTED}", "Aproveitamento é quanto você tirou das partidas: 100% é vencer todas, e um empate conta como meia vitória." }
        div { class: "grid grid-cols-[repeat(auto-fit,minmax(280px,1fr))] gap-6",
            OpeningTable { title: "De brancas", list: s.white_openings.clone() }
            OpeningTable { title: "De pretas", list: s.black_openings.clone() }
        }
    }
}

#[component]
fn OpeningTable(title: &'static str, list: Vec<Opening>) -> Element {
    let cell = "px-1 py-1.5 text-right tabular-nums";
    rsx! {
        div {
            h4 { class: "mb-1.5 font-bold", "{title}" }
            if list.is_empty() { p { class: "text-muted-foreground", "Poucas partidas para comparar." } }
            else {
                Table {
                    TableHeader { class: "static bg-transparent",
                        TableRow { TableHead { class: "h-8 px-1 text-xs", "Abertura" } TableHead { class: "h-8 px-1 text-right text-xs", "Partidas" } TableHead { class: "h-8 px-1 text-right text-xs", "Aproveitamento" } }
                    }
                    TableBody {
                        for o in list {
                            TableRow { key: "{o.name}", TableCell { class: "px-1 py-1.5", "{o.name}" } TableCell { class: cell, "{o.games}" } TableCell { class: cell, "{o.score}%" } }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Plan() -> Element {
    let ProfileState { open, .. } = use_context();
    let open = open.read();
    let Some(saved) = open.as_ref() else { return rsx! {} };
    let Some(week) = saved.plan.first().cloned() else { return rsx! {} };
    let scores: Vec<f64> =
        saved.past.first().and_then(|w| w.before).into_iter().chain(saved.past.iter().filter_map(|w| w.score)).map(f64::from).collect();
    let done = |n: u32| saved.progress.days.contains(&n);
    let current = week.days.iter().map(|d| d.n).find(|n| !done(*n));
    let number = saved.past.len() + 1;
    rsx! {
        if let Some(past) = saved.past.last() {
            div { class: "mb-3 grid grid-cols-1 gap-3 md:grid-cols-[1.35fr_1fr]",
                PlanResult { past: past.clone(), number: number - 1 }
                if scores.len() > 1 {
                    LineCard { title: "Sua evolução", note: "A nota inicial e, depois, a nota só das partidas novas de cada análise", values: scores[scores.len().saturating_sub(8)..].to_vec(), digits: 0 }
                }
            }
        }
        Card { class: "gap-0 px-4 py-3.5",
            div { class: "flex items-center justify-between gap-4",
                div {
                    span { class: "text-xs font-bold text-primary uppercase", "Plano {number}" }
                    h3 { class: "text-xl leading-tight font-bold", "{week.title}" }
                    p { class: "mt-0.5 {MUTED}", "{week.why} É o que mais custou partidas para você." }
                }
                div { class: "flex-none text-right",
                    b { class: "text-2xl tabular-nums", "{saved.progress.days.len()} de {week.days.len()}" }
                    p { class: MUTED, "dias concluídos" }
                }
            }
            div { class: "mt-3.5 grid grid-cols-7 gap-2", "aria-hidden": "true",
                for d in &week.days {
                    div {
                        key: "{d.n}",
                        class: "rounded-lg border py-2 text-center text-xs text-muted-foreground",
                        class: if done(d.n) { "border-transparent bg-primary/20" } else if current == Some(d.n) { "border-primary ring-1 ring-primary" },
                        "Dia"
                        b { class: if done(d.n) { "block text-[17px] leading-tight text-primary" } else { "block text-[17px] leading-tight text-foreground" }, "{d.n}" }
                    }
                }
            }
            p { class: "mt-3 rounded-lg bg-secondary px-3 py-2 text-sm", b { "Hábito do plano: " } "{week.habit}" }
        }
        p { class: "my-2.5 {MUTED}", "Cerca de 30 a 45 minutos por dia, sem data marcada: se você pular um dia, o plano espera. Analise de novo quando quiser: a evolução é medida nas partidas jogadas desde a última análise."
            if !saved.base_keys.is_empty() { b { class: "text-foreground", " Partidas novas até agora: {saved.pending}. Com {MIN_NEW}, saem o resultado e o próximo plano." } }
        }
        Card { class: "gap-0 py-0",
            // a chave muda com o dia atual: ao concluir um dia, ele fecha e o próximo abre; o 7 fica sempre à vista
            for d in week.days { DayRow { key: "{d.n}{current == Some(d.n)}", open: current == Some(d.n) || d.n == 7, day: d } }
        }
        if !saved.past.is_empty() {
            Heading { "Planos anteriores" }
            Card { class: "gap-0 px-4 py-1",
                for (i, w) in saved.past.iter().enumerate().rev() {
                    div { key: "{i}", class: "flex flex-wrap justify-between gap-x-4 border-b py-2.5 text-sm last:border-b-0",
                        span { b { "Plano {i + 1}" } " · {w.title} " span { class: "text-muted-foreground", "· {w.days} de 7 dias" } }
                        span { class: "text-muted-foreground tabular-nums",
                            {plural(w.games.0, "partida nova", "partidas novas")}
                            if let Some(score) = w.score { ", nota " b { class: "text-foreground", "{score}" } }
                        }
                    }
                }
            }
        }
    }
}

/// Cor de uma mudança: melhor, pior ou igual
const fn tone(better: Option<bool>) -> &'static str {
    match better {
        Some(true) => "text-primary",
        Some(false) => "text-bad",
        None => "text-muted-foreground",
    }
}

#[component]
fn PlanResult(past: PastPlan, number: usize) -> Element {
    let (new, before) = past.games;
    let show = |c: &Change, x: f64| format!("{}{}", fixed(x, 1).replace('.', ","), if c.percent { "%" } else { "" });
    let change = |c: &Change| {
        // a conta com os números que aparecem na tabela
        let shown = |x: f64| (x * 10.0).round() / 10.0;
        let d = shown(c.after) - shown(c.before);
        format!("{}{}", if d < 0.0 { "−" } else { "+" }, fixed(d.abs(), 1).replace('.', ","))
    };
    rsx! {
        Card { class: "gap-0 px-4 py-3.5",
            span { class: "text-xs font-bold text-primary uppercase", "Resultado do plano {number}" }
            h3 { class: "text-xl leading-tight font-bold", "{past.headline}" }
                p { class: "mt-0.5 {MUTED}", {plural(new, "partida nova", "partidas novas")} " contra as {before} da análise anterior." }
                Table { class: "mt-2",
                    TableHeader { class: "static bg-transparent",
                        TableRow { TableHead { class: "h-8" } for name in ["antes", "agora", "mudança"] { TableHead { key: "{name}", class: "h-8 text-right text-xs", "{name}" } } }
                    }
                    TableBody {
                        for c in &past.changes {
                            TableRow { key: "{c.label}",
                                TableCell { class: "px-1 py-2", "{c.label}" if c.focus { span { class: "ml-1.5 text-[11px] font-bold text-primary uppercase", "Foco" } } }
                                TableCell { class: "px-1 py-2 text-right tabular-nums", {show(c, c.before)} }
                                TableCell { class: "px-1 py-2 text-right tabular-nums", {show(c, c.after)} }
                                TableCell { class: "px-1 py-2 text-right font-bold tabular-nums {tone(c.better())}", {change(c)} }
                            }
                        }
                    }
                }
        }
    }
}

/// Aba do relatório em que a tarefa se faz
fn place(task: &str) -> Option<(&'static str, &'static str)> {
    if task.contains("Erros repetidos") {
        Some(("errors", "Ver erros repetidos"))
    } else if ["derrotas", "perdeu", "levou mate"].iter().any(|w| task.contains(w)) {
        Some(("losses", "Ver derrotas"))
    } else {
        None
    }
}

#[component]
fn DayRow(day: Day, open: bool) -> Element {
    let profile = use_context::<ProfileState>();
    let ProfileState { mut tab, mut puzzle, job, .. } = profile;
    let training = use_context::<TrainingState>();
    let current = profile.open.read();
    let Some(saved) = current.as_ref() else { return rsx! {} };
    let n = day.n;
    let mine = day.puzzle.as_ref().and_then(|id| saved.puzzles.iter().position(|p| p.id == *id));
    let tasks: Vec<String> = day.tasks.iter().cloned().chain(mine.map(|i| format!("Resolva o puzzle {} dos seus erros.", i + 1))).collect();
    let count = tasks.len();
    let done = saved.progress.days.contains(&n);
    let ready = (0..count).filter(|i| saved.progress.task_done(n, *i)).count();
    let redo = saved.to_redo();
    rsx! {
        Collapsible { class: "group/day border-b last:border-b-0", default_open: open,
            div { class: "flex items-center gap-2.5 pl-4",
                Checkbox { class: "border-muted-foreground", checked: done, aria_label: "Dia {n} concluído", on_change: move |on| profile.update(|s| s.progress.set_day(n, on)) }
                CollapsibleTrigger { class: "flex min-w-0 flex-1 cursor-pointer items-center gap-3 py-3 pr-4 text-left",
                    b { class: if done { "flex-none text-muted-foreground" } else { "flex-none" }, "Dia {n}" }
                    small { class: "min-w-0 flex-1 truncate text-right {MUTED}", if ready > 0 { "{ready} de {count} tarefas" } else { {tasks[0].clone()} } }
                    ChevronRight { class: "size-4 flex-none text-muted-foreground transition-transform group-data-[state=open]/day:rotate-90" }
                }
            }
            CollapsibleContent { class: "overflow-hidden px-4",
                ul { class: "grid gap-2.5 pb-3.5 pl-6.5",
                    for (i, t) in tasks.into_iter().enumerate() {
                        {
                            let ready = saved.progress.task_done(n, i);
                            let goal = drill(&t).map(|x| Goal {
                                report: (saved.id(), saved.created_at),
                                day: n,
                                task: (i, count),
                                topic: x.topic,
                                strict: x.strict,
                                solved: saved.progress.drills.get(&n).copied().unwrap_or(0),
                                count: x.count,
                                rating: (profile.rating)(),
                            });
                            let button = |label: String, act: EventHandler<()>| rsx! { Button { class: "ml-auto", variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| act.call(()), "{label}" } };
                            rsx! {
                                li { key: "{i}", class: "flex min-h-8 flex-wrap items-center gap-x-2.5 gap-y-1.5",
                                    Checkbox { class: "border-muted-foreground", checked: ready, aria_label: "{t}", on_change: move |on| profile.update(|s| s.progress.set_task(n, i, count, on)) }
                                    span { class: if ready { "min-w-0 flex-1 text-muted-foreground line-through" } else { "min-w-0 flex-1" }, "{t}" }
                                    if t == AGAIN {
                                        Button { size: ButtonSize::Sm, disabled: job.read().is_some(), onclick: move |_| profile.start_again(), "Analisar de novo" }
                                    } else if ready {
                                    } else if let Some(goal) = goal {
                                        Button {
                                            size: ButtonSize::Sm,
                                            onclick: { let goal = goal.clone(); move |_| training.start(goal.clone()) },
                                            "Resolver puzzles" if goal.solved > 0 { " ({goal.solved} de {goal.count})" }
                                        }
                                    } else if t == REDO {
                                        if redo > 0 {
                                            {button(format!("Refazer ({redo})"), EventHandler::new(move |()| { profile.show_redo(); tab.set("puzzles".into()) }))}
                                        }
                                    } else if let Some(k) = mine.filter(|_| i + 1 == count) {
                                        {button("Abrir puzzle".into(), EventHandler::new(move |()| { puzzle.set(k); tab.set("puzzles".into()) }))}
                                    } else if let Some((to, label)) = place(&t) {
                                        {button(label.into(), EventHandler::new(move |()| tab.set(to.into())))}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A tentativa em andamento num puzzle
#[derive(Clone, Default, PartialEq)]
enum Attempt {
    #[default]
    Playing,
    /// Um lance errado, em UCI e na notação comum
    Wrong(String, String),
    Right(Box<Ply>),
    Shown,
}

#[component]
fn Puzzles() -> Element {
    let ProfileState { puzzle, .. } = use_context();
    // a chave só recria o componente dentro de uma lista: cada puzzle começa do zero
    rsx! { for i in [puzzle()] { PuzzleBoard { key: "{i}", index: puzzle } } }
}

#[component]
fn PuzzleBoard(index: Signal<usize>) -> Element {
    let (profile, state) = (use_context::<ProfileState>(), use_context::<State>());
    let mut attempt = use_signal(Attempt::default);
    // só a primeira tentativa vale: quem errou antes de acertar fica marcado para revisar
    let mut failed = use_signal(|| false);
    let mut marks = use_signal(Vec::<Arrow>::new);
    let mut hint = use_signal(|| false);
    let open = profile.open.read();
    let Some(saved) = open.as_ref() else { return rsx! {} };
    let list = &saved.puzzles;
    let Some((p, pos)) = list.get(index()).and_then(|p| Some((p.clone(), from_fen(&p.fen)?))) else {
        return rsx! { Headline { "Não achei erros com resposta clara para montar puzzles. Analise mais partidas." } };
    };
    let count = list.len();
    let ok = list.iter().filter(|p| saved.progress.puzzles.get(&p.id) == Some(&true)).count();
    let mut mark = {
        let id = p.id.clone();
        move |right: bool| {
            if right && failed() {
                return;
            }
            failed.set(!right);
            profile.update(|s| {
                s.progress.puzzles.insert(id.clone(), right);
            });
        }
    };
    let onmove = {
        let (pos, accepted, task, mut mark) = (pos.clone(), p.accepted.clone(), p.id.clone(), mark.clone());
        move |m: Move| {
            marks.write().clear();
            hint.set(false);
            let ply = Ply::new(&pos, m, 0);
            // qualquer mate também resolve
            let right = accepted.contains(&m.to_uci(CastlingMode::Standard).to_string()) || ply.san.ends_with('#');
            if right {
                profile.solve_task(&task);
            }
            attempt.set(if right { Attempt::Right(Box::new(ply)) } else { Attempt::Wrong(ply.uci, ply.san) });
            mark(right);
        }
    };
    let now = attempt();
    let solved = matches!(now, Attempt::Right(_) | Attempt::Shown);
    let arrow = p.accepted.first().filter(|_| now == Attempt::Shown).and_then(|u| Arrow::from_uci(u, GREEN));
    let (shown, last) = match &now {
        Attempt::Right(ply) => (ply.after.clone(), Some((ply.from, ply.to))),
        _ => (pos, None),
    };
    let feedback = match &now {
        Attempt::Playing => None,
        Attempt::Wrong(uci, san) => {
            let why = match &p.refutation {
                _ if *uci != p.played_uci => " não é o melhor".into(),
                Some(r) => format!(" foi o que você jogou na partida, e a resposta é {r}"),
                None => " foi o que você jogou na partida".into(),
            };
            Some(("border-l-destructive", format!("{san}{why}. Tente de novo.")))
        }
        Attempt::Right(ply) => Some(("border-l-primary", format!("Certo! {}", ply.san))),
        Attempt::Shown => Some(("border-l-muted-foreground", format!("O melhor era {}.", p.best_san))),
    };
    let (url, at) = (p.url.clone(), p.ply + 1);
    rsx! {
        div { class: "grid grid-cols-[min(600px,max(320px,calc(100vh-310px)))_minmax(0,1fr)] items-start gap-6 max-[900px]:grid-cols-1",
            div { class: "flex",
                Board {
                    pos: shown,
                    flipped: p.color == 'b',
                    last,
                    arrows: Vec::from_iter(arrow),
                    animation: (state.animation)(),
                    marks: marks(),
                    hint: p.accepted.first().filter(|_| hint()).and_then(|u| Arrow::from_uci(u, GREEN)).map(|a| a.from),
                    onmark: move |m| toggle_mark(&mut marks.write(), m),
                    onmove: (!solved).then(|| EventHandler::new(onmove)),
                }
            }
            Card { class: "gap-0 p-3.5",
                p { class: "mb-2 {MUTED}", "{ok} de {count} resolvidos" if count < PUZZLES { ". Só {count} dos seus erros têm resposta clara o bastante para virar puzzle." } }
                div { class: "grid grid-cols-[repeat(auto-fill,minmax(36px,1fr))] gap-1.5",
                    for (i, x) in list.iter().enumerate() { PuzzleButton { key: "{i}", n: i + 1, result: saved.progress.puzzles.get(&x.id).copied(), active: i == index(), onclick: move |_| if i == index() { attempt.set(Attempt::Playing); failed.set(false) } else { index.set(i) } } }
                }
                Heading { "Puzzle {index() + 1}: " if p.color == 'w' { "brancas" } else { "pretas" } " jogam" }
                p { "Lance {p.move_number} contra {p.opponent}, {date(p.end_time, false)}. Você errou aqui. Qual é o melhor lance?" }
                if let Some((border, text)) = feedback { p { class: "my-3 rounded-lg border-l-4 bg-secondary px-3 py-2.5 font-semibold {border}", role: "status", "{text}" } }
                if solved { Solution { puzzle: p } }
                div { class: "mt-3.5 flex flex-wrap gap-2",
                    if solved {
                        Button { onclick: move |_| index.set((index() + 1) % count), "Próximo" }
                        Button { variant: ButtonVariant::Outline, onclick: move |_| { attempt.set(Attempt::Playing); failed.set(false) }, "Refazer" }
                        Button { variant: ButtonVariant::Outline, onclick: move |_| profile.open_game(state, &url, at), "Ver na partida" }
                    } else {
                        Button { variant: ButtonVariant::Outline, disabled: hint(), title: "Destaca a peça certa. O puzzle deixa de contar como acerto de primeira.", onclick: { let mut mark = mark.clone(); move |_| { hint.set(true); mark(false) } }, "Dica" }
                        Button { variant: ButtonVariant::Outline, onclick: move |_| { mark(false); hint.set(false); attempt.set(Attempt::Shown) }, "Mostrar solução" }
                    }
                }
            }
        }
    }
}

#[component]
fn PuzzleButton(n: usize, result: Option<bool>, active: bool, onclick: EventHandler<MouseEvent>) -> Element {
    let (tone, title) = match result {
        Some(true) => ("bg-[#5d8a33] text-white hover:bg-[#5d8a33]/80", "Resolvido"),
        Some(false) => ("bg-[#7a2f2c] text-white hover:bg-[#7a2f2c]/80", "Errou, pediu dica ou viu a solução"),
        None => ("", "Ainda não tentou"),
    };
    let border = if active { "border-foreground" } else { "border-transparent" };
    rsx! { Button { class: "h-8 w-full border-2 px-0 text-[13px] {tone} {border}", variant: ButtonVariant::Secondary, title, onclick, "{n}" } }
}

#[component]
fn Solution(puzzle: Puzzle) -> Element {
    let p = puzzle;
    let (theme, tip) = p.theme.text();
    rsx! {
        p { b { "Tema: " } "{theme}" }
        p { class: "mt-1.5", b { "Linha: " } {p.line.join(" ")} }
        p { class: "mt-1.5 text-muted-foreground",
            "Na partida você jogou {p.played_san}"
            if let Some(r) = p.refutation { ", que permite {r}" }
            ", e perdeu {fixed(p.loss, 0)} pontos de chance de vitória."
        }
        p { class: "mt-2.5 rounded-lg bg-secondary px-3 py-2", "{tip}" }
    }
}
