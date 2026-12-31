//! Abas das partidas abertas, como as de um navegador. A análise segue em cada uma, mesmo fora da tela.
use dioxus::prelude::*;

use super::components::{
    button::*,
    icons::{Check, X},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Progress {
    Queued,
    Running(u32),
    /// Pronta e ainda não vista
    Ready,
    Seen,
}

#[derive(Clone, Copy, PartialEq)]
pub struct GameTab {
    pub opponent: &'static str,
    pub progress: Progress,
}

/// `active`: a aba na tela, se a tela for a de uma partida
#[component]
pub fn GameTabs(tabs: Vec<GameTab>, active: Option<usize>, onopen: EventHandler<usize>, onclose: EventHandler<usize>) -> Element {
    if tabs.is_empty() {
        return rsx! {};
    }
    rsx! {
        nav { class: "border-b bg-[#171614]", "aria-label": "Partidas abertas",
            div { class: "mx-auto flex max-w-[1240px] gap-1 px-4 pt-1.5",
                for (i, tab) in tabs.into_iter().enumerate() {
                    {
                        let on = active == Some(i);
                        let (status, title) = match tab.progress {
                            Progress::Queued => ("na fila".to_string(), "Na fila para analisar"),
                            Progress::Running(pct) => (format!("{pct}%"), "Analisando"),
                            Progress::Ready => (String::new(), "Análise pronta"),
                            Progress::Seen => (String::new(), "Analisada"),
                        };
                        rsx! {
                            div {
                                key: "{tab.opponent}",
                                class: "group relative -mb-px flex min-w-0 max-w-[230px] flex-1 items-center rounded-t-lg border border-b-0 text-[13px] transition-colors",
                                class: if on { "border-border bg-background" } else { "border-transparent bg-white/5 hover:bg-white/10" },
                                Button {
                                    class: "h-9 min-w-0 flex-1 justify-start rounded-none pr-1 pl-3 text-[13px] hover:bg-transparent active:scale-100 dark:hover:bg-transparent",
                                    variant: ButtonVariant::Ghost,
                                    title: "{title}: vs {tab.opponent}",
                                    aria_pressed: on,
                                    onclick: move |_| onopen.call(i),
                                    if tab.progress == Progress::Ready { Check { class: "size-4 text-primary" } }
                                    span { class: if on { "truncate" } else { "truncate text-muted-foreground" }, "vs {tab.opponent}" }
                                    if !status.is_empty() { b { class: "ml-auto text-xs text-primary tabular-nums", "{status}" } }
                                }
                                Button {
                                    class: "mr-1 size-6 rounded-full text-muted-foreground",
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Icon,
                                    title: "Fechar",
                                    aria_label: "Fechar a partida contra {tab.opponent}",
                                    onclick: move |_| onclose.call(i),
                                    X { class: "size-3.5" }
                                }
                                if let Progress::Running(pct) = tab.progress {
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
