//! Abas das partidas abertas, como as de um navegador. A análise segue em cada uma, mesmo fora da tela.
use dioxus::{html::input_data::MouseButton, prelude::*};

use super::components::{
    button::*,
    icons::{Check, X},
};
use super::state::{Open, State, Status};

/// Andamento em poucas palavras: "64%", "parada" ou nada, se já terminou
pub fn short_status(open: Open) -> String {
    match &*open.status.read() {
        Status::Loading => "0%".into(),
        Status::Running { done, total, .. } => format!("{}%", done * 100 / total),
        Status::Done { .. } => String::new(),
        Status::Stopped(_) => "parada".into(),
    }
}

#[component]
pub fn GameTabs() -> Element {
    let state = use_context::<State>();
    let current = state.current();
    let tabs = state.tabs.read();
    if tabs.is_empty() {
        return rsx! {};
    }
    rsx! {
        nav { class: "border-b bg-nav", "aria-label": "Partidas abertas",
            div { class: "mx-auto flex max-w-[1240px] gap-1 px-4 pt-1.5",
                for (i, tab) in tabs.iter().copied().enumerate() {
                    {
                        let on = current == Some(tab);
                        let status = short_status(tab);
                        let (opponent, rating) = tab.opponent();
                        let (ready, pct) = match &*tab.status.read() {
                            Status::Done { seen, .. } => (!seen, None),
                            Status::Running { done, total, .. } => (false, Some(done * 100 / total)),
                            _ => (false, None),
                        };
                        rsx! {
                            div {
                                key: "{tab.raw.read().url}",
                                class: "group relative -mb-px flex min-w-0 max-w-[260px] flex-1 items-center rounded-t-lg border border-b-0 text-[13px] transition-colors",
                                class: if on { "border-border bg-background" } else { "border-transparent bg-foreground/5 hover:bg-foreground/10" },
                                // sem isto o Windows entra no modo de rolagem pelo botão do meio
                                onmousedown: move |e| if e.trigger_button() == Some(MouseButton::Auxiliary) { e.prevent_default() },
                                onmouseup: move |e| if e.trigger_button() == Some(MouseButton::Auxiliary) { state.close(i) },
                                Button {
                                    class: "h-9 min-w-0 flex-1 justify-start rounded-none pr-1 pl-3 text-[13px] hover:bg-transparent active:scale-100 dark:hover:bg-transparent",
                                    variant: ButtonVariant::Ghost,
                                    title: if ready { "Análise pronta: vs {opponent}" } else { "vs {opponent}" },
                                    aria_pressed: on,
                                    onclick: move |_| state.show_tab(i),
                                    if ready { Check { class: "size-4 text-primary" } }
                                    span { class: if on { "truncate" } else { "truncate text-muted-foreground" }, "vs {opponent}" }
                                    // fora do nome, para um nome comprido não esconder o rating
                                    if let Some(rating) = rating { span { class: "font-normal text-muted-foreground", "({rating})" } }
                                    if !status.is_empty() { b { class: "ml-auto text-primary tabular-nums", "{status}" } }
                                }
                                Button {
                                    class: "mr-1 size-6 rounded-full text-muted-foreground",
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Icon,
                                    title: "Fechar",
                                    aria_label: "Fechar a partida contra {opponent}",
                                    onclick: move |_| state.close(i),
                                    X { class: "size-3.5" }
                                }
                                if let Some(pct) = pct {
                                    div { class: "absolute bottom-0 left-0 h-[3px] bg-primary", style: "width:{pct}%" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
