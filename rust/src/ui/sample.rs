//! Relatório de exemplo da aba Perfil, gerado pelo app em JavaScript com partidas da base pública do Lichess (CC0) e nicks trocados.
//! Sai na fase 7, quando a aba passa a analisar partidas de verdade.
use serde::Deserialize;
use std::rc::Rc;

use crate::profile::{Report, Saved};

#[derive(Deserialize)]
pub struct Sample {
    pub saved: Saved,
    pub report: Report,
}

pub fn load() -> Rc<Sample> {
    Rc::new(serde_json::from_str(include_str!("sample.json")).expect("dados de exemplo"))
}
