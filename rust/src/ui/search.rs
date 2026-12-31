use dioxus::prelude::*;

use super::{
    Screen, SiteChoice,
    components::{button::*, input::*},
    state::{State, pref, set_pref},
};
use crate::sources::{Account, Site};

#[component]
pub fn Search() -> Element {
    let State { mut screen, mut account, .. } = use_context();
    let site =
        use_signal(|| if pref::<String>("lastPlatform").as_deref() == Some(Site::Lichess.key()) { Site::Lichess } else { Site::ChessCom });
    // O campo só recebe o nick salvo; o que é digitado nunca volta para ele, senão digitar rápido perde letras
    let mut saved = use_signal(String::new);
    let mut typed = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    use_effect(move || {
        let nick: String = pref(&last_user(site())).unwrap_or_default();
        saved.set(nick.clone());
        typed.set(nick);
    });

    let search = move |e: FormEvent| {
        e.prevent_default();
        let (site, name) = (site(), typed.peek().trim().to_lowercase());
        if name.is_empty() || busy() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        spawn(async move {
            match Account::find(site, &name).await {
                Ok(a) => {
                    set_pref("lastPlatform", &site.key());
                    set_pref(&last_user(site), &name);
                    account.set(Some(a));
                    screen.set(Screen::Games);
                }
                Err(e) => {
                    busy.set(false);
                    error.set(e);
                }
            }
        });
    };
    rsx! {
        section { class: "mx-auto mt-[10vh] max-w-[620px] text-center",
            h1 { class: "mb-3 text-[38px] leading-[1.15] font-bold", "Descubra onde você está perdendo pontos" }
            p { class: "text-muted-foreground",
                "Digite seu usuário do chess.com ou do Lichess, escolha uma partida e receba a análise lance a lance com o Stockfish — brilhantes, erros, chances perdidas e onde melhorar."
            }
            div { class: "mt-5", SiteChoice { site } }
            form { class: "mt-3.5 flex gap-2", onsubmit: search,
                Input { class: "h-12 bg-card md:text-base", placeholder: "Seu nick no {site().name()}", required: true, value: saved(), oninput: move |e: FormEvent| typed.set(e.value()) }
                Button { class: "h-12 px-5 text-[15px] font-bold", button_type: "submit", disabled: busy(), if busy() { "Buscando…" } else { "Buscar partidas" } }
            }
            if !error.read().is_empty() { p { class: "mt-3 text-[#ff7769]", role: "alert", "{error}" } }
        }
        section { class: "mx-auto mt-10 flex max-w-[620px] items-center justify-center gap-2.5 text-[13px]",
            span { class: "text-muted-foreground", "Versão {env!(\"CARGO_PKG_VERSION\")}" }
        }
    }
}

fn last_user(site: Site) -> String {
    format!("lastUser:{}", site.key())
}
