//! Janela e telas. Os componentes visuais vêm do RustUI.
mod board;
mod components;
mod game_tabs;
mod games;
mod moves;
mod profile;
mod review;
mod sample;
mod search;

use chrono::{Datelike, Local, TimeZone};
use dioxus::desktop::{Config, LogicalSize, WindowBuilder, use_asset_handler, wry::http::Response};
use dioxus::prelude::*;
use shakmaty::Color;

use crate::analysis::Class;
use components::{button::*, select::*};
use game_tabs::{GameTab, GameTabs, Progress};

pub fn launch() {
    let window = WindowBuilder::new().with_title("Análise de Partidas").with_inner_size(LogicalSize::new(1400.0, 900.0));
    let style = format!("<style>{}</style>", include_str!("../../assets/app.css"));
    LaunchBuilder::desktop().with_cfg(Config::new().with_window(window).with_custom_head(style).with_menu(None)).launch(App);
}

fn piece_svg(name: &str) -> Option<&'static [u8]> {
    macro_rules! pieces { ($($n:literal)*) => { match name { $($n => Some(include_bytes!(concat!("../../../public/pieces/", $n))),)* _ => None } } }
    pieces!("wK.svg" "wQ.svg" "wR.svg" "wB.svg" "wN.svg" "wP.svg" "bK.svg" "bQ.svg" "bR.svg" "bB.svg" "bN.svg" "bP.svg")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Search,
    Games,
    Review,
    ProfileSetup,
    Profile,
}

/// Tela inicial pela variável de ambiente TELA, para as imagens de aprovação. Sai na fase 4.
fn first_screen() -> Screen {
    match std::env::var("TELA").as_deref() {
        Ok("lista") => Screen::Games,
        Ok("partida") => Screen::Review,
        Ok("perfil") => Screen::ProfileSetup,
        Ok("relatorio") => Screen::Profile,
        _ => Screen::Search,
    }
}

#[component]
fn App() -> Element {
    use_asset_handler("pieces", |req, responder| {
        let svg = req.uri().path().rsplit('/').next().and_then(piece_svg);
        responder.respond(match svg {
            Some(b) => Response::builder().header("Content-Type", "image/svg+xml").body(b.to_vec()).unwrap(),
            None => Response::builder().status(404).body(vec![]).unwrap(),
        });
    });
    let data = use_context_provider(sample::load);
    let mut screen = use_signal(first_screen);
    // shortcut: abas de exemplo, todas mostram a mesma partida; a fila de verdade entra com o motor
    let mut tabs = use_signal(|| {
        [("Adversario2", Progress::Running(64)), ("Adversario5", Progress::Queued), ("Adversario4", Progress::Ready)]
            .map(|(opponent, progress)| GameTab { opponent, progress })
            .to_vec()
    });
    let mut active = use_signal(|| 2usize);
    let tab = |on: bool| if on { ButtonVariant::Secondary } else { ButtonVariant::Ghost };
    let on_profile = matches!(screen(), Screen::ProfileSetup | Screen::Profile);

    rsx! {
        div { class: "dark min-h-screen",
            header { class: "flex flex-wrap items-center gap-4 bg-[#171614] px-5 py-2.5",
                button { r#type: "button", class: "flex cursor-pointer items-center gap-2 text-[17px] font-bold", onclick: move |_| screen.set(Screen::Search),
                    img { class: "w-[30px]", src: "/pieces/wN.svg", alt: "" }
                    "Análise de Partidas"
                }
                nav { class: "mr-auto flex gap-1", "aria-label": "Seções",
                    Button { variant: tab(!on_profile), aria_pressed: !on_profile, onclick: move |_| screen.set(Screen::Games), "Partidas" }
                    Button { variant: tab(on_profile), aria_pressed: on_profile, onclick: move |_| screen.set(Screen::ProfileSetup), "Perfil" }
                }
                Setting { label: "Profundidade", value: "Rápida (12)", options: &["Rápida (12)", "Normal (16)", "Profunda (20)"] }
                Setting { label: "Animação", value: "Normal", options: &["Desligada", "Rápida", "Normal", "Lenta", "Muito lenta"] }
            }
            if tabs.read().is_empty() { div { class: "border-b" } }
            GameTabs {
                tabs: tabs(),
                active: (screen() == Screen::Review).then_some(active()),
                onopen: move |i: usize| {
                    active.set(i);
                    if tabs.read()[i].progress == Progress::Ready { tabs.write()[i].progress = Progress::Seen; }
                    screen.set(Screen::Review);
                },
                onclose: move |i: usize| {
                    tabs.write().remove(i);
                    // fechar a aba que está na tela volta para a lista; fechar outra não muda a tela
                    if screen() == Screen::Review && i == active() { screen.set(Screen::Games); }
                    if i < active() { active -= 1; }
                },
            }
            main { class: "mx-auto max-w-[1240px] px-4 pt-6 pb-12",
                match screen() {
                    Screen::Search => rsx! { search::Search { onsearch: move |()| screen.set(Screen::Games) } },
                    Screen::Games => rsx! {
                        games::Games { player: data.player.clone(), games: data.games.clone(), onopen: move |_| screen.set(Screen::Review) }
                    },
                    Screen::Review => rsx! { review::Review { onback: move |()| screen.set(Screen::Games) } },
                    Screen::ProfileSetup => rsx! { profile::Setup { onopen: move |()| screen.set(Screen::Profile) } },
                    Screen::Profile => rsx! {
                        profile::ProfileReport {
                            report: data.report.clone(),
                            saved: data.saved.clone(),
                            onnew: move |()| screen.set(Screen::ProfileSetup),
                            onopen: move |_| screen.set(Screen::Review),
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn Setting(label: &'static str, value: &'static str, options: &'static [&'static str]) -> Element {
    rsx! {
        div { class: "flex items-center gap-2 text-[13px] text-muted-foreground",
            "{label}"
            Select { class: "w-36", default_value: value,
                SelectTrigger { class: "h-8 bg-secondary", SelectValue {} }
                SelectContent {
                    SelectGroup { aria_label: label,
                        for o in options { SelectOption { key: "{o}", value: *o, "{o}" } }
                    }
                }
            }
        }
    }
}

// ---------- peças pequenas usadas em mais de uma tela ----------

/// Quadradinho com a cor de quem joga
#[component]
fn Dot(color: Color) -> Element {
    let bg = color.fold_wb("bg-white", "bg-[#222]");
    rsx! { span { class: "mr-1.5 inline-block size-2.5 rounded-[2px] border border-[#777] align-middle {bg}" } }
}

/// Símbolo da classe do lance
#[component]
fn ClassIcon(cls: Class, #[props(default = "size-5 text-[10px]")] size: &'static str) -> Element {
    let (label, symbol, color) = cls.look();
    rsx! {
        span { class: "inline-grid flex-none place-items-center rounded-full font-extrabold text-white {size}", style: "background:{color}", title: label, "{symbol}" }
    }
}

/// Opção em forma de cápsula
#[component]
fn Pill(active: bool, onclick: EventHandler<MouseEvent>, children: Element) -> Element {
    rsx! {
        Button {
            class: "rounded-full font-semibold",
            size: ButtonSize::Sm,
            variant: if active { ButtonVariant::Default } else { ButtonVariant::Secondary },
            aria_pressed: active,
            onclick,
            {children}
        }
    }
}

#[component]
fn SiteChoice() -> Element {
    let mut site = use_signal(|| 0);
    rsx! {
        div { class: "inline-flex gap-0.5 rounded-full border bg-card p-1", role: "group", "aria-label": "Site",
            for (i, name) in ["chess.com", "Lichess"].into_iter().enumerate() {
                Button {
                    key: "{name}",
                    class: "rounded-full px-4",
                    size: ButtonSize::Sm,
                    variant: if site() == i { ButtonVariant::Default } else { ButtonVariant::Ghost },
                    aria_pressed: site() == i,
                    onclick: move |_| site.set(i),
                    "{name}"
                }
            }
        }
    }
}

/// Título de seção dentro de uma tela
#[component]
fn Heading(children: Element) -> Element {
    rsx! { h3 { class: "mt-5 mb-2 text-[15px] font-bold", {children} } }
}

/// Frase de abertura de um relatório
#[component]
fn Headline(children: Element) -> Element {
    rsx! { p { class: "rounded-lg bg-secondary px-3 py-2.5 text-base font-semibold", {children} } }
}

/// Barra fina com rótulo e valor
#[component]
fn PhaseBar(label: &'static str, pct: f64, value: String, #[props(default = "var(--primary)")] color: &'static str) -> Element {
    rsx! {
        div { class: "grid grid-cols-[90px_1fr_46px] items-center gap-2 text-sm",
            span { "{label}" }
            div { class: "h-2.5 overflow-hidden rounded-full bg-background",
                div { class: "h-full rounded-full", style: "width:{pct}%;background:{color}" }
            }
            span { class: "text-right font-bold tabular-nums", "{value}" }
        }
    }
}

fn site_name(platform: &str) -> &'static str {
    if platform == "lichess" { "Lichess" } else { "chess.com" }
}

fn time_class(key: &str) -> &str {
    match key {
        "bullet" => "Bullet",
        "blitz" => "Blitz",
        "rapid" => "Rápida",
        "classical" => "Clássica",
        "daily" => "Diária",
        other => other,
    }
}

/// "29 de dez. de 2026", ou "29 de dez. de 26" com `short`
fn date(seconds: i64, short: bool) -> String {
    const MONTHS: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
    let Some(d) = Local.timestamp_opt(seconds, 0).single() else { return String::new() };
    let month = MONTHS[d.month0() as usize];
    if short {
        format!("{:02} de {month}. de {:02}", d.day(), d.year() % 100)
    } else {
        format!("{:02} de {month}. de {}", d.day(), d.year())
    }
}

/// "1 derrota", "2 derrotas"
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
