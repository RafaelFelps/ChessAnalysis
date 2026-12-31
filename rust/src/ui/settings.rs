//! Configurações: preferências e análises guardadas.
use dioxus::prelude::*;

use super::{
    ANIMATIONS, ConfirmButton, DEPTHS, Heading, SettingSelect, THEMES,
    components::card::Card,
    plural,
    state::{State, with_store},
};
use crate::store::Shop;

/// 0: sem limite
const LIMITS: &[(&str, u32)] =
    &[("50 partidas", 50), ("100 partidas", 100), ("300 partidas", 300), ("1000 partidas", 1000), ("Sem limite", 0)];
/// Uma partida de 43 lances para cada lado na profundidade 16, para quando ainda não há análises daqui
const TYPICAL: f64 = 24_000.0;

#[component]
pub fn Settings() -> Element {
    let state = use_context::<State>();
    let State { depth, animation, theme, limit, analysed, .. } = state;
    let usage = |shop| with_store(|s| s.usage(shop)).unwrap_or_default();
    // lê de novo quando uma análise é guardada ou apagada
    let _ = analysed.read().len();
    let (count, bytes) = usage(Shop::Analyses);
    let (profile_count, profile_bytes) = usage(Shop::Digests);
    let average = if count > 0 { bytes as f64 / count as f64 } else { TYPICAL };
    let full = if limit() > 0 {
        format!("Com {} partidas guardadas, seriam cerca de {}.", limit(), size(average * f64::from(limit())))
    } else {
        format!("Cada 1000 partidas ocupam cerca de {}.", size(average * 1000.0))
    };
    rsx! {
        div { class: "mx-auto max-w-[720px]",
            h1 { class: "mt-3 mb-2 text-[28px] leading-tight font-bold", "Configurações" }
            Heading { "Aparência" }
            Card { class: "gap-0 p-0",
                Row { title: "Tema", text: "Cores do app. O tabuleiro e as peças são os mesmos nos dois.",
                    SettingSelect { label: "Tema", name: "theme", value: theme, options: THEMES }
                }
            }
            Heading { "Partidas" }
            Card { class: "gap-0 divide-y p-0",
                Row { title: "Profundidade da análise", text: "Quanto o Stockfish calcula em cada lance das partidas que você abre. A análise de perfil tem a escolha dela.",
                    SettingSelect { label: "Profundidade", name: "depth", value: depth, options: DEPTHS }
                }
                Row { title: "Animação das peças", text: "Velocidade com que as peças deslizam no tabuleiro.",
                    SettingSelect { label: "Animação", name: "anim", value: animation, options: ANIMATIONS }
                }
            }
            Heading { "Análises guardadas" }
            Card { class: "gap-0 divide-y p-0",
                Row {
                    title: if count > 0 { format!("{} · {}", plural(count, "partida", "partidas"), size(bytes as f64)) } else { "Nenhuma partida guardada".into() },
                    text: if count > 0 { format!("Em média, {} por partida. Partidas guardadas abrem na hora, sem analisar de novo.", size(average)) } else { "As partidas que você analisar ficam aqui e abrem na hora.".into() },
                    if count > 0 { ConfirmButton { label: "Apagar todas", title: "Apaga as análises das partidas. As da análise de perfil ficam.", onconfirm: move |()| state.forget_analyses() } }
                }
                Row { title: "Limite de partidas", text: "{full} Ao passar do limite, a próxima análise apaga as mais antigas.",
                    SettingSelect { label: "Limite de partidas", name: "limit", value: limit, options: LIMITS }
                }
                Row { title: "Análises de perfil", text: "{plural(profile_count, \"partida\", \"partidas\")} · {size(profile_bytes as f64)}. Não contam no limite. Para apagar, use a tela Análise de perfil." }
            }
            p { class: "mt-6 text-[13px] text-muted-foreground", "Versão {env!(\"CARGO_PKG_VERSION\")}" }
        }
    }
}

#[component]
fn Row(#[props(into)] title: String, #[props(into)] text: String, #[props(default)] children: Element) -> Element {
    rsx! {
        div { class: "flex items-center justify-between gap-4 p-4",
            div { b { "{title}" } p { class: "text-[13px] text-muted-foreground", "{text}" } }
            div { class: "flex-none", {children} }
        }
    }
}

/// "24 KB" ou "1,3 MB"
fn size(bytes: f64) -> String {
    if bytes < 1e6 { format!("{:.0} KB", (bytes / 1e3).ceil()) } else { format!("{:.1} MB", bytes / 1e6).replace('.', ",") }
}
