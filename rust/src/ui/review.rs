//! Tela da partida: tabuleiro, card do lance, Resumo e Lances.
use dioxus::prelude::*;
use shakmaty::Color;

use super::{
    ClassIcon, Dot, Heading, Headline, PhaseBar,
    board::{Arrow, Board, GREEN, RED},
    components::{button::*, card::*, icons::*, progress::Progress, table::*, tabs::*},
    moves::Moves,
    site_name,
    state::{Open, State, Status},
};
use crate::{
    analysis::{Class, Eval, Summary, estimate_rating, fixed, format_eval},
    game::{Game, Phase, Ply},
    insights::{build_insights, describe_move},
    lines::At,
    sources::{Outcome, RawGame, outcome_for},
};

/// A partida da aba. A chave do componente é o endereço dela, então cada aba tem o seu.
#[component]
pub fn Review(open: Open) -> Element {
    let state = use_context::<State>();
    let Open { raw, me, game, mut at, mut flipped, .. } = open;
    let raw = raw.read();
    let status = open.status.read();

    let g = game.read();
    let analysed = g.summary.is_some();
    let lines = open.lines.read();
    // lance atual, avaliação antes e depois dele e lance da partida onde o relógio está
    let ply = lines.ply(&g, at()).cloned();
    let eval = lines.eval(&g, at()).cloned();
    let best_eval = match at() {
        At::Game(k) => k.checked_sub(1).map(At::Game),
        At::Line(id, k) => k.checked_sub(1).map(|k| At::Line(id, k)),
    }
    .and_then(|before| lines.eval(&g, before).cloned());
    let base = lines.root(at());
    let line = if let At::Line(id, _) = at() { lines.get(id) } else { None };
    // um lance de variante que o motor ainda não avaliou
    let waiting = ply.clone().filter(|p| line.is_some() && p.judged.is_none());
    let pos = lines.position(&g, at()).clone();
    let shown = ply.clone().filter(|p| p.judged.is_some());
    let judged = shown.as_ref().and_then(|p| p.judged.as_ref());
    let arrows = match (judged, &best_eval) {
        (Some(j), Some(before)) if !j.is_best && !matches!(j.cls, Class::Brilliant | Class::Forced) => {
            before.best.as_deref().and_then(|b| Arrow::from_uci(b, GREEN)).into_iter().collect()
        }
        _ => vec![],
    };
    let top = if flipped() { Color::White } else { Color::Black };
    let nav = "w-full h-11";

    rsx! {
        div { id: "review", class: "grid grid-cols-[minmax(0,600px)_minmax(0,1fr)] items-start gap-6 max-[900px]:grid-cols-1",
            section { class: "sticky top-3 min-w-0 max-[900px]:static",
                PlayerBar { game, color: top, ply: base }
                div { class: "flex gap-2",
                    EvalBar { eval: eval.clone().or_else(|| best_eval.clone()), pending: eval.is_none() && line.is_some(), flipped: flipped() }
                    Board {
                        pos,
                        flipped: flipped(),
                        last: ply.as_ref().map(|p| (p.from, p.to)),
                        arrows,
                        badge: shown.as_ref().and_then(|p| Some((p.to, p.cls()?))),
                        animation: (state.animation)(),
                        marks: open.marks.read().get(&at()).cloned().unwrap_or_default(),
                        onmove: move |m| open.play(m),
                        onmark: move |m| open.mark(m),
                    }
                }
                PlayerBar { game, color: !top, ply: base }
                p { class: "mt-1.5 ml-[34px] text-xs text-muted-foreground", "Arraste ou clique numa peça para testar outro lance. Botão direito: marca a casa ou, arrastando, desenha uma seta. Shift, Ctrl e Alt mudam a cor." }
                div { class: "mt-2.5 ml-[34px] grid grid-cols-5 gap-1.5",
                    Button { class: nav, variant: ButtonVariant::Secondary, title: "Início (↑ ou Home)", aria_label: "Início", onclick: move |_| at.set(At::Game(0)), ChevronFirst {} }
                    Button { class: nav, variant: ButtonVariant::Secondary, title: "Anterior (←)", aria_label: "Anterior", onclick: move |_| open.step(false), ChevronLeft {} }
                    Button { class: nav, variant: ButtonVariant::Secondary, title: "Próximo (→)", aria_label: "Próximo", onclick: move |_| open.step(true), ChevronRight {} }
                    Button { class: nav, variant: ButtonVariant::Secondary, title: "Fim (↓ ou End)", aria_label: "Fim", onclick: move |_| open.go_to_end(), ChevronLast {} }
                    Button { class: nav, variant: ButtonVariant::Secondary, title: "Girar tabuleiro (X ou F)", aria_label: "Girar tabuleiro", onclick: move |_| flipped.toggle(), ArrowUpDown {} }
                }
            }
            Card { class: "gap-3 p-3.5",
                div { class: "flex flex-wrap items-center gap-2",
                    Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| state.show_games(), ArrowLeft {} "Partidas" }
                    Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, title: "Refaz a análise com a profundidade selecionada no topo", onclick: move |_| state.analyse(open),
                        RotateCw {} "Analisar novamente"
                    }
                    Button { class: "ml-auto px-0 text-[13px] font-normal text-muted-foreground", variant: ButtonVariant::Link, size: ButtonSize::Sm, href: raw.url.clone(),
                        "ver no {site_name(raw.platform.as_deref().unwrap_or(\"\"))}" ExternalLink {}
                    }
                }
                ProgressCard { open }
                if let Some(l) = line {
                    LineBox {
                        from: lines.ply(&g, l.origin).map_or("na posição inicial".into(), |p| format!("após {}", p.label())),
                        onback: move |()| at.set(At::Game(base)),
                        ondelete: { let id = l.id; move |()| open.delete_line(id) },
                    }
                }
                if let Some(p) = waiting {
                    div { class: "rounded-lg border-l-4 bg-secondary px-3.5 py-3",
                        b { "{p.label()} — lance válido" }
                        p { class: "mt-1.5 text-muted-foreground",
                            if open.lines_task.read().is_some() { "Avaliando com o Stockfish…" } else { "O Stockfish não conseguiu avaliar este lance. Jogue outro lance para tentar de novo." }
                        }
                    }
                }
                if let (Some(p), Some(ev)) = (shown, eval) { MoveCard { ply: p, eval: ev, before: best_eval } }
                Tabs { default_value: open.panel.peek().clone(),
                    RememberPanel { panel: open.panel }
                    TabsList { class: "w-full border-b", variant: TabsVariant::Line,
                        for (value, label) in [("summary", "Resumo"), ("moves", "Lances")] {
                            TabsTrigger { key: "{value}", value, class: "after:bottom-[-1px]! after:h-[3px]! after:bg-primary", "{label}" }
                        }
                    }
                    TabsContent { value: "summary",
                        if let (true, Status::Done { info, .. }) = (analysed, &*status) {
                            SummaryTab { game, raw: raw.clone(), me, outcome: outcome_for(&raw, &open.user.read()), info: info.clone(), at }
                        }
                    }
                    TabsContent { value: "moves",
                        Moves { open }
                    }
                }
            }
        }
    }
}

/// Guarda a aba do painel, para ela continuar a mesma ao trocar de partida e voltar
#[component]
fn RememberPanel(panel: Signal<String>) -> Element {
    let TabsCtx { mut active } = use_context();
    use_effect(move || panel.set(active()));
    // criar uma variante mostra a aba Lances
    use_effect(move || {
        if *active.peek() != panel() {
            active.set(panel());
        }
    });
    rsx! {}
}

#[component]
fn ProgressCard(open: Open) -> Element {
    let (text, bar) = match &*open.status.read() {
        Status::Done { .. } => return rsx! {},
        Status::Loading => ("Carregando o Stockfish…".to_string(), Some((0, 1))),
        Status::Running { done, total, depth, seconds_left } => {
            let left = seconds_left.map_or(String::new(), |s| format!(" · ~{s}s restantes"));
            (format!("Analisando posição {done} de {total} (profundidade {depth} · Stockfish 19){left}"), Some((*done, *total)))
        }
        Status::Stopped(why) => (why.clone(), None),
    };
    rsx! {
        div { class: "rounded-lg bg-secondary p-3",
            div { class: "flex items-center justify-between gap-3",
                span { class: "text-muted-foreground", role: "status", "{text}" }
                if bar.is_some() { Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| open.stop(), "Parar" } }
            }
            if let Some((done, total)) = bar {
                Progress { class: "mt-2 bg-background", value: done as f64, max: total as f64 }
                p { class: "mt-2 text-[13px] text-muted-foreground", "Pode trocar de aba ou abrir outra partida: a análise continua em segundo plano." }
            }
        }
    }
}

#[component]
fn PlayerBar(game: ReadSignal<Game>, color: Color, ply: usize) -> Element {
    let g = game.read();
    let header = |w: &str, b: &str| g.headers.get(color.fold_wb(w, b)).cloned().unwrap_or("?".into());
    // relógio depois do último lance desta cor
    let clock = g.plies[..ply].iter().rev().find(|p| p.color == color).and_then(|p| p.clock).or(g.base_time.filter(|b| *b > 0.0));
    rsx! {
        div { class: "flex items-center justify-between py-1.5 pr-0.5 pl-[34px] font-semibold",
            span { Dot { color } {header("White", "Black")} span { class: "ml-1.5 font-normal text-muted-foreground", "({header(\"WhiteElo\", \"BlackElo\")})" } }
            if let Some(s) = clock.filter(|_| g.time_class != "daily") {
                span { class: "rounded-md bg-card px-2.5 py-0.5 tabular-nums", {fmt_clock(s)} }
            }
        }
    }
}

#[component]
fn EvalBar(eval: Option<Eval>, pending: bool, flipped: bool) -> Element {
    let white = eval.as_ref().map_or(50.0, |e| e.win);
    let text = match &eval {
        _ if pending => "…".into(),
        Some(e) => format_eval(e).trim_start_matches(['+', '-']).to_string(),
        None => String::new(),
    };
    let ahead = white >= 50.0;
    // o texto fica do lado de quem está melhor, sobre a cor dele
    let place = if ahead == flipped { "top-1" } else { "bottom-1" };
    rsx! {
        div { class: "relative w-[26px] flex-none overflow-hidden rounded bg-[#403e3a]", role: "img", "aria-label": "Avaliação {text}",
            div { class: if flipped { "absolute inset-x-0 top-0 bg-[#f2f2f2] transition-[height] duration-300" } else { "absolute inset-x-0 bottom-0 bg-[#f2f2f2] transition-[height] duration-300" }, style: "height:{white}%" }
            span { class: "absolute inset-x-0 z-1 text-center text-[10px] font-bold {place}", style: if ahead { "color:#333" } else { "color:#f2f2f2" }, "{text}" }
        }
    }
}

/// De onde a variante sai e como voltar
#[component]
fn LineBox(from: String, onback: EventHandler<()>, ondelete: EventHandler<()>) -> Element {
    rsx! {
        div { class: "flex items-center gap-2 rounded-lg border-l-4 border-l-[#5c8bb0] bg-secondary px-3 py-2.5",
            b { class: "text-sm", "Variante" }
            span { class: "min-w-0 truncate text-xs text-muted-foreground", "{from}" }
            Button { class: "ml-auto", variant: ButtonVariant::Outline, size: ButtonSize::Sm, title: "Voltar à partida (Esc)", onclick: move |_| onback.call(()), "Voltar à partida" }
            Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, title: "Apagar esta variante e as que saem dela", onclick: move |_| ondelete.call(()), "Apagar" }
        }
    }
}

#[component]
fn MoveCard(ply: Ply, eval: Eval, before: Option<Eval>) -> Element {
    let Some(j) = &ply.judged else { return rsx! {} };
    let (label, _, color) = j.cls.look();
    let line = match (&j.brilliant, &before) {
        (Some(b), _) if !b.line.is_empty() => Some(format!("Ideia: {} {}", ply.san, b.line.join(" "))),
        (None, Some(before)) if !j.is_best && j.cls != Class::Forced && !j.best_line.is_empty() => {
            Some(format!("Melhor linha: {} ({})", j.best_line.join(" "), format_eval(before)))
        }
        _ => None,
    };
    rsx! {
        div { class: "rounded-lg border-l-4 bg-secondary px-3.5 py-3", style: "border-left-color:{color}",
            div { class: "flex items-center gap-2 font-bold",
                ClassIcon { cls: j.cls }
                span { style: "color:{color}", "{ply.label()} — {label}" }
                span { class: "ml-auto rounded-[5px] bg-background px-2 py-px text-[13px] tabular-nums", {format_eval(&eval)} }
            }
            p { class: "mt-1.5 text-[#d4d2cd]", {describe_move(&ply)} }
            if let Some(line) = line { p { class: "mt-1 text-[13px] text-muted-foreground", "{line}" } }
        }
    }
}

// ---------- Resumo ----------

#[component]
fn SummaryTab(game: ReadSignal<Game>, raw: RawGame, me: Color, outcome: Outcome, info: String, at: Signal<At>) -> Element {
    let g = game.read();
    let (Some(summary), Some(ins)) = (g.summary.as_ref(), build_insights(&g, me, outcome)) else { return rsx! {} };
    let opening = if g.opening.is_empty() { String::new() } else { format!(" · Abertura: {}", g.opening) };
    let go = move |index: usize| at.set(At::Game(index + 1));
    rsx! {
        div { class: "mb-3.5 grid grid-cols-2 gap-2.5",
            for c in Color::ALL {
                AccuracyCard {
                    color: c,
                    mine: c == me,
                    name: g.headers.get(c.fold_wb("White", "Black")).cloned().unwrap_or_default(),
                    elo: g.headers.get(c.fold_wb("WhiteElo", "BlackElo")).and_then(|e| e.parse().ok()),
                    summary: summary.get(c).clone(),
                    official: raw.accuracies.as_ref().and_then(|a| c.fold_wb(a.white, a.black))
                        .map(|a| format!("{} {}", site_name(raw.platform.as_deref().unwrap_or_default()), fixed(a, 1))),
                }
            }
        }
        EvalGraph { game, at }
        Headline { "{ins.headline}" }
        p { class: "mt-2 text-[13px] text-muted-foreground", "{ins.termination}{opening}" }
        p { class: "mt-0.5 text-[13px] text-muted-foreground", "Analisado com {info}" }
        if let Some((p, j)) = ins.turning_point.and_then(|i| Some((&g.plies[i], g.plies[i].judged.as_ref()?))) {
            Heading { "O ponto de virada" }
            Tip { title: format!("Lance {}", p.label()), color: RED,
                "{describe_move(p)} Sua chance de vitória caiu de {fixed(j.w_before, 0)}% para {fixed(j.w_after, 0)}%."
                div { class: "mt-1.5",
                    Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: { let i = p.index; let mut go = go; move |_| go(i) }, "Ver posição" }
                }
            }
        }
        if !ins.weaknesses.is_empty() {
            Heading { "Onde você errou" }
            Points { items: ins.weaknesses, good: false }
        }
        if !ins.strengths.is_empty() {
            Heading { "O que você fez bem" }
            Points { items: ins.strengths, good: true }
        }
        Heading { "Onde melhorar" }
        div { class: "grid gap-2",
            for t in ins.tips { Tip { key: "{t.title}", title: t.title, "{t.text}" } }
        }
        Heading { "Sua precisão por fase" }
        div { class: "grid gap-2",
            for p in summary.get(me).phases {
                if let Some(acc) = p.accuracy {
                    PhaseBar {
                        key: "{p.phase:?}",
                        label: phase_name(p.phase),
                        pct: acc,
                        value: format!("{}%", fixed(acc, 0)),
                        color: phase_color(acc),
                    }
                }
            }
        }
        if !ins.key_moments.is_empty() {
            Heading { "Seus momentos-chave" }
            div { class: "grid gap-1.5",
                for i in ins.key_moments {
                    if let Some(cls) = g.plies[i].cls() {
                        button {
                            key: "{i}",
                            r#type: "button",
                            class: "flex w-full cursor-pointer items-start gap-2.5 rounded-lg bg-secondary px-2.5 py-2 text-left text-sm transition-colors hover:bg-accent",
                            onclick: { let mut go = go; move |_| go(i) },
                            ClassIcon { cls }
                            span { b { {g.plies[i].label()} } " — " {describe_move(&g.plies[i])} }
                        }
                    }
                }
            }
        }
        Heading { "Classificação dos lances" }
        Table {
            TableHeader { class: "static bg-transparent",
                TableRow { TableHead { class: "h-8" } for name in ["Brancas", "Pretas"] { TableHead { key: "{name}", class: "h-8 w-20 text-center text-xs", "{name}" } } }
            }
            TableBody {
                for (i, cls) in Class::ALL.into_iter().enumerate() {
                    TableRow { key: "{i}",
                        TableCell { class: "px-1.5 py-1.5",
                            span { class: "flex items-center gap-2", ClassIcon { cls } span { style: "color:{cls.look().2}", {cls.look().0} } }
                        }
                        for c in Color::ALL { TableCell { key: "{c}", class: "px-1.5 py-1.5 text-center font-bold tabular-nums", "{summary.get(c).counts[i]}" } }
                    }
                }
            }
        }
    }
}

fn phase_color(accuracy: f64) -> &'static str {
    if accuracy >= 85.0 {
        "#81b64c"
    } else if accuracy >= 70.0 {
        "#f0c02e"
    } else {
        "#ee6b5d"
    }
}

const fn phase_name(p: Phase) -> &'static str {
    match p {
        Phase::Opening => "Abertura",
        Phase::Middlegame => "Meio-jogo",
        Phase::Endgame => "Final",
    }
}

#[component]
fn AccuracyCard(color: Color, mine: bool, name: String, elo: Option<f64>, summary: Summary, official: Option<String>) -> Element {
    let estimate = estimate_rating(&summary, elo);
    rsx! {
        div { class: if mine { "rounded-lg bg-secondary p-2.5 text-center outline-2 outline-primary" } else { "rounded-lg bg-secondary p-2.5 text-center" },
            div { class: "truncate text-[13px] text-muted-foreground", Dot { color } "{name}" }
            div { class: "text-[30px] leading-[1.4] font-extrabold", {summary.accuracy.map_or("—".into(), |a| fixed(a, 1))} }
            div { class: "text-xs text-muted-foreground", "precisão" if let Some(o) = official { " · {o}" } }
            div { class: "mt-2 border-t pt-2 text-xs text-muted-foreground", title: "Parte do rating atual do jogador e se ajusta conforme a precisão nesta partida.",
                "rating estimado"
                b { class: "block text-xl text-foreground tabular-nums", {estimate.map_or("—".into(), |e| e.to_string())} }
                match (estimate, elo) {
                    (None, _) => rsx! { "partida curta" },
                    (Some(e), Some(real)) => {
                        let d = e - real;
                        let tone = if d >= 50.0 { "text-primary" } else if d <= -50.0 { "text-[#ff7769]" } else { "" };
                        rsx! { span { class: "tabular-nums {tone}", if d > 0.0 { "+" } "{d} vs. {real}" } }
                    }
                    _ => rsx! {},
                }
            }
        }
    }
}

#[component]
fn Points(items: Vec<String>, good: bool) -> Element {
    rsx! {
        ul { class: "grid gap-1.5",
            for (i, t) in items.into_iter().enumerate() {
                li { key: "{i}", class: "flex gap-2.5 rounded-lg bg-secondary px-2.5 py-2 text-sm",
                    if good { Plus { class: "mt-0.5 size-4 flex-none text-primary" } } else { Minus { class: "mt-0.5 size-4 flex-none text-[#ff7769]" } }
                    span { "{t}" }
                }
            }
        }
    }
}

#[component]
fn Tip(#[props(into)] title: String, #[props(default = "var(--primary)")] color: &'static str, children: Element) -> Element {
    rsx! {
        div { class: "rounded-lg border-l-4 bg-secondary px-3 py-2.5 text-sm", style: "border-left-color:{color}",
            b { class: "mb-0.5 block", "{title}" }
            {children}
        }
    }
}

const DOT: &str =
    "pointer-events-none absolute z-1 size-3 -translate-1/2 rounded-full border-2 border-white shadow-[0_0_3px_rgba(0,0,0,.6)]";

#[component]
fn EvalGraph(game: ReadSignal<Game>, at: Signal<At>) -> Element {
    let g = game.read();
    let n = g.plies.len().max(1);
    let x = |i: usize| i as f64 / n as f64 * 100.0;
    let points: String = g.evals.iter().enumerate().map(|(i, e)| format!("{i},{} ", 100.0 - e.win)).collect();
    let mut width = use_signal(|| 1.0);
    let mut hover = use_signal(|| None::<usize>);
    let under = move |e: &MouseEvent| ((e.element_coordinates().x / width() * n as f64).round() as usize).min(n);
    // (posição na partida, "12. Nf3 · +0.35") sob o mouse
    let pointed = hover().and_then(|k| {
        let label = k.checked_sub(1).map_or("Início".into(), |i| g.plies[i].label());
        Some((k, format!("{label} · {}", format_eval(g.evals.get(k)?))))
    });
    // a cor do lance, para a bolinha no encontro da linha com a avaliação
    let color = |k: usize| k.checked_sub(1).and_then(|i| g.plies[i].cls()).map_or("var(--primary)", |c| c.look().2);
    rsx! {
        div {
            class: "relative mb-4 h-[90px] cursor-pointer overflow-hidden rounded-md bg-[#403e3a]",
            id: "graph",
            "aria-label": "Gráfico da avaliação: clique para ir ao lance",
            onmousemove: move |e| {
                let k = Some(under(&e));
                if *hover.peek() != k {
                    hover.set(k);
                }
            },
            onmouseleave: move |_| hover.set(None),
            onresize: move |e| if let Ok(size) = e.get_border_box_size() { width.set(size.width) },
            onclick: move |e| at.set(At::Game(under(&e))),
            svg { class: "pointer-events-none block size-full", view_box: "0 0 {n} 100", preserve_aspect_ratio: "none",
                polygon { points: "0,100 {points}{n},100", fill: "#f2f2f2" }
                line { x1: "0", y1: "50", x2: "{n}", y2: "50", stroke: "#888", stroke_width: "0.6", "vector-effect": "non-scaling-stroke", stroke_dasharray: "3 3" }
            }
            for p in g.plies.iter() {
                if let Some(cls) = p.cls().filter(|c| c.is_serious() || matches!(c, Class::Brilliant | Class::Great)) {
                    span {
                        key: "{p.index}",
                        class: "pointer-events-none absolute size-[9px] -translate-1/2 rounded-full border-[1.5px] border-white",
                        style: "left:{x(p.index + 1)}%;top:{100.0 - g.evals[p.index + 1].win}%;background:{cls.look().2}",
                    }
                }
            }
            if let At::Game(k) = at() {
                span { class: "pointer-events-none absolute inset-y-0 w-0.5 -translate-x-1/2 bg-[#8a8781]", style: "left:{x(k)}%" }
                if let Some(e) = g.evals.get(k) { span { class: DOT, style: "left:{x(k)}%;top:{100.0 - e.win}%;background:{color(k)}" } }
            }
            if let Some((k, text)) = pointed {
                span { class: "pointer-events-none absolute inset-y-0 -left-px w-0.5 bg-primary will-change-transform", style: "transform:translateX(var(--mouse))" }
                span { class: DOT, style: "left:var(--mouse);top:var(--mouse-y);background:{color(k)}" }
                span {
                    class: "pointer-events-none absolute top-1 rounded bg-background/90 px-1.5 py-0.5 text-xs font-semibold whitespace-nowrap tabular-nums",
                    // do lado com mais espaço
                    style: if x(k) < 50.0 { "left:calc(var(--mouse) + 8px);right:auto" } else { "left:auto;right:calc(100% - var(--mouse) + 8px)" },
                    "{text}"
                }
            }
        }
    }
}

fn fmt_clock(s: f64) -> String {
    let (h, m) = ((s / 3600.0).floor(), (s % 3600.0 / 60.0).floor());
    let sec = if s < 20.0 { format!("{:0>4}", fixed(s % 60.0, 1)) } else { format!("{:02}", (s % 60.0).floor()) };
    if h > 0.0 { format!("{h}:{m:02}:{sec}") } else { format!("{m}:{sec}") }
}

#[cfg(test)]
mod tests {
    use super::fmt_clock;

    #[test]
    fn relogio_mostra_decimos_so_no_fim() {
        assert_eq!([3725.0, 153.9, 19.5, 7.25].map(fmt_clock), ["1:02:05", "2:33", "0:19.5", "0:07.3"]);
    }
}
