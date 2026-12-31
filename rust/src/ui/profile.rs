//! Aba Perfil: escolha das partidas e as cinco abas do relatório.
use dioxus::prelude::*;
use shakmaty::{CastlingMode, Chess, fen::Fen};

use super::{
    Heading, Headline, PhaseBar, SiteChoice,
    board::{Arrow, Board, GREEN, RED},
    components::{button::*, card::*, checkbox::Checkbox, collapsible::*, icons::*, input::*, progress::Progress, table::*, tabs::*},
    date, plural, site_name, time_class,
};
use crate::{
    analysis::fixed,
    profile::{Example, GameError, Opening, Puzzle, Report, Saved, Week},
    sources::Site,
};

const MUTED: &str = "text-[13px] text-muted-foreground";
const ROW: &str = "w-full cursor-pointer rounded-lg bg-secondary px-2.5 py-2 text-left text-sm transition-colors hover:bg-accent";

fn classes(list: &[String]) -> String {
    list.iter().map(|c| time_class(c)).collect::<Vec<_>>().join(" + ")
}

// ---------- escolha das partidas ----------

#[component]
pub fn Setup(onopen: EventHandler<()>) -> Element {
    let site = use_signal(Site::default);
    let mut speeds = use_signal(|| [true, true, true]);
    let mut running = use_signal(|| false);
    rsx! {
        div { class: "mx-auto max-w-[720px]",
            p { class: "mb-3 rounded-lg border-l-4 border-l-[#f0c02e] bg-secondary px-3 py-2.5 text-sm", "Esta aba ainda mostra dados de exemplo. A análise do seu perfil entra na fase 7." }
            h1 { class: "mt-3 mb-2 text-[28px] leading-tight font-bold", "Análise de perfil" }
            p { class: "text-muted-foreground",
                "Analisa suas últimas partidas nos ritmos que você escolher e mostra por que você perde, quais erros repete, seu estilo de jogo, um plano de 30 dias e puzzles tirados dos seus próprios erros."
            }
            div { class: "mt-5", SiteChoice { site } }
            div { class: "mt-3.5 mb-4 flex gap-2",
                Input { class: "h-12 bg-card md:text-base", placeholder: "Seu nick", value: "exemplo", disabled: running() }
                Button { class: "h-12 px-5 text-[15px] font-bold", disabled: running(), "Continuar" }
            }
            if running() {
                Card { class: "gap-2 p-4",
                    div { class: "flex items-center justify-between gap-3",
                        span { class: "text-muted-foreground", "Analisando partidas: 18 de 50 · cerca de 40 s restantes" }
                        Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| running.set(false), "Parar" }
                    }
                    Progress { class: "bg-background", value: 18.0, max: 50.0 }
                    p { class: MUTED, "Você pode parar quando quiser: as partidas já analisadas ficam salvas e não são refeitas." }
                }
            } else {
                Card { class: "gap-4 p-4",
                    div { role: "group", "aria-label": "Quais ritmos analisar?",
                        p { class: "mb-2 font-semibold", "Quais ritmos analisar?" }
                        div { class: "flex flex-wrap gap-2",
                            for (i, (name, n)) in [("Bullet", "864"), ("Blitz", "2.479"), ("Rápida", "717")].into_iter().enumerate() {
                                super::Pill { key: "{name}", active: speeds()[i], onclick: move |_| { let on = speeds()[i]; speeds.write()[i] = !on; }, span { "{name} " small { class: "font-normal opacity-75", "{n}" } } }
                            }
                        }
                    }
                    Choice { legend: "Quantas partidas?", options: &["Últimas 50", "Últimas 100", "Últimas 300"], start: 2 }
                    Choice { legend: "Profundidade", options: &["Rápida", "Normal", "Profunda"], start: 1 }
                    div { Button { class: "h-11 px-5 text-[15px] font-bold", onclick: move |_| running.set(true), "Analisar perfil" } }
                    p { class: MUTED,
                        "Com mais de um ritmo marcado, são as últimas partidas somando todos eles. A primeira análise leva alguns minutos; as próximas só avaliam as partidas novas."
                    }
                }
                Heading { "Análises salvas" }
                div { class: "flex gap-1.5",
                    button { r#type: "button", class: ROW, onclick: move |_| onopen.call(()),
                        b { "exemplo" } " · chess.com · Bullet + Blitz + Rápida"
                        small { class: "block text-muted-foreground", "50 partidas · 30 de dez. de 2026" }
                    }
                    Button { class: "h-auto", variant: ButtonVariant::Outline, size: ButtonSize::Sm, "Apagar" }
                }
            }
        }
    }
}

#[component]
fn Choice(legend: &'static str, options: &'static [&'static str], start: usize) -> Element {
    let mut chosen = use_signal(|| start);
    rsx! {
        div { role: "group", "aria-label": legend,
            p { class: "mb-2 font-semibold", "{legend}" }
            div { class: "flex flex-wrap gap-2",
                for (i, o) in options.iter().enumerate() { super::Pill { key: "{o}", active: chosen() == i, onclick: move |_| chosen.set(i), "{o}" } }
            }
        }
    }
}

// ---------- relatório ----------

const TABS: [(&str, &str); 5] = [
    ("losses", "Derrotas"),
    ("errors", "Erros repetidos"),
    ("style", "Estilo de jogo"),
    ("plan", "Plano de 30 dias"),
    ("puzzles", "Puzzles"),
];

/// `onopen`: endereço da partida e lance em que ela abre
#[component]
pub fn ProfileReport(report: Report, saved: Saved, onnew: EventHandler<()>, onopen: EventHandler<(String, usize)>) -> Element {
    use_context_provider(|| Open(onopen));
    let r = &report;
    let puzzle = use_signal(|| 0usize);
    rsx! {
        div { class: "mx-auto max-w-[1080px]",
            p { class: "mb-3 rounded-lg border-l-4 border-l-[#f0c02e] bg-secondary px-3 py-2.5 text-sm", "Esta aba ainda mostra dados de exemplo. A análise do seu perfil entra na fase 7." }
            div { class: "flex items-start justify-between gap-3",
                div {
                    h2 { class: "text-[22px] font-bold", "{saved.username} " span { class: "{MUTED} font-normal", "· {site_name(&saved.platform)} · {classes(&saved.classes)}" } }
                    p { class: MUTED, "{date(r.from, false)} a {date(r.to, false)}" if saved.failed > 0 { " · {saved.failed} partida(s) não puderam ser lidas" } }
                }
                div { class: "flex gap-1.5",
                    Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| onnew.call(()), "Nova análise" }
                    Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, title: "Apaga este relatório, o plano de 30 dias e o progresso dos puzzles", "Apagar análise" }
                }
            }
            div { class: "my-3.5 grid grid-cols-[repeat(auto-fit,minmax(130px,1fr))] gap-2",
                Stat { value: r.games.to_string(), if r.games == 1 { "partida" } else { "partidas" } }
                Stat { value: r.wins.to_string(), if r.wins == 1 { "vitória" } else { "vitórias" } }
                Stat { value: r.losses.to_string(), if r.losses == 1 { "derrota" } else { "derrotas" } }
                Stat { value: r.draws.to_string(), if r.draws == 1 { "empate" } else { "empates" } }
                Stat { value: r.accuracy.map_or("—".into(), |a| fixed(a, 1)), "precisão média" }
            }
            Tabs { default_value: "losses",
                TabsList { class: "mb-1.5 w-full border-b group-data-[orientation=Horizontal]/tabs:h-10", variant: TabsVariant::Line,
                    for (value, label) in TABS {
                        TabsTrigger { key: "{value}", value, class: "after:bottom-[-1px]! after:h-[3px]! after:bg-primary", "{label}" }
                    }
                }
                TabsContent { value: "losses", Losses { report: report.clone() } }
                TabsContent { value: "errors", Errors { report: report.clone() } }
                TabsContent { value: "style", StyleTab { report: report.clone() } }
                TabsContent { value: "plan", Plan { saved: saved.clone(), puzzle } }
                TabsContent { value: "puzzles", Puzzles { saved: saved.clone(), index: puzzle } }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Open(EventHandler<(String, usize)>);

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

fn move_label(number: u32, color: char, san: &str) -> String {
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
    let Open(open) = use_context();
    let shown = examples.len();
    rsx! {
        div { class: "grid gap-1.5",
            for (i, Example { g, e }) in examples.into_iter().enumerate() {
                button {
                    key: "{i}",
                    r#type: "button",
                    class: ROW,
                    onclick: { let target = (g.url.clone(), e.as_ref().map_or(usize::MAX, |e| e.ply + 1)); move |_| open.call(target.clone()) },
                    b { "vs {g.opponent}" }
                    small { class: "text-muted-foreground", " {time_class(&g.time_class)} · {date(g.end_time, false)}" }
                    span { class: "block",
                        match &e {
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
fn Losses(report: Report) -> Element {
    let l = report.loss_report;
    let max = l.causes.iter().map(|c| c.count).max().unwrap_or(0);
    let by_phase = [("Abertura", l.by_phase.opening), ("Meio-jogo", l.by_phase.middlegame), ("Final", l.by_phase.endgame)];
    let phase_max = by_phase.iter().map(|p| p.1).max().unwrap_or(0).max(1) as f64;
    rsx! {
        Headline { "{l.headline}" }
        if l.total > 0 {
            Heading { "Por que você perdeu" }
            p { class: "mb-2 {MUTED}", "Cada derrota conta em uma causa só. Clique para ver as partidas. \"Posição ganha\" é 75% ou mais de chance de vitória segundo o Stockfish." }
            for c in l.causes {
                BarRow { key: "{c.label}", label: rsx! { "{c.label}" }, n: c.count, max, note: format!("{}% das derrotas", fixed(100.0 * c.count as f64 / l.total as f64, 0)),
                    GameLinks { total: c.count, examples: c.examples, losses: true }
                }
            }
            Heading { "Como as derrotas terminaram" }
            p { for (i, e) in l.endings.iter().enumerate() { if i > 0 { " · " } b { "{e.n}" } " {e.label}" } }
            if l.had_won > 0 { p { class: "mt-2", "Em " b { "{l.had_won}" } " das {l.total} derrotas você teve posição ganha em algum momento." } }
            if l.decided > 0 {
                Heading { "Em que fase veio o erro decisivo" }
                div { class: "grid max-w-[560px] gap-2",
                    for (label, n) in by_phase { PhaseBar { key: "{label}", label, pct: 100.0 * n as f64 / phase_max, value: n.to_string() } }
                }
                p { class: "mt-2 {MUTED}", "Erro decisivo é o último erro grave cometido quando a partida ainda estava em jogo. {l.decided} de {l.total} derrotas têm um." }
            }
            if let Some(t) = report.time.filter(|t| t.errors > 0) {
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

fn position(fen: &str) -> Option<Chess> {
    fen.parse::<Fen>().ok()?.into_position(CastlingMode::Standard).ok()
}

#[component]
fn Errors(report: Report) -> Element {
    let mut themes = report.themes;
    // prefere um tipo de erro concreto
    let Some(top) = themes.iter().find(|t| !t.broad && t.decisive > 0).or(themes.first()).cloned() else {
        return rsx! { Headline { "Nenhum erro grave nesse período." } };
    };
    themes.sort_by_key(|t| std::cmp::Reverse((t.count, t.decisive)));
    let max = themes[0].count;
    let moves_max = report.moves.iter().map(|m| m.games).max().unwrap_or(0);
    let decided = |n| if n == 1 { "decidiu 1 derrota".into() } else { format!("decidiu {n} derrotas") };
    rsx! {
        Headline { "O erro que mais custa partidas: {top.label.to_lowercase()}, que {decided(top.decisive)}." }
        Heading { "Tipos de erro, do mais frequente ao menos frequente" }
        p { class: "mb-2 {MUTED}", "O número é a quantidade de erros graves (10 pontos ou mais de chance de vitória perdidos). \"Outros erros\" são os que não perdem material nem levam a mate direto." }
        for t in themes {
            BarRow { key: "{t.label}", label: rsx! { "{t.label}" }, n: t.count, max, note: format!("{} · em {}", decided(t.decisive), plural(t.games, "partida", "partidas")),
                p { class: "mb-2 rounded-lg bg-secondary px-3 py-2 text-sm", "{t.tip}" }
                GameLinks { total: t.count, examples: t.examples }
            }
        }
        Heading { "O mesmo erro na mesma posição" }
        if report.repeated.is_empty() {
            p { class: "text-muted-foreground", "Você não repetiu nenhum erro exatamente na mesma posição." }
        } else {
            p { class: "mb-2 {MUTED}", "Vermelho é o lance que você repete; verde é o melhor." }
            div { class: "grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-3.5",
                for p in report.repeated {
                    Card { key: "{p.fen}{p.uci}", class: "gap-2 rounded-lg p-3",
                        if let Some(pos) = position(&p.fen) {
                            div { class: "flex",
                                Board { pos, flipped: p.color == 'b', arrows: [(&p.uci, RED), (&p.best_uci, GREEN)].into_iter().filter_map(|(u, c)| Arrow::from_uci(u, c)).collect::<Vec<_>>() }
                            }
                        }
                        p { class: "text-sm",
                            b { {move_label(p.move_number, p.color, &p.san)} }
                            " em {p.count} partidas, {plural(p.losses, \"derrota\", \"derrotas\")}. O melhor é " b { {p.best_san.unwrap_or("?".into())} } "."
                        }
                        p { class: MUTED, "{p.opening}" }
                    }
                }
            }
        }
        if !report.moves.is_empty() {
            Heading { "Lances que mais dão errado" }
            p { class: "mb-2 {MUTED}", "O mesmo lance jogado como erro grave em partidas diferentes." }
            for m in report.moves {
                BarRow {
                    key: "{m.color}{m.san}",
                    label: rsx! { span { "{m.san} " small { class: "font-normal text-muted-foreground", if m.color == 'w' { "de brancas" } else { "de pretas" } } } },
                    n: m.games,
                    max: moves_max,
                    note: plural(m.losses, "derrota", "derrotas"),
                    GameLinks { total: m.examples.len(), examples: m.examples }
                }
            }
        }
    }
}

#[component]
fn StyleTab(report: Report) -> Element {
    let s = report.style;
    rsx! {
        Headline { "{s.name}" }
        if s.axes.is_empty() {
            p { class: "mt-3 text-muted-foreground", "São necessárias pelo menos 5 partidas com 12 lances ou mais para medir o estilo." }
        } else {
            div { class: "mt-5 mb-2 grid max-w-[720px] gap-3.5",
                for a in s.axes {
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
        ul { class: "my-3 list-disc space-y-1 pl-5", for n in s.notes { li { key: "{n}", "{n}" } } }
        div { class: "my-3.5 grid grid-cols-[repeat(auto-fit,minmax(130px,1fr))] gap-2",
            if let Some(c) = s.conversion { Stat { value: format!("{c}%"), "das {s.ahead} partidas com vantagem decisiva viraram vitória" } }
            if let Some(c) = s.resilience { Stat { value: format!("{c}%"), "das {s.behind} posições quase perdidas foram salvas" } }
            Stat { value: format!("{}%", s.white.score), "dos pontos de brancas ({s.white.games} partidas)" }
            Stat { value: format!("{}%", s.black.score), "dos pontos de pretas ({s.black.games} partidas)" }
        }
        Heading { "Precisão por fase" }
        div { class: "grid max-w-[560px] gap-2",
            for p in report.phases {
                if let Some(acc) = p.accuracy {
                    PhaseBar { key: "{p.key}", label: match p.key.as_str() { "opening" => "Abertura", "middlegame" => "Meio-jogo", _ => "Final" }, pct: acc, value: format!("{}%", fixed(acc, 0)) }
                }
            }
        }
        Heading { "Aberturas" }
        p { class: "mb-2 {MUTED}", "Pontos: vitória vale 1 e empate vale meio." }
        div { class: "grid grid-cols-[repeat(auto-fit,minmax(280px,1fr))] gap-6",
            OpeningTable { title: "De brancas", list: s.openings.w }
            OpeningTable { title: "De pretas", list: s.openings.b }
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
                        TableRow { TableHead { class: "h-8 px-1 text-xs", "Abertura" } TableHead { class: "h-8 px-1 text-right text-xs", "Partidas" } TableHead { class: "h-8 px-1 text-right text-xs", "Pontos" } }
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
fn Plan(saved: Saved, puzzle: Signal<usize>) -> Element {
    let TabsCtx { mut active } = use_context();
    let onpuzzle = move |i| {
        puzzle.set(i);
        active.set("puzzles".into());
    };
    let days = use_signal(|| saved.progress.days.clone());
    let total: usize = saved.plan.iter().map(|w| w.days.len()).sum();
    // abre a semana do primeiro dia pendente
    let open = use_hook(|| saved.plan.iter().position(|w| w.days.iter().any(|d| !days.peek().contains(&d.n))));
    rsx! {
        Headline { "{days.read().len()} de {total} dias concluídos" }
        p { class: "my-2 {MUTED}", "Cerca de 30 a 45 minutos por dia. As três primeiras semanas atacam o que mais custou partidas para você, nessa ordem. Uma nova análise nos mesmos ritmos gera um plano novo." }
        for (i, week) in saved.plan.iter().cloned().enumerate() {
            WeekCard { key: "{i}", week, open: open == Some(i), days, saved: saved.clone(), onpuzzle }
        }
    }
}

#[component]
fn WeekCard(week: Week, open: bool, days: Signal<Vec<u32>>, saved: Saved, onpuzzle: EventHandler<usize>) -> Element {
    rsx! {
        Collapsible { class: "group/week mb-2 rounded-lg border bg-card", default_open: open,
            CollapsibleTrigger { class: "flex w-full cursor-pointer items-center gap-2 rounded-lg px-3.5 py-3 text-left transition-colors hover:bg-secondary",
                ChevronRight { class: "size-4 flex-none text-muted-foreground transition-transform group-data-[state=open]/week:rotate-90" }
                span { b { class: "text-[15px]", "{week.title}" } span { class: "block {MUTED}", "{week.why}" } }
            }
            CollapsibleContent { class: "overflow-hidden px-3.5",
                p { class: "mb-2 rounded-lg bg-secondary px-3 py-2 text-sm", b { "Hábito: " } "{week.habit}" }
                for d in week.days {
                    {
                        let n = d.n;
                        let done = days.read().contains(&n);
                        let puzzle = d.puzzle.as_ref().and_then(|id| Some((saved.puzzles.iter().position(|p| p.id == *id)?, saved.progress.puzzles.get(id).is_some_and(|r| r == "ok"))));
                        rsx! {
                            div { key: "{n}", class: "border-t py-2.5",
                                label { class: "flex w-fit cursor-pointer items-center gap-2",
                                    Checkbox { class: "border-muted-foreground", checked: done, aria_label: "Dia {n} concluído", on_change: move |on| if on { days.write().push(n) } else { days.write().retain(|x| *x != n) } }
                                    b { "Dia {n}" }
                                }
                                ul { class: if done { "my-1 list-disc pl-11 text-muted-foreground" } else { "my-1 list-disc pl-11" }, for t in d.tasks { li { key: "{t}", "{t}" } } }
                                if let Some((i, ok)) = puzzle {
                                    Button { class: "ml-6", variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| onpuzzle.call(i), "Puzzle {i + 1}" if ok { " (resolvido)" } }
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
fn Puzzles(saved: Saved, index: Signal<usize>) -> Element {
    // 0: tentando; 1: solução à mostra. Acertar e errar entram com a lógica, na fase 7
    let mut solved = use_signal(|| false);
    let list = &saved.puzzles;
    let Some(p) = list.get(index()).cloned() else {
        return rsx! { Headline { "Não achei erros com resposta clara para montar puzzles. Analise mais partidas." } };
    };
    let count = list.len();
    let ok = list.iter().filter(|p| saved.progress.puzzles.get(&p.id).is_some_and(|r| r == "ok")).count();
    let arrows: Vec<Arrow> =
        if solved() { p.accepted.first().and_then(|u| Arrow::from_uci(u, GREEN)).into_iter().collect() } else { vec![] };
    rsx! {
        div { class: "grid grid-cols-[min(600px,max(320px,calc(100vh-310px)))_minmax(0,1fr)] items-start gap-6 max-[900px]:grid-cols-1",
            div { class: "flex", if let Some(pos) = position(&p.fen) { Board { key: "{p.id}", pos, flipped: p.color == 'b', arrows, onmove: move |_| solved.set(true) } } }
            Card { class: "gap-0 p-3.5",
                p { class: "mb-2 {MUTED}", "{ok} de {count} resolvidos" }
                div { class: "grid grid-cols-[repeat(auto-fill,minmax(36px,1fr))] gap-1.5",
                    for (i, x) in list.iter().enumerate() { PuzzleButton { key: "{i}", n: i + 1, result: saved.progress.puzzles.get(&x.id).cloned(), active: i == index(), onclick: move |_| { index.set(i); solved.set(false) } } }
                }
                Heading { "Puzzle {index() + 1}: " if p.color == 'w' { "brancas" } else { "pretas" } " jogam" }
                p { "Lance {p.move_number} contra {p.opponent}, {date(p.end_time, false)}. Você errou aqui. Qual é o melhor lance?" }
                if solved() { Solution { puzzle: p } }
                div { class: "mt-3.5 flex flex-wrap gap-2",
                    if solved() {
                        Button { onclick: move |_| { index.set((index() + 1) % count); solved.set(false) }, "Próximo" }
                        Button { variant: ButtonVariant::Outline, onclick: move |_| solved.set(false), "Refazer" }
                        Button { variant: ButtonVariant::Outline, "Ver na partida" }
                    } else {
                        Button { variant: ButtonVariant::Outline, onclick: move |_| solved.set(true), "Mostrar solução" }
                    }
                }
            }
        }
    }
}

#[component]
fn PuzzleButton(n: usize, result: Option<String>, active: bool, onclick: EventHandler<MouseEvent>) -> Element {
    let (tone, title) = match result.as_deref() {
        Some("ok") => ("bg-[#5d8a33] text-white hover:bg-[#5d8a33]/80", "Resolvido"),
        Some(_) => ("bg-[#7a2f2c] text-white hover:bg-[#7a2f2c]/80", "Errou ou viu a solução"),
        None => ("", "Ainda não tentou"),
    };
    let border = if active { "border-foreground" } else { "border-transparent" };
    rsx! { Button { class: "h-8 w-full border-2 px-0 text-[13px] {tone} {border}", variant: ButtonVariant::Secondary, title, onclick, "{n}" } }
}

#[component]
fn Solution(puzzle: Puzzle) -> Element {
    let p = puzzle;
    rsx! {
        div { class: "my-3 rounded-lg border-l-4 border-l-muted-foreground bg-secondary px-3 py-2.5 font-semibold", "O melhor era {p.best_san}." }
        p { b { "Tema: " } "{p.theme}" }
        p { class: "mt-1.5", b { "Linha: " } {p.line.join(" ")} }
        p { class: "mt-1.5 text-muted-foreground",
            "Na partida você jogou {p.played_san}"
            if let Some(r) = p.refutation { ", que permite {r}" }
            ", e perdeu {fixed(p.loss, 0)} pontos de chance de vitória."
        }
        p { class: "mt-2.5 rounded-lg bg-secondary px-3 py-2", "{p.tip}" }
    }
}
