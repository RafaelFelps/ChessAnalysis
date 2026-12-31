use dioxus::prelude::*;

use super::{
    SiteChoice,
    components::{button::*, input::*},
};

#[component]
pub fn Search(onsearch: EventHandler<()>) -> Element {
    rsx! {
        section { class: "mx-auto mt-[10vh] max-w-[620px] text-center",
            h1 { class: "mb-3 text-[38px] leading-[1.15] font-bold", "Descubra onde você está perdendo pontos" }
            p { class: "text-muted-foreground",
                "Digite seu usuário do chess.com ou do Lichess, escolha uma partida e receba a análise lance a lance com o Stockfish — brilhantes, erros, chances perdidas e onde melhorar."
            }
            div { class: "mt-5", SiteChoice {} }
            form { class: "mt-3.5 flex gap-2", onsubmit: move |e| { e.prevent_default(); onsearch.call(()) },
                Input { class: "h-12 bg-card md:text-base", placeholder: "Seu nick no chess.com", required: true }
                Button { class: "h-12 px-5 text-[15px] font-bold", button_type: "submit", "Buscar partidas" }
            }
        }
        section { class: "mx-auto mt-10 flex max-w-[620px] items-center justify-center gap-2.5 text-[13px]",
            span { class: "text-muted-foreground", "Versão {env!(\"CARGO_PKG_VERSION\")}" }
            Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, "Verificar atualizações" }
        }
    }
}
