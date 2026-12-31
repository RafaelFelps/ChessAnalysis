//! Relatório da aba Perfil. Por enquanto só os tipos, com os nomes de campo do app em JavaScript.
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub games: usize,
    pub wins: usize,
    pub losses: usize,
    pub draws: usize,
    pub accuracy: Option<f64>,
    pub from: i64,
    pub to: i64,
    pub loss_report: LossReport,
    pub themes: Vec<Theme>,
    pub repeated: Vec<Repeated>,
    pub moves: Vec<RepeatedMove>,
    pub time: Option<TimeReport>,
    pub phases: Vec<PhaseAccuracy>,
    pub style: Style,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LossReport {
    pub headline: String,
    pub total: usize,
    pub causes: Vec<Cause>,
    pub endings: Vec<Ending>,
    pub had_won: usize,
    pub by_phase: ByPhase,
    pub decided: usize,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ByPhase {
    pub opening: usize,
    pub middlegame: usize,
    pub endgame: usize,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Cause {
    pub label: String,
    pub count: usize,
    pub examples: Vec<Example>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Ending {
    pub label: String,
    pub n: usize,
}

/// Uma partida e, quando há, o erro que ela ilustra
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Example {
    pub g: GameRef,
    pub e: Option<GameError>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameRef {
    pub url: String,
    pub opponent: String,
    pub time_class: String,
    pub end_time: i64,
    pub final_win: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameError {
    pub ply: usize,
    pub move_number: u32,
    pub color: char,
    pub san: String,
    pub best_san: Option<String>,
    pub w_before: f64,
    pub w_after: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Theme {
    pub label: String,
    pub tip: String,
    /// Erro sem motivo tático claro, agrupado pela fase
    pub broad: bool,
    pub count: usize,
    pub games: usize,
    pub decisive: usize,
    pub examples: Vec<Example>,
}

/// O mesmo lance ruim na mesma posição
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repeated {
    pub fen: String,
    pub color: char,
    pub move_number: u32,
    pub san: String,
    pub uci: String,
    pub best_uci: String,
    pub best_san: Option<String>,
    pub opening: String,
    pub count: usize,
    pub losses: usize,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RepeatedMove {
    pub san: String,
    pub color: char,
    pub games: usize,
    pub losses: usize,
    pub examples: Vec<Example>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeReport {
    pub low_rate: Option<f64>,
    pub ok_rate: Option<f64>,
    pub errors: usize,
    pub rushed: usize,
    pub low: usize,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PhaseAccuracy {
    pub key: String,
    pub accuracy: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Style {
    pub name: String,
    pub axes: Vec<Axis>,
    pub notes: Vec<String>,
    pub openings: Openings,
    pub ahead: usize,
    pub conversion: Option<u32>,
    pub behind: usize,
    pub resilience: Option<u32>,
    pub white: Score,
    pub black: Score,
}

/// `z`: distância da média, em desvios
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Axis {
    pub left: String,
    pub right: String,
    pub z: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Openings {
    pub w: Vec<Opening>,
    pub b: Vec<Opening>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Opening {
    pub name: String,
    pub games: usize,
    pub score: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Score {
    pub games: usize,
    pub score: u32,
}

/// Relatório salvo, com o plano e o que já foi feito
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Saved {
    pub username: String,
    pub platform: String,
    pub classes: Vec<String>,
    pub failed: usize,
    pub puzzles: Vec<Puzzle>,
    pub plan: Vec<Week>,
    pub progress: Progress,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Progress {
    /// "ok" ou "fail", pelo id do puzzle
    pub puzzles: HashMap<String, String>,
    pub days: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Week {
    pub title: String,
    pub why: String,
    pub habit: String,
    pub days: Vec<Day>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Day {
    pub n: u32,
    pub tasks: Vec<String>,
    pub puzzle: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Puzzle {
    pub id: String,
    pub fen: String,
    pub color: char,
    pub theme: String,
    pub tip: String,
    pub accepted: Vec<String>,
    pub best_san: String,
    pub line: Vec<String>,
    pub played_uci: String,
    pub played_san: String,
    pub refutation: Option<String>,
    pub loss: f64,
    pub move_number: u32,
    pub opponent: String,
    pub end_time: i64,
}
