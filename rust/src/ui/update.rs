//! A versão e o botão Verificar atualizações, no rodapé da tela Início
use dioxus::prelude::*;

use super::components::button::*;
use crate::update::{RELEASES, Release, check, install};

#[component]
pub fn Update() -> Element {
    let mut busy = use_signal(|| false);
    let mut status = use_signal(String::new);
    let mut found = use_signal(|| None::<Release>);
    let look = move |_| {
        busy.set(true);
        status.set(String::new());
        spawn(async move {
            match check().await {
                Ok(None) => status.set("Você já tem a versão mais recente.".into()),
                Ok(new) => found.set(new),
                Err(e) => status.set(e),
            }
            busy.set(false);
        });
    };
    let update = move |_| {
        let Some(release) = found() else { return };
        busy.set(true);
        spawn(async move {
            let mut last = None;
            let result = install(&release, |percent| {
                if last.replace(percent) != Some(percent) {
                    status.set(format!("Baixando: {percent}%. O app fecha e abre de novo sozinho."));
                }
            });
            if let Err(e) = result.await {
                status.set(e);
            }
            busy.set(false);
        });
    };
    rsx! {
        span { class: "text-muted-foreground", "Versão {env!(\"CARGO_PKG_VERSION\")}" }
        match found() {
            None => rsx! { Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, disabled: busy(), onclick: look, if busy() { "Verificando…" } else { "Verificar atualizações" } } },
            Some(new) if new.can_install() => rsx! { Button { size: ButtonSize::Sm, disabled: busy(), onclick: update, "Atualizar para a {new.version()}" } },
            Some(new) => rsx! { a { class: "font-semibold text-primary underline", href: RELEASES, "Baixar a versão {new.version()}" } },
        }
        span { class: "text-muted-foreground", role: "status", "{status}" }
    }
}
