use dioxus::prelude::*;
use shakmaty::Color;

use super::{
    Dot, Pill, Screen,
    components::{
        badge::*,
        button::*,
        icons::{Check, RotateCw},
    },
    date,
    game_tabs::short_status,
    state::State,
    time_class,
};
use crate::sources::{Outcome, RawGame, Site, opening_name, outcome_for};

const FILTERS: [(&str, &str); 6] =
    [("all", "Todas"), ("bullet", "Bullet"), ("blitz", "Blitz"), ("rapid", "Rápida"), ("classical", "Clássica"), ("daily", "Diária")];

#[derive(Clone, Copy, PartialEq)]
enum Fetch {
    Refresh,
    Older,
}

#[component]
pub fn Games() -> Element {
    let State { mut account, tabs, analysed, .. } = use_context();
    let state = use_context::<State>();
    let mut filter = use_signal(|| "all");
    let mut busy = use_signal(|| None::<Fetch>);
    let mut note = use_signal(String::new);
    // as consultas trabalham numa cópia: se outro jogador for buscado nesse meio tempo, a resposta é descartada
    let mut fetch = move |what: Fetch| {
        let Some(mut a) = account.peek().clone() else { return };
        busy.set(Some(what));
        note.set(String::new());
        spawn(async move {
            let result = match what {
                Fetch::Refresh => a.refresh().await.map(|n| match n {
                    0 => "Nenhuma partida nova.".into(),
                    1 => "1 partida nova.".into(),
                    n => format!("{n} partidas novas."),
                }),
                Fetch::Older => a.load_more().await.map(|()| String::new()),
            };
            busy.set(None);
            note.set(result.unwrap_or_else(|e| e));
            if account.peek().as_ref().is_some_and(|now| (now.site, &now.nick) == (a.site, &a.nick)) {
                account.set(Some(a));
            }
        });
    };

    let account = account.read();
    let Some(a) = account.as_ref() else {
        return rsx! {
            div { class: "mt-[10vh] text-center",
                p { class: "mb-3 text-muted-foreground", "Escolha um jogador para ver as partidas dele." }
                Button { onclick: move |_| state.show(Screen::Search), "Buscar jogador" }
            }
        };
    };
    let list: Vec<_> = a.games.iter().filter(|g| filter() == "all" || g.time_class == filter()).collect();
    let lichess = a.site == Site::Lichess;
    let job = |url: &str| {
        let open = tabs.read().iter().copied().find(|o| o.raw.read().url == url && *o.user.read() == a.nick)?;
        Some(short_status(open)).filter(|s| !s.is_empty())
    };
    rsx! {
        section { class: "mb-4 flex items-center gap-3.5",
            if let Some(src) = &a.avatar { img { class: "size-14 rounded-lg", src: "{src}", alt: "" } }
            div {
                h2 { class: "text-[22px] font-bold", "{a.name}"
                    if lichess { span { class: "text-[13px] font-normal text-muted-foreground", " · Lichess" } }
                }
                div { class: "mt-1 flex flex-wrap gap-2.5",
                    for (key, rating) in &a.ratings {
                        Badge { key: "{key}", class: "bg-card px-2.5 py-0.5 text-[13px] font-normal text-muted-foreground", variant: BadgeVariant::Muted,
                            {time_class(key)} b { class: "ml-1 text-foreground", "{rating}" }
                        }
                    }
                }
            }
        }
        div { class: "mb-3.5 flex flex-wrap gap-2",
            // ritmo clássico só existe no Lichess
            for (key, name) in FILTERS.into_iter().filter(|(k, _)| lichess || *k != "classical") {
                Pill { key: "{key}", active: filter() == key, onclick: move |_| filter.set(key), "{name}" }
            }
        }
        div { class: "mb-3.5 flex flex-wrap items-center gap-x-2.5 gap-y-1.5 text-[13px] text-muted-foreground",
            Button { class: "text-foreground", variant: ButtonVariant::Outline, size: ButtonSize::Sm, disabled: busy().is_some(), onclick: move |_| fetch(Fetch::Refresh),
                RotateCw {}
                if busy() == Some(Fetch::Refresh) { "Atualizando…" } else { "Atualizar" }
            }
            span { role: "status", "{note}" }
            if !lichess { p { class: "basis-full", "Partidas recentes do chess.com podem demorar, às vezes horas, para aparecer aqui." } }
        }
        ul { class: "grid gap-2",
            for g in &list {
                li { key: "{g.url}",
                    GameRow { game: (*g).clone(), me: a.nick.clone(), job: job(&g.url), analysed: analysed.read().contains(&g.url), onclick: { let (g, nick) = ((*g).clone(), a.nick.clone()); move |_| state.open(g.clone(), &nick) } }
                }
            }
        }
        if list.is_empty() {
            p { class: "text-center text-muted-foreground", "Nenhuma partida nesse ritmo — tente carregar partidas mais antigas." }
        }
        if a.more {
            div { class: "mt-4 text-center",
                Button { variant: ButtonVariant::Outline, disabled: busy().is_some(), onclick: move |_| fetch(Fetch::Older),
                    if busy() == Some(Fetch::Older) { "Carregando partidas…" } else { "Carregar partidas mais antigas" }
                }
            }
        }
    }
}

/// `me`: nick em minúsculas; `job`: andamento da análise em segundo plano; `analysed`: abre na hora, com a análise guardada
#[component]
fn GameRow(game: RawGame, me: String, job: Option<String>, analysed: bool, onclick: EventHandler<MouseEvent>) -> Element {
    let color = if game.white.username.to_lowercase() == me { Color::White } else { Color::Black };
    let (mine, opponent) = color.fold_wb((&game.white, &game.black), (&game.black, &game.white));
    let (label, stripe, pill) = match outcome_for(&game, &me) {
        Outcome::Win => ("Vitória", "bg-primary", "bg-primary/20 text-primary"),
        Outcome::Loss => ("Derrota", "bg-destructive", "bg-destructive/20 text-[#ff6b66]"),
        Outcome::Draw => ("Empate", "bg-muted-foreground", "bg-muted-foreground/20 text-muted-foreground"),
    };
    let rating = |r: Option<f64>| r.map_or("?".into(), |r| r.to_string());
    let side = color.fold_wb("brancas", "pretas");
    rsx! {
        button {
            r#type: "button",
            class: "grid w-full cursor-pointer grid-cols-[6px_64px_1fr_auto_auto_auto] items-center gap-3.5 overflow-hidden rounded-xl border bg-card pr-3.5 text-left transition-colors hover:border-primary hover:bg-secondary focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none",
            onclick: move |e| onclick.call(e),
            span { class: "h-full {stripe}" }
            span { class: "py-2.5 text-center text-xs leading-tight text-muted-foreground",
                b { class: "block text-lg leading-tight text-foreground", {time_control(&game.time_control)} }
                {time_class(&game.time_class)}
            }
            span { class: "min-w-0 truncate",
                Dot { color }
                "vs " b { "{opponent.username}" }
                span { class: "text-muted-foreground", " ({rating(opponent.rating)})" }
                span { class: "text-[13px] text-muted-foreground", " · você {rating(mine.rating)}, de {side}" }
                span { class: "block truncate text-xs text-muted-foreground",
                    if let Some(job) = job { b { class: "mr-1.5 font-semibold text-primary", "Análise: {job}" } }
                    {opening_name(&game)}
                }
            }
            span { class: "flex items-center gap-1 text-[13px] font-semibold text-primary", if analysed { Check { class: "size-4" } "Analisada" } }
            Badge { class: "border-transparent text-[13px] {pill}", variant: BadgeVariant::Outline, "{label}" }
            span { class: "min-w-[100px] text-right text-xs text-muted-foreground", {date(game.end_time, true)} }
        }
    }
}

/// "600+5" vira "10|5"; "1/259200" vira "3d"
fn time_control(tc: &str) -> String {
    if let Some((_, seconds)) = tc.split_once('/') {
        return format!("{:.0}d", seconds.parse::<f64>().unwrap_or(0.0) / 86400.0);
    }
    let (base, inc) = tc.split_once('+').unwrap_or((tc, "0"));
    let base = base.parse::<f64>().unwrap_or(0.0);
    let base = if base >= 60.0 { (base / 60.0).to_string() } else { format!("{base}s") };
    if inc == "0" { base } else { format!("{base}|{inc}") }
}

#[cfg(test)]
mod tests {
    use super::time_control;

    #[test]
    fn ritmo_por_extenso() {
        assert_eq!(["600", "600+0", "180+2", "90", "30+1", "1/259200"].map(time_control), ["10", "10", "3|2", "1.5", "30s|1", "3d"]);
    }
}
