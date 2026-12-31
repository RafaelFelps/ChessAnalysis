//! Componentes copiados do RustUI (https://github.com/rust-ui/ui, MIT). Mudanças visuais ficam no tema, não aqui.
//! Mudanças de código: `Button` com `href` usa `<a>` no lugar do `Link` do roteador, que o app não tem;
//! `Button` ganhou `aria_pressed`; `Tabs` aceita de fora o sinal da aba escolhida (`active`); os ícones vêm de `icons.rs` e os ganchos de `hooks.rs`.
#![allow(dead_code)]
pub mod badge;
pub mod button;
pub mod card;
pub mod checkbox;
pub mod collapsible;
mod hooks;
pub mod icons;
pub mod input;
pub mod progress;
pub mod select;
pub mod table;
pub mod tabs;
