//! Aba Lances: todos os lances com o tempo gasto em cada um, e as variantes abaixo do lance que substituem.
use dioxus::prelude::*;
use shakmaty::{Color, Role};

use super::{ClassIcon, Dot, board::piece_src, components::icons::X, state::Open};
use crate::{
    analysis::{Class, fixed, round},
    game::Ply,
    lines::{At, Line, LineId},
};

/// Rola só a lista, nunca a página, até o lance atual
const KEEP_VISIBLE: &str = "const l = document.getElementById('moves'), c = l?.querySelector('[data-active=true]');
if (c) { const y = c.getBoundingClientRect().top - l.getBoundingClientRect().top; if (y < 0 || y > l.clientHeight - 50) l.scrollTop += y - l.clientHeight / 2; }";

/// O menu do botão direito: a variante, o lance e onde abrir
type MoveMenu = Signal<Option<(LineId, usize, f64, f64)>>;

const COLS: &str = "grid grid-cols-[26px_1fr_1fr] gap-x-1 gap-y-0.5";

#[component]
pub fn Moves(open: Open) -> Element {
    let Open { game, at, lines, .. } = open;
    use_effect(move || {
        at.read();
        document::eval(KEEP_VISIBLE);
    });
    let mut menu: MoveMenu = use_context_provider(|| Signal::new(None));
    let g = game.read();
    let longest = g.plies.iter().filter_map(|p| p.time_spent).fold(1.0, f64::max);
    let spent = |c: Color| g.plies.iter().filter(|p| p.color == c).filter_map(|p| p.time_spent).collect::<Vec<_>>();
    rsx! {
        div { class: "{COLS} mb-1 border-b px-1 pb-1.5 text-[11px] tracking-wide text-muted-foreground uppercase",
            span {}
            span { Dot { color: Color::White } "Brancas" }
            span { Dot { color: Color::Black } "Pretas" }
        }
        div { id: "moves", class: "thin-scroll {COLS} max-h-[65vh] content-start overflow-y-auto py-0.5 pr-1",
            // uma linha por número de lance; se as pretas começam, a primeira só tem o lance delas
            for pair in g.plies.chunk_by(|a, _| a.color.is_white()) {
                {
                    let (white, black) = match pair {
                        [w, b] => (Some(w), Some(b)),
                        [p] if p.color.is_white() => (Some(p), None),
                        _ => (None, pair.first()),
                    };
                    // a variante que troca o lance das brancas divide a linha: "3. e3 …", variante, "3. … e6"
                    let branches = white.map(|w| At::Game(w.index)).filter(|at| lines.read().from(*at).next().is_some());
                    let split = branches.is_some() && black.is_some();
                    let number = format!("{}.", pair[0].move_number);
                    rsx! {
                        Number { text: number.clone() }
                        if let Some(p) = white { Cell { ply: p.clone(), longest, at } } else { span {} }
                        if split { Skip {} } else if black.is_none() { span {} }
                        if let Some(origin) = branches { Variations { open, origin } }
                        if split {
                            Number { text: number }
                            Skip {}
                        }
                        if let Some(p) = black {
                            Cell { ply: p.clone(), longest, at }
                            Variations { open, origin: At::Game(p.index) }
                        }
                    }
                }
            }
            // jogadas depois do fim da partida
            Variations { open, origin: At::Game(g.plies.len()) }
        }
        if let Some((id, i, x, y)) = menu() {
            div { class: "fixed inset-0 z-50", role: "menu", onclick: move |_| menu.set(None), oncontextmenu: move |_| menu.set(None),
                onkeydown: move |e| if e.key() == Key::Escape { menu.set(None) },
                button {
                    r#type: "button",
                    role: "menuitem",
                    class: "absolute flex cursor-pointer whitespace-nowrap items-center gap-2 rounded-md border bg-card px-3 py-2 text-left text-[13px] font-semibold shadow-lg transition-colors hover:bg-accent",
                    style: "left:min({x}px,100vw - 260px);top:min({y}px,100vh - 50px)",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    onclick: move |_| open.delete_line(id, i),
                    X { class: "size-3.5 text-[#ee6b5d]" }
                    "Apagar deste lance em diante"
                }
            }
        }
        if g.plies.iter().any(|p| p.time_spent.is_some()) {
            div { class: "{COLS} mt-1.5 border-t px-1 pt-2 text-[11px] text-muted-foreground",
                span {}
                for c in Color::ALL {
                    div {
                        b { class: "block text-[13px] text-foreground", {fmt_spent(spent(c).iter().sum())} }
                        "média "
                        {fmt_spent(spent(c).iter().sum::<f64>() / spent(c).len().max(1) as f64)}
                    }
                }
            }
        } else {
            p { class: "text-[13px] text-muted-foreground", "Esta partida não tem registro de relógio." }
        }
    }
}

#[component]
fn Number(text: String) -> Element {
    rsx! { span { class: "self-center pr-0.5 text-right text-[11px] text-[#6f6c66] tabular-nums", "{text}" } }
}

#[component]
fn Skip() -> Element {
    rsx! { span { class: "self-center px-1.5 py-1 text-[13px] text-[#6f6c66]", "…" } }
}

/// Notação com figura: o desenho da peça no lugar da letra (Nf3 vira ♘f3)
fn figurine(p: &Ply) -> &str {
    if p.piece == Role::Pawn || p.san.starts_with("O-O") { &p.san } else { &p.san[1..] }
}

/// Só os lances que chamam atenção ganham cor no texto
fn san_color(cls: Class) -> &'static str {
    if cls.is_error() || matches!(cls, Class::Brilliant | Class::Great) { cls.look().2 } else { "inherit" }
}

const PIECE_SHADOW: [&str; 2] = [
    "[filter:drop-shadow(0_1px_0_rgba(0,0,0,.35))]",
    "[filter:drop-shadow(0_0_1px_rgba(255,255,255,.75))_drop-shadow(0_0_1px_rgba(255,255,255,.35))]",
];

#[component]
fn Cell(ply: Ply, longest: f64, at: Signal<At>) -> Element {
    let here = At::Game(ply.index + 1);
    let active = at() == here;
    let time = ply.time_spent.map_or("—".into(), fmt_spent);
    let pct = ply.time_spent.map_or(0.0, |t| (t / longest * 100.0).max(2.0));
    let cls = ply.cls();
    let title = format!("{}{} — {time}", ply.label(), cls.map_or(String::new(), |c| format!(" · {}", c.look().0)));
    rsx! {
        button {
            r#type: "button",
            class: if active { "flex min-w-0 cursor-pointer flex-col gap-[3px] rounded-md bg-[#45433e] px-1.5 pt-1 pb-[5px] text-[13px] shadow-[inset_2px_0_0_var(--primary)]" }
                else { "flex min-w-0 cursor-pointer flex-col gap-[3px] rounded-md px-1.5 pt-1 pb-[5px] text-[13px] transition-colors hover:bg-secondary" },
            title,
            "data-active": active,
            onclick: move |_| at.set(here),
            span { class: "flex min-w-0 items-center gap-[3px] font-semibold",
                img { class: "size-[17px] flex-none {PIECE_SHADOW[ply.color as usize]}", src: piece_src(ply.color, ply.piece), alt: "" }
                span { style: "color:{cls.map_or(\"inherit\", san_color)}", {figurine(&ply)} }
                if let Some(cls) = cls { ClassIcon { cls, size: "size-[13px] text-[7px] ml-px" } }
            }
            span { class: "flex w-full items-center gap-1.5",
                span { class: "h-[3px] flex-1 overflow-hidden rounded-sm bg-white/5",
                    span { class: "block h-full rounded-sm {ply.color.fold_wb(\"bg-[#d8d6d0]\", \"bg-[#85827b]\")}", style: "width:{pct}%" }
                }
                span { class: "text-[10.5px] leading-none text-muted-foreground tabular-nums", "{time}" }
            }
        }
    }
}

/// As variantes que saem de uma posição
#[component]
fn Variations(open: Open, origin: At) -> Element {
    rsx! {
        for line in open.lines.read().from(origin) { VariationRow { key: "{line.id}", open, line: line.clone() } }
    }
}

/// Uma variante em linha corrida: "2… f6 3. h3 h5", com as que trocam um lance dela logo depois do lance
#[component]
fn VariationRow(open: Open, line: Line) -> Element {
    let Open { mut at, lines, .. } = open;
    let id = line.id;
    let mut menu: MoveMenu = use_context();
    let branches = |i: usize| lines.read().from(At::Line(id, i)).next().is_some();
    rsx! {
        div { class: "relative col-span-full my-1 ml-[18px] flex basis-full flex-wrap items-center gap-0.5 rounded-r-md border-l-2 border-l-[#8b8880] bg-white/5 py-1 pr-7 pl-2 text-[12.5px]",
            for (i, p) in line.moves.iter().enumerate() {
                if p.color.is_white() || i == 0 || branches(i - 1) {
                    span { class: "mr-px ml-1 text-xs text-[#8b8880] tabular-nums", "{p.move_number}{p.color.fold_wb(\".\", \"…\")}" }
                }
                button {
                    r#type: "button",
                    class: if at() == At::Line(id, i + 1) { "inline-flex cursor-pointer items-center gap-0.5 rounded bg-[#45433e] px-1 py-0.5 font-semibold shadow-[inset_0_-2px_0_var(--primary)]" }
                        else { "inline-flex cursor-pointer items-center gap-0.5 rounded px-1 py-0.5 font-semibold transition-colors hover:bg-white/10" },
                    title: p.cls().map(|c| c.look().0),
                    "data-active": at() == At::Line(id, i + 1),
                    onclick: move |_| at.set(At::Line(id, i + 1)),
                    oncontextmenu: move |e| {
                        let p = e.client_coordinates();
                        menu.set(Some((id, i, p.x, p.y)));
                    },
                    if p.piece != Role::Pawn && !p.san.starts_with("O-O") {
                        img { class: "size-[15px] {PIECE_SHADOW[p.color as usize]}", src: piece_src(p.color, p.piece), alt: "" }
                    }
                    span { style: "color:{p.cls().map_or(\"inherit\", san_color)}", {figurine(p)} }
                    if let Some(cls) = p.cls() {
                        ClassIcon { cls, size: "size-3 text-[7px]" }
                    } else if open.lines_task.read().is_some() {
                        span { class: "ml-0.5 size-2.5 animate-spin rounded-full border-2 border-muted-foreground/40 border-t-primary", title: "Avaliando…" }
                    }
                }
                Variations { open, origin: At::Line(id, i) }
            }
            // as que trocavam um lance já apagado
            Variations { open, origin: At::Line(id, line.moves.len()) }
            button {
                r#type: "button",
                class: "absolute top-1.5 right-1 cursor-pointer rounded p-0.5 text-muted-foreground transition-colors hover:text-[#ee6b5d]",
                "aria-label": "Apagar variante",
                title: "Apagar variante",
                onclick: move |_| open.delete_line(id, 0),
                X { class: "size-3.5" }
            }
        }
    }
}

fn fmt_spent(s: f64) -> String {
    if s < 60.0 {
        format!("{}s", fixed(s, 1))
    } else if s < 3600.0 {
        format!("{}m{:02}s", (s / 60.0).floor(), round(s % 60.0))
    } else if s < 86400.0 {
        format!("{}h{:02}m", (s / 3600.0).floor(), round(s % 3600.0 / 60.0))
    } else {
        format!("{}d {}h", (s / 86400.0).floor(), round(s % 86400.0 / 3600.0))
    }
}
