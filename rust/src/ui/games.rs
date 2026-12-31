use dioxus::prelude::*;
use shakmaty::Color;

use super::{
    Dot, Pill,
    components::{badge::*, button::*, icons::RotateCw},
    date,
    sample::Player,
    time_class,
};
use crate::sources::{Outcome, RawGame, opening_name, outcome_for};

const FILTERS: [(&str, &str); 5] = [("all", "Todas"), ("bullet", "Bullet"), ("blitz", "Blitz"), ("rapid", "Rápida"), ("daily", "Diária")];

#[component]
pub fn Games(player: Player, games: Vec<RawGame>, onopen: EventHandler<usize>) -> Element {
    let mut filter = use_signal(|| "all");
    let me = player.name.to_lowercase();
    let list: Vec<_> = games.into_iter().enumerate().filter(|(_, g)| filter() == "all" || g.time_class == filter()).collect();
    rsx! {
        section { class: "mb-4",
            h2 { class: "text-[22px] font-bold", "{player.name}" }
            div { class: "mt-1 flex flex-wrap gap-2.5",
                for (name, rating) in &player.ratings {
                    Badge { key: "{name}", class: "bg-card px-2.5 py-0.5 text-[13px] font-normal text-muted-foreground", variant: BadgeVariant::Muted,
                        "{name}" b { class: "ml-1 text-foreground", "{rating}" }
                    }
                }
            }
        }
        div { class: "mb-3.5 flex flex-wrap gap-2",
            for (key, name) in FILTERS {
                Pill { key: "{key}", active: filter() == key, onclick: move |_| filter.set(key), "{name}" }
            }
        }
        div { class: "mb-3.5 flex flex-wrap items-center gap-x-2.5 gap-y-1.5 text-[13px] text-muted-foreground",
            Button { class: "text-foreground", variant: ButtonVariant::Outline, size: ButtonSize::Sm, RotateCw {} "Atualizar" }
            "Partidas recentes do chess.com podem demorar, às vezes horas, para aparecer aqui."
        }
        ul { class: "grid gap-2",
            for (i, g) in list.iter().cloned() {
                li { key: "{g.url}", GameRow { game: g, me: me.clone(), job: (i == 1).then_some("Analisando 64%"), onclick: move |_| onopen.call(i) } }
            }
        }
        if list.is_empty() {
            p { class: "text-center text-muted-foreground", "Nenhuma partida nesse ritmo — tente carregar partidas mais antigas." }
        }
        div { class: "mt-4 text-center", Button { variant: ButtonVariant::Outline, "Carregar partidas mais antigas" } }
    }
}

/// `me`: nick em minúsculas; `job`: andamento da análise em segundo plano
#[component]
fn GameRow(game: RawGame, me: String, job: Option<&'static str>, onclick: EventHandler<MouseEvent>) -> Element {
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
            class: "grid w-full cursor-pointer grid-cols-[6px_64px_1fr_auto_auto] items-center gap-3.5 overflow-hidden rounded-xl border bg-card pr-3.5 text-left transition-colors hover:border-primary hover:bg-secondary focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none",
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
                    if let Some(job) = job { b { class: "mr-1.5 font-semibold text-primary", "{job}" } }
                    {opening_name(&game)}
                }
            }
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
