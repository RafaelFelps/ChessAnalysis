//! Aba Perfil: resume muitas partidas e junta tudo em causas de derrota, erros repetidos, estilo, plano e puzzles.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::sources::Site;

mod digest;
mod plan;
mod puzzles;
mod report;
mod style;

pub use digest::{Cache, Digest, GameError, Theme, digest_game, digest_key};
pub use plan::{Day, Week, build_plan};
pub use puzzles::{Puzzle, build_puzzles};
pub use report::{Example, Opening, Report, build_report};

/// O que fica guardado de uma análise de perfil. O relatório é refeito a partir dos resumos das partidas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub username: String,
    pub site: Site,
    /// Na ordem de `sources::SPEEDS`
    pub classes: Vec<String>,
    pub depth: u32,
    /// Em segundos
    pub created_at: i64,
    pub games: usize,
    /// Partidas que não puderam ser lidas
    pub failed: usize,
    pub digest_keys: Vec<String>,
    pub puzzles: Vec<Puzzle>,
    pub plan: Vec<Week>,
    pub progress: Progress,
}

impl Saved {
    /// Uma análise nova do mesmo jogador, no mesmo site e nos mesmos ritmos, toma o lugar da antiga
    pub fn id(&self) -> String {
        format!("{}:{}:{}", self.site.key(), self.username, self.classes.join("+"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Resolvido na primeira tentativa ou não, pelo id do puzzle
    pub puzzles: HashMap<String, bool>,
    /// Dias do plano concluídos
    pub days: Vec<u32>,
}
