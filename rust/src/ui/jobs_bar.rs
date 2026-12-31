//! Faixa abaixo do topo com as análises que continuam fora da tela.
use dioxus::prelude::*;

use super::components::{button::*, icons::X};

#[component]
pub fn JobsBar(onopen: EventHandler<()>) -> Element {
    // (andamento, adversário, % feito; 100 = pronta)
    let mut jobs =
        use_signal(|| vec![("Analisando 64%", "Adversario2", 64), ("Na fila", "Adversario5", 0), ("Análise pronta", "Adversario4", 100)]);
    if jobs.read().is_empty() {
        return rsx! {};
    }
    rsx! {
        section { class: "mx-auto flex max-w-[1240px] flex-wrap gap-2 px-4 pt-3", "aria-label": "Análises em segundo plano",
            for (i, (label, opponent, pct)) in jobs().into_iter().enumerate() {
                div {
                    key: "{opponent}",
                    class: if pct == 100 { "relative flex items-center overflow-hidden rounded-lg border border-primary bg-secondary text-[13px]" }
                        else { "relative flex items-center overflow-hidden rounded-lg border bg-secondary text-[13px]" },
                    Button { class: "rounded-none pr-2 text-[13px]", variant: ButtonVariant::Ghost, title: "Abrir esta partida", onclick: move |_| onopen.call(()),
                        b { class: "tabular-nums", "{label}" }
                        span { class: "text-muted-foreground", "vs {opponent}" }
                    }
                    Button {
                        class: "rounded-none text-muted-foreground",
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        aria_label: if pct == 100 { "Dispensar o aviso" } else { "Cancelar a análise" },
                        onclick: move |_| { jobs.write().remove(i); },
                        X {}
                    }
                    if pct < 100 { div { class: "absolute bottom-0 left-0 h-[3px] bg-primary", style: "width:{pct}%" } }
                }
            }
        }
    }
}
