//! Dados de exemplo das telas, gerados pelo app em JavaScript com partidas da base pública do Lichess (CC0) e nicks trocados.
//! Sai na fase 4, quando as telas passam a usar os dados de verdade.
use serde::Deserialize;
use std::rc::Rc;

use super::moves::Variation;
use crate::{
    analysis::{Eval, judge, restore_analysis},
    game::{Game, Ply, parse_game},
    profile::{Report, Saved},
    sources::{RawGame, opening_name},
};

#[derive(Deserialize)]
pub struct Sample {
    pub player: Player,
    pub games: Vec<RawGame>,
    pub review: Review,
    pub saved: Saved,
    pub report: Report,
}

#[derive(Clone, PartialEq, Deserialize)]
pub struct Player {
    pub name: String,
    pub ratings: Vec<(String, u32)>,
}

#[derive(Deserialize)]
pub struct Review {
    pub game: usize,
    evals: Vec<Eval>,
    pub info: String,
    line: Line,
}

#[derive(Deserialize)]
struct Line {
    base: usize,
    moves: Vec<String>,
    evals: Vec<Eval>,
}

pub fn load() -> Rc<Sample> {
    Rc::new(serde_json::from_str(include_str!("sample.json")).expect("dados de exemplo"))
}

impl Sample {
    pub fn review_raw(&self) -> &RawGame {
        &self.games[self.review.game]
    }

    pub fn review_game(&self) -> Game {
        let raw = self.review_raw();
        let mut game = parse_game(raw.pgn.as_deref().unwrap_or_default()).expect("PGN de exemplo");
        game.time_class = raw.time_class.clone();
        game.opening = opening_name(raw);
        restore_analysis(&mut game, self.review.evals.clone(), vec![]).expect("análise de exemplo");
        game
    }

    pub fn variation(&self, game: &Game) -> Variation {
        let line = &self.review.line;
        let mut moves: Vec<Ply> = vec![];
        for (i, uci) in line.moves.iter().enumerate() {
            let pos = moves.last().map_or(&game.plies[line.base - 1].after, |p| &p.after);
            let m = uci.parse::<shakmaty::uci::UciMove>().expect("UCI").to_move(pos).expect("lance legal");
            moves.push(Ply::new(pos, m, line.base + i));
            judge(&mut moves, i, &line.evals[i], &line.evals[i + 1]);
        }
        Variation { base: line.base, moves, evals: line.evals.clone() }
    }
}
