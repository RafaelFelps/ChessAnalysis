//! Partidas do chess.com e do Lichess, no mesmo formato para o resto do app.
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Deserializer, Serialize};

/// Uma partida como a API do chess.com manda; as do Lichess são convertidas para isto.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RawGame {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    pub url: String,
    pub pgn: Option<String>,
    pub time_class: String,
    pub time_control: String,
    pub end_time: i64,
    pub white: Side,
    pub black: Side,
    pub eco: Option<String>,
    #[serde(rename = "openingName", skip_serializing_if = "Option::is_none")]
    pub opening_name: Option<String>,
    pub termination: Option<String>,
    pub status: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Side {
    pub username: String,
    #[serde(deserialize_with = "number_or_none")]
    pub rating: Option<f64>,
    pub result: String,
}

/// Jogador sem rating vem como "?"
fn number_or_none<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_f64())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

/// Resultado para `username`, já em minúsculas
pub fn outcome_for(g: &RawGame, username: &str) -> Outcome {
    let me = if g.white.username.to_lowercase() == username { &g.white } else { &g.black };
    match me.result.as_str() {
        "win" => Outcome::Win,
        "agreed" | "repetition" | "stalemate" | "insufficient" | "50move" | "timevsinsufficient" => Outcome::Draw,
        _ => Outcome::Loss,
    }
}

/// Nome da abertura; no chess.com ele sai do endereço (".../openings/Italian-Game-3.Nf3" vira "Italian Game")
pub fn opening_name(g: &RawGame) -> String {
    if let Some(name) = &g.opening_name {
        return name.clone();
    }
    let slug = g.eco.as_deref().and_then(|e| e.split("/openings/").nth(1)).unwrap_or("");
    let slug = slug.split("...").next().unwrap_or("");
    let is_move = |w: &&str| w.trim_start_matches('.').starts_with(|c: char| c.is_ascii_digit());
    let name = slug.split('-').take_while(|w| !is_move(w)).collect::<Vec<_>>().join(" ");
    percent_decode_str(&name).decode_utf8_lossy().into()
}
