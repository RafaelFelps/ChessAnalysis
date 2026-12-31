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
mod state;

use chrono::{Datelike, Local, TimeZone};
use dioxus::desktop::{Config, LogicalSize, WindowBuilder, tao::window::Icon, use_asset_handler, wry::http::Response};
use dioxus::prelude::*;
use shakmaty::Color;

use crate::{analysis::Class, sources::Site, store::data_dir};
use components::{button::*, select::*};
use game_tabs::GameTabs;
use state::{State, set_pref};

pub use dioxus::desktop::wry::webview_version;

pub const TITLE: &str = "Análise de Partidas";

pub fn launch() {
    let window = WindowBuilder::new().with_title(TITLE).with_inner_size(LogicalSize::new(1400.0, 900.0));
    let icon = Icon::from_rgba(include_bytes!("../../assets/icon-64.rgba").to_vec(), 64, 64).expect("ícone de 64x64 em RGBA");
    let style = format!("<style>{}</style>", include_str!("../../assets/app.css"));
    LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(window)
                .with_icon(icon)
                .with_background_color((31, 30, 28, 255))
                .with_custom_head(style)
                .with_menu(None)
                .with_data_directory(data_dir().join("janela")),
        )
        .launch(App);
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

/// Teclado e mouse da tela da partida. Campos de texto e menus abertos continuam com as deles.
/// Teclado, linha do gráfico e arraste das peças: o que precisa responder na hora, sem passar pelo Rust
const KEYS: &str = "document.addEventListener('keydown', (e) => {
  if (!document.getElementById('review') || e.ctrlKey || e.altKey || e.metaKey || e.target.closest('input')
    || document.querySelector('[data-name=SelectContent][data-state=open], [role=menu]')) return;
  if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'Escape', 'x', 'X', 'f', 'F'].includes(e.key)) return;
  e.preventDefault();
  dioxus.send(e.key);
});
// a linha do gráfico segue o mouse direto na página, sem esperar o Rust
document.addEventListener('mousemove', (e) => {
  const graph = e.target.closest?.('#graph');
  if (!graph) return;
  const box = graph.getBoundingClientRect(), x = e.clientX - box.left;
  graph.style.setProperty('--mouse', `${x}px`);
  // a altura do gráfico ali, entre as duas posições vizinhas; o primeiro e o último ponto só fecham o desenho
  const points = graph.querySelector('polygon').points, last = points.numberOfItems - 3;
  if (last < 1) return;
  const place = Math.min(Math.max(x / box.width, 0), 1) * last, i = Math.min(Math.floor(place), last - 1);
  const [a, b] = [points.getItem(i + 1).y, points.getItem(i + 2).y];
  graph.style.setProperty('--mouse-y', `${a + (b - a) * (place - i)}%`);
});
// arrastar peças: a página move o desenho, e o Rust só recebe os cliques nas casas de saída e de chegada
let drag = null;
document.addEventListener('contextmenu', (e) => { if (e.target.closest?.('.board, #moves, [role=menu]')) e.preventDefault(); });
document.addEventListener('pointerdown', (e) => {
  const from = e.button === 0 && e.target.closest?.('.sq[data-mine=true]');
  if (from) drag = { from, img: from.querySelector('img'), x: e.clientX, y: e.clientY, moving: false };
});
document.addEventListener('pointermove', (e) => {
  if (!drag) return;
  if (!(e.buttons & 1)) return endDrag();
  const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
  if (!drag.moving) {
    if (Math.hypot(dx, dy) < 4) return;
    drag.moving = true;
    drag.img.classList.add('dragging');
    if (!drag.from.classList.contains('sel')) drag.from.click();
  }
  drag.img.style.translate = `${dx}px ${dy}px`;
});
function endDrag() {
  const img = drag.img;
  drag = null;
  img.classList.remove('dragging');
  img.style.translate = '';
}
document.addEventListener('pointercancel', () => drag && endDrag());
document.addEventListener('pointerup', (e) => {
  if (!drag) return;
  const { from, img, moving } = drag;
  const to = moving && document.elementFromPoint(e.clientX, e.clientY)?.closest('.sq');
  if (!to || to === from || to.parentElement !== from.parentElement || !to.querySelector('.hint')) return endDrag();
  drag = null;
  to.click();
  // a peça espera na casa de chegada até o Rust redesenhar, e então não desliza de novo
  let frames = 12;
  const settle = () => {
    to.querySelector('img')?.getAnimations().forEach((a) => a.finish());
    if (frames-- && img.isConnected) return requestAnimationFrame(settle);
    img.classList.remove('dragging');
    img.style.translate = '';
    to.querySelector('img')?.getAnimations().forEach((a) => a.finish());
  };
  settle();
});
await new Promise(() => {});";

#[component]
fn App() -> Element {
    use_asset_handler("pieces", |req, responder| {
        let svg = req.uri().path().rsplit('/').next().and_then(piece_svg);
        responder.respond(match svg {
            Some(b) => Response::builder()
                .header("Content-Type", "image/svg+xml")
                .header("Cache-Control", "max-age=31536000")
                .body(b.to_vec())
                .unwrap(),
            None => Response::builder().status(404).body(vec![]).unwrap(),
        });
    });
    let data = use_context_provider(sample::load);
    let state = use_context_provider(State::new);
    let State { mut screen, mut was_open, .. } = state;
    use_future(move || async move {
        let mut keys = document::eval(KEYS);
        while let Ok(key) = keys.recv::<String>().await {
            if let Some(open) = state.current() {
                open.key(&key);
            }
        }
    });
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
                    Button { variant: tab(!on_profile), aria_pressed: !on_profile, onclick: move |_| if on_profile { state.back_to_matches() } else { state.show_games() }, "Partidas" }
                    Button { variant: tab(on_profile), aria_pressed: on_profile, onclick: move |_| {
                        if !on_profile {
                            was_open.set(state.current().is_some());
                        }
                        screen.set(Screen::ProfileSetup);
                    }, "Perfil" }
                }
                Setting { label: "Profundidade", name: "depth", value: state.depth, options: DEPTHS }
                Setting { label: "Animação", name: "anim", value: state.animation, options: ANIMATIONS }
            }
            GameTabs {}
            main { class: "mx-auto max-w-[1240px] px-4 pt-6 pb-12",
                match screen() {
                    Screen::Search => rsx! { search::Search {} },
                    Screen::Games => rsx! { games::Games {} },
                    Screen::Review => rsx! { if let Some(open) = state.current() { review::Review { key: "{open.raw.read().url}{open.user}", open } } },
                    Screen::ProfileSetup => rsx! { profile::Setup { onopen: move |()| screen.set(Screen::Profile) } },
                    Screen::Profile => rsx! {
                        profile::ProfileReport {
                            report: data.report.clone(),
                            saved: data.saved.clone(),
                            onnew: move |()| screen.set(Screen::ProfileSetup),
                            onopen: |_| {}, // as partidas do exemplo não existem nos sites
                        }
                    },
                }
            }
        }
    }
}

const DEPTHS: &[(&str, u32)] = &[("Rápida (12)", 12), ("Normal (16)", 16), ("Profunda (20)", 20)];
/// Duração em milissegundos
const ANIMATIONS: &[(&str, u32)] = &[("Desligada", 0), ("Rápida", 120), ("Normal", 220), ("Lenta", 400), ("Muito lenta", 700)];

/// Escolha guardada entre uma abertura e outra. `name`: a chave nas preferências
#[component]
fn Setting(label: &'static str, name: &'static str, value: Signal<u32>, options: &'static [(&'static str, u32)]) -> Element {
    let chosen = options.iter().find(|o| o.1 == *value.peek()).map(|o| o.0.to_string());
    rsx! {
        div { class: "flex items-center gap-2 text-[13px] text-muted-foreground",
            "{label}"
            Select {
                class: "w-36",
                default_value: chosen,
                on_change: move |text: Option<String>| {
                    if let Some((_, v)) = options.iter().find(|o| Some(o.0) == text.as_deref()) {
                        value.set(*v);
                        set_pref(name, v);
                    }
                },
                SelectTrigger { class: "h-8 bg-secondary", SelectValue {} }
                SelectContent {
                    SelectGroup { aria_label: label,
                        for (o, _) in options { SelectOption { key: "{o}", value: *o, "{o}" } }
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
fn SiteChoice(site: Signal<Site>) -> Element {
    rsx! {
        div { class: "inline-flex gap-0.5 rounded-full border bg-card p-1", role: "group", "aria-label": "Site",
            for s in Site::ALL {
                Button {
                    key: "{s.name()}",
                    class: "rounded-full px-4",
                    size: ButtonSize::Sm,
                    variant: if site() == s { ButtonVariant::Default } else { ButtonVariant::Ghost },
                    aria_pressed: site() == s,
                    onclick: move |_| site.set(s),
                    {s.name()}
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
    if platform == Site::Lichess.key() { Site::Lichess.name() } else { Site::ChessCom.name() }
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
