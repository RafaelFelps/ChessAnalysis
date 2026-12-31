//! Puzzles tirados dos erros: cada um é conferido com uma busca mais funda e só fica se tiver resposta clara.
use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use shakmaty::Color;
use std::{
    collections::{HashMap, HashSet},
    io,
    pin::pin,
};

use super::digest::{Digest, GameError, Theme, pos_key};
use crate::{
    analysis::{EvalLine, evaluate_position, persp},
    engine::Search,
    game::{from_fen, pv_to_san},
};

const DEPTH: u32 = 16;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Puzzle {
    pub id: String,
    pub url: String,
    pub ply: usize,
    pub fen: String,
    pub color: char,
    pub theme: Theme,
    /// Todo lance praticamente tão bom quanto o melhor, que é o primeiro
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

/// Erros que podem virar puzzle, dos melhores para os piores
fn candidates(games: &[Digest]) -> Vec<(&Digest, &GameError)> {
    let mut seen = HashSet::new();
    let mut list: Vec<(f64, &Digest, &GameError)> = vec![];
    for g in games {
        for e in &g.errors {
            if e.loss < 15.0 || e.w_before < 45.0 || e.best_uci.is_none() || !seen.insert(pos_key(&e.fen)) {
                continue;
            }
            let concrete = if matches!(e.theme, Theme::Opening | Theme::Plan) { 0.0 } else { 15.0 };
            list.push((e.loss.min(50.0) + concrete + if e.decisive { 25.0 } else { 0.0 }, g, e));
        }
    }
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    // no máximo 2 por partida na frente da fila; o resto só entra se faltar
    let mut per_game: HashMap<&str, u32> = HashMap::new();
    let (first, rest): (Vec<_>, Vec<_>) = list.into_iter().map(|(_, g, e)| (g, e)).partition(|(g, _)| {
        let n = per_game.entry(&g.raw.url).or_default();
        *n += 1;
        *n <= 2
    });
    [first, rest].concat()
}

/// Até `count` puzzles, com `parallel` buscas de cada vez. `analyse` precisa devolver as 3 melhores linhas.
pub async fn build_puzzles(
    games: &[Digest],
    count: usize,
    parallel: usize,
    analyse: impl AsyncFn(String, u32) -> io::Result<Search>,
    mut progress: impl FnMut(usize),
) -> io::Result<Vec<Puzzle>> {
    let queue = candidates(games).into_iter().take(count * 5);
    let mut found = pin!(stream::iter(queue).map(|(g, e)| check(g, e, &analyse)).buffered(parallel));
    let mut puzzles = vec![];
    while puzzles.len() < count
        && let Some(puzzle) = found.next().await
    {
        if let Some(puzzle) = puzzle? {
            puzzles.push(puzzle);
            progress(puzzles.len());
        }
    }
    Ok(puzzles)
}

/// `None` se não há resposta clara: muitos lances servem, a alternativa é quase igual ou o erro não se confirmou
async fn check(g: &Digest, e: &GameError, analyse: &impl AsyncFn(String, u32) -> io::Result<Search>) -> io::Result<Option<Puzzle>> {
    let Some(pos) = from_fen(&e.fen) else { return Ok(None) };
    let eval = evaluate_position(&pos, DEPTH, analyse).await?;
    let color = if e.color == 'w' { Color::White } else { Color::Black };
    let Some(best) = eval.lines.first() else { return Ok(None) };
    let top = persp(color, best.win);
    let behind = |l: &EvalLine| top - persp(color, l.win);
    let (accepted, others): (Vec<_>, Vec<_>) = eval.lines.iter().partition(|l| behind(l) <= 3.0);
    let close = |l: Option<&&EvalLine>| l.is_none_or(|l| behind(l) < 10.0);
    let played = eval.lines.iter().find(|l| l.pv.first() == Some(&e.uci));
    if top < 45.0 || accepted.len() > 2 || close(others.first()) || played.is_some_and(|l| behind(l) < 10.0) {
        return Ok(None);
    }
    let line = pv_to_san(&pos, &best.pv, 7);
    let Some(best_san) = line.first().cloned() else { return Ok(None) };
    Ok(Some(Puzzle {
        id: format!("{}#{}", g.raw.url, e.ply),
        url: g.raw.url.clone(),
        ply: e.ply,
        fen: e.fen.clone(),
        color: e.color,
        theme: e.theme,
        accepted: accepted.iter().filter_map(|l| l.pv.first().cloned()).collect(),
        best_san,
        line,
        played_uci: e.uci.clone(),
        played_san: e.san.clone(),
        refutation: e.refutation.clone(),
        loss: e.loss,
        move_number: e.move_number,
        opponent: g.opponent.clone(),
        end_time: g.raw.end_time,
    }))
}
