//! Janela e telas. Os componentes visuais vêm do RustUI.
mod board;
mod components;
mod game_tabs;
mod games;
mod moves;
mod overview;
mod profile;
mod profile_state;
mod review;
mod search;
mod settings;
mod state;
mod training;
mod update;

use chrono::{Datelike, Local, TimeZone};
use dioxus::desktop::{Config, LogicalSize, WindowBuilder, tao::window::Icon, use_asset_handler, wry::http::Response};
use dioxus::prelude::*;
use shakmaty::Color;

use crate::{analysis::Class, sources::Site, store::data_dir};
use components::{button::*, icons::*, select::*};
use game_tabs::GameTabs;
use profile_state::ProfileState;
use state::{State, pref, set_pref};
use std::time::Duration;
use training::TrainingState;

pub use dioxus::desktop::wry::webview_version;

pub const TITLE: &str = "Análise de Partidas";

pub fn launch() {
    let window = WindowBuilder::new().with_title(TITLE).with_inner_size(LogicalSize::new(1400.0, 900.0));
    let icon = Icon::from_rgba(include_bytes!("../../assets/icon-64.rgba").to_vec(), 64, 64).expect("ícone de 64x64 em RGBA");
    // o tema vem antes do primeiro desenho, para a janela não piscar na outra cor
    let light = pref("theme") == Some(1u32);
    let head = format!(
        "<style>{}</style><script>document.documentElement.className = '{}'</script>",
        include_str!("../../assets/app.css"),
        theme_class(light)
    );
    LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(window)
                .with_icon(icon)
                .with_background_color(if light { (241, 239, 234, 255) } else { (31, 30, 28, 255) })
                .with_custom_head(head)
                .with_menu(None)
                .with_data_directory(data_dir().join("janela")),
        )
        .launch(App);
}

/// A classe da página; o RustUI usa `dark` nas variações dele
const fn theme_class(light: bool) -> &'static str {
    if light { "light" } else { "dark" }
}

fn piece_svg(name: &str) -> Option<&'static [u8]> {
    macro_rules! pieces { ($($n:literal)*) => { match name { $($n => Some(include_bytes!(concat!("../../assets/pieces/", $n))),)* _ => None } } }
    pieces!("wK.svg" "wQ.svg" "wR.svg" "wB.svg" "wN.svg" "wP.svg" "bK.svg" "bQ.svg" "bR.svg" "bB.svg" "bN.svg" "bP.svg")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Search,
    Games,
    Review,
    Profile,
    Training,
    Settings,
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
    let state = use_context_provider(State::new);
    let report = use_context_provider(ProfileState::new).report;
    let training = use_context_provider(TrainingState::new);
    let State { screen, .. } = state;
    use_future(move || async move {
        let mut keys = document::eval(KEYS);
        while let Ok(key) = keys.recv::<String>().await {
            if let Some(open) = state.current() {
                open.key(&key);
            }
        }
    });
    use_effect(move || {
        document::eval(&format!("document.documentElement.className = '{}'", theme_class((state.theme)() == 1)));
    });
    // cada tela começa do alto
    use_effect(move || {
        let _ = (screen(), (state.active)(), report.read().is_some(), training.drill.read().is_some());
        document::eval("window.scrollTo(0, 0)");
    });
    let on_games = matches!(screen(), Screen::Games | Screen::Review);

    rsx! {
        div { class: "flex min-h-screen",
            nav { class: "sticky top-0 flex h-screen w-24 flex-none flex-col gap-1 border-r bg-nav px-1.5 py-3", "aria-label": "Seções",
                img { class: "mx-auto mb-3 w-9", src: "/pieces/wN.svg", alt: "" }
                MenuItem { label: "Início", active: screen() == Screen::Search, onclick: move |_| state.show(Screen::Search), House {} }
                MenuItem { label: "Partidas", active: on_games, onclick: move |_| if on_games { state.show_games() } else { state.back_to_matches() }, List {} }
                MenuItem { label: "Puzzles", active: screen() == Screen::Training, onclick: move |_| { training.leave(); state.show(Screen::Training) }, Target {} }
                MenuItem { label: "Análise de perfil", active: screen() == Screen::Profile, onclick: move |_| state.show(Screen::Profile), User {} }
                div { class: "mt-auto",
                    MenuItem { label: "Configurações", active: screen() == Screen::Settings, onclick: move |_| state.show(Screen::Settings), Sliders {} }
                }
            }
            div { class: "min-w-0 flex-1",
            GameTabs {}
            main { class: "mx-auto max-w-[1240px] px-4 pt-6 pb-12",
                match screen() {
                    Screen::Search => rsx! { search::Search {} },
                    Screen::Games => rsx! { games::Games {} },
                    Screen::Review => rsx! { if let Some(open) = state.current() { review::Review { key: "{open.raw.read().url}{open.user}", open } } },
                    Screen::Profile => rsx! {
                        if training.drill.read().is_some() { training::Drill {} } else if let Some(report) = report() { profile::ProfileReport { report: report } } else { profile::Setup {} }
                    },
                    Screen::Training => rsx! { training::Training {} },
                    Screen::Settings => rsx! { settings::Settings {} },
                }
            }
            }
        }
    }
}

/// Item do menu lateral: ícone com o nome embaixo
#[component]
fn MenuItem(label: &'static str, active: bool, onclick: EventHandler<MouseEvent>, children: Element) -> Element {
    let tone = if active { "[&_svg]:text-primary" } else { "text-muted-foreground" };
    rsx! {
        Button {
            class: "h-auto w-full flex-col gap-1 px-0 py-2.5 text-[11px] leading-tight whitespace-normal [&_svg:not([class*='size-'])]:size-[22px] {tone}",
            variant: if active { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
            aria_pressed: active,
            onclick,
            {children}
            "{label}"
        }
    }
}

const DEPTHS: &[(&str, u32)] = &[("Rápida (12)", 12), ("Normal (16)", 16), ("Profunda (20)", 20)];
const THEMES: &[(&str, u32)] = &[("Escuro", 0), ("Claro", 1)];
/// Duração em milissegundos
const ANIMATIONS: &[(&str, u32)] = &[("Desligada", 0), ("Rápida", 120), ("Normal", 220), ("Lenta", 400), ("Muito lenta", 700)];

/// Escolha guardada entre uma abertura e outra. `name`: a chave nas preferências
#[component]
fn SettingSelect(label: &'static str, name: &'static str, value: Signal<u32>, options: &'static [(&'static str, u32)]) -> Element {
    let chosen = options.iter().find(|o| o.1 == *value.peek()).map(|o| o.0.to_string());
    rsx! {
        div { class: "text-[13px] text-muted-foreground", title: label,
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

/// A cor viva para textos, escurecida no tema claro para continuar legível
fn ink(color: &str) -> String {
    format!("color:color-mix(in srgb, {color} var(--tint), black)")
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

/// Só age no segundo clique, para nada ser apagado por engano. Sem confirmar, volta ao normal.
#[component]
fn ConfirmButton(label: &'static str, title: &'static str, #[props(default)] class: &'static str, onconfirm: EventHandler<()>) -> Element {
    let mut sure = use_signal(|| false);
    let onclick = move |_| {
        if sure() {
            sure.set(false);
            return onconfirm.call(());
        }
        sure.set(true);
        spawn(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            sure.set(false);
        });
    };
    rsx! {
        Button {
            class,
            variant: if sure() { ButtonVariant::Destructive } else { ButtonVariant::Outline },
            size: ButtonSize::Sm,
            title,
            onclick,
            if sure() { "Confirmar exclusão" } else { "{label}" }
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
