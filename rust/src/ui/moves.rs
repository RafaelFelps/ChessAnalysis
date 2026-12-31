//! Aba Lances: todos os lances com o tempo gasto em cada um, e as variantes abaixo do lance que substituem.
use dioxus::prelude::*;
use shakmaty::{Color, Role};

use super::{ClassIcon, Dot, board::piece_src, components::icons::X};
use crate::{
    analysis::{Class, Eval, fixed, round},
    game::{Game, Ply},
};

/// Lances testados a partir da posição `base` da partida
#[derive(Clone, PartialEq)]
pub struct Variation {
    pub base: usize,
    pub moves: Vec<Ply>,
    pub evals: Vec<Eval>,
}

/// Onde o usuário está: na partida ou na variante, sempre contando os lances já feitos
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum At {
    Game(usize),
    Line(usize),
}

/// Rola só a lista, nunca a página, até o lance atual
const KEEP_VISIBLE: &str = "const l = document.getElementById('moves'), c = l?.querySelector('[data-active=true]');
if (c) { const y = c.getBoundingClientRect().top - l.getBoundingClientRect().top; if (y < 0 || y > l.clientHeight - 50) l.scrollTop += y - l.clientHeight / 2; }";

const COLS: &str = "grid grid-cols-[26px_1fr_1fr] gap-x-1 gap-y-0.5";

#[component]
pub fn Moves(game: ReadSignal<Game>, line: Option<Variation>, at: Signal<At>, ondelete: EventHandler<()>) -> Element {
    use_effect(move || {
        at.read();
        document::eval(KEEP_VISIBLE);
    });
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
            // shortcut: conta com a partida começando nas brancas; a posição inicial própria entra na fase 5
            for (row, pair) in g.plies.chunks(2).enumerate() {
                {
                    let from = |i: usize| line.clone().filter(|l| l.base == row * 2 + i);
                    // a variante que troca o lance das brancas divide a linha: "3. e3 …", variante, "3. … e6"
                    let split = from(0).filter(|_| pair.len() == 2);
                    let number = format!("{}.", pair[0].move_number);
                    rsx! {
                        Number { text: number.clone() }
                        Cell { ply: pair[0].clone(), longest, at }
                        if let Some(l) = split {
                            Skip {}
                            VariationRow { line: l, at, ondelete }
                            Number { text: number }
                            Skip {}
                        }
                        if let Some(p) = pair.get(1) { Cell { ply: p.clone(), longest, at } } else { span {} }
                        if let Some(l) = from(1) { VariationRow { line: l, at, ondelete } }
                    }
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

/// Uma variante em linha corrida: "2… f6 3. h3 h5"
#[component]
fn VariationRow(line: Variation, at: Signal<At>, ondelete: EventHandler<()>) -> Element {
    rsx! {
        div { class: "group relative col-span-full my-1 ml-[18px] flex flex-wrap items-center gap-0.5 rounded-r-md border-l-2 border-l-[#8b8880] bg-white/5 py-1 pr-7 pl-2 text-[12.5px]",
            for (i, p) in line.moves.iter().enumerate() {
                if p.color == Color::White || i == 0 {
                    span { class: "mr-px ml-1 text-xs text-[#8b8880] tabular-nums", "{p.move_number}{p.color.fold_wb(\".\", \"…\")}" }
                }
                button {
                    r#type: "button",
                    class: if at() == At::Line(i + 1) { "inline-flex cursor-pointer items-center gap-0.5 rounded bg-[#45433e] px-1 py-0.5 font-semibold shadow-[inset_0_-2px_0_var(--primary)]" }
                        else { "inline-flex cursor-pointer items-center gap-0.5 rounded px-1 py-0.5 font-semibold transition-colors hover:bg-white/10" },
                    "data-active": at() == At::Line(i + 1),
                    onclick: move |_| at.set(At::Line(i + 1)),
                    if p.piece != Role::Pawn && !p.san.starts_with("O-O") {
                        img { class: "size-[15px] {PIECE_SHADOW[p.color as usize]}", src: piece_src(p.color, p.piece), alt: "" }
                    }
                    span { style: "color:{p.cls().map_or(\"inherit\", san_color)}", {figurine(p)} }
                    if let Some(cls) = p.cls() { ClassIcon { cls, size: "size-3 text-[7px]" } }
                }
            }
            button {
                r#type: "button",
                class: "absolute top-1.5 right-1 cursor-pointer rounded p-0.5 text-muted-foreground opacity-0 group-hover:opacity-100 hover:text-[#ee6b5d] focus-visible:opacity-100",
                "aria-label": "Apagar variante",
                onclick: move |_| ondelete.call(()),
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
