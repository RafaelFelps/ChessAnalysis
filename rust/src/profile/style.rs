//! Estilo de jogo: mede hábitos em cada partida e compara com jogadores do mesmo ritmo.
use shakmaty::{Color, Role};

use super::Digest;
use crate::{
    analysis::mean,
    game::{Game, Ply},
};

/// Hábitos medidos numa partida, na ordem de `Habit`. `None` quando não se aplica, como numa partida curta demais.
pub type Habits = [Option<f64>; 7];

#[derive(Clone, Copy)]
pub enum Habit {
    Checks,
    Advance,
    Captures,
    QueenTrade,
    Castled,
    OppCastle,
    TimeUse,
}

/// Média e desvio entre jogadores (cerca de 250 por ritmo), na ordem de `Habit`.
/// Calculado sobre partidas ranqueadas da base pública do Lichess (database.lichess.org, CC0).
fn baseline(time_class: &str) -> [(f64, f64); 7] {
    match time_class {
        "bullet" => [(6.7, 2.1), (30.5, 5.9), (25.0, 2.2), (37.5, 7.8), (48.5, 22.6), (15.4, 5.8), (47.3, 12.1)],
        "blitz" => [(7.2, 2.0), (30.9, 5.4), (24.2, 2.1), (36.1, 7.3), (46.7, 19.6), (14.5, 8.0), (37.5, 10.4)],
        "rapid" => [(7.8, 1.8), (32.4, 4.5), (24.8, 2.0), (38.0, 9.1), (44.3, 21.4), (14.3, 6.0), (29.9, 11.1)],
        _ => [(8.9, 2.7), (35.6, 6.4), (25.5, 2.8), (41.3, 8.5), (34.4, 19.3), (13.6, 6.0), (9.0, 10.3)],
    }
}

fn percent(moves: &[&Ply], test: impl Fn(&Ply) -> bool) -> f64 {
    100.0 * moves.iter().filter(|p| test(p)).count() as f64 / moves.len() as f64
}

pub fn style_of(game: &Game, color: Color, time_class: &str) -> Habits {
    let mine: Vec<&Ply> = game.plies.iter().filter(|p| p.color == color).collect();
    let mut out = Habits::default();
    let Some(last) = mine.last().filter(|_| mine.len() >= 12) else { return out };
    let yes = |b: bool| Some(if b { 100.0 } else { 0.0 });
    out[Habit::Checks as usize] = Some(percent(&mine, |p| p.san.contains(['+', '#'])));
    out[Habit::Captures as usize] = Some(percent(&mine, |p| p.captured.is_some()));

    // peças (não peões nem rei) levadas à metade adversária fora do final
    let pieces: Vec<&Ply> =
        mine.iter().copied().filter(|p| p.move_number <= 30 && !matches!(p.piece, Role::Pawn | Role::King)).collect();
    if pieces.len() >= 5 {
        let rank = |p: &Ply| color.fold_wb(u32::from(p.to.rank()), 7 - u32::from(p.to.rank()));
        out[Habit::Advance as usize] = Some(percent(&pieces, |p| rank(p) >= 4));
    }

    // damas fora do tabuleiro até o lance 25 (só em partidas que chegaram lá)
    if last.move_number >= 25 {
        let early = || game.plies.iter().take_while(|p| p.move_number <= 25);
        let taken = early().filter(|p| p.captured == Some(Role::Queen)).count();
        let made = early().filter(|p| p.promotion == Some(Role::Queen)).count();
        out[Habit::QueenTrade as usize] = yes(2 + made == taken);
    }

    let castle = |c: Color| game.plies.iter().find(|p| p.color == c && p.san.starts_with("O-O"));
    let long = |p: &Ply| p.san.starts_with("O-O-O");
    let (my, opp) = (castle(color), castle(!color));
    out[Habit::Castled as usize] = yes(my.is_some_and(|p| p.move_number <= 10));
    out[Habit::OppCastle as usize] = yes(my.zip(opp).is_some_and(|(a, b)| long(a) != long(b)));

    // quanto do tempo inicial já tinha gasto no lance 20
    let at_20 = mine.iter().find(|p| p.move_number == 20).and_then(|p| p.clock);
    if let (Some(clock), Some(base)) = (at_20, game.base_time.filter(|b| *b > 0.0 && time_class != "daily")) {
        out[Habit::TimeUse as usize] = Some(100.0 * (1.0 - clock / base).clamp(0.0, 1.0));
    }
    out
}

/// Média do jogador, média de referência e distância entre as duas em desvios
#[derive(Clone, Copy)]
pub struct Measure {
    pub value: f64,
    pub reference: f64,
    pub z: f64,
}

/// `None` para um hábito medido em menos de 5 partidas
pub fn style_profile(games: &[Digest]) -> [Option<Measure>; 7] {
    std::array::from_fn(|k| {
        let used: Vec<(f64, (f64, f64))> = games.iter().filter_map(|g| Some((g.style[k]?, baseline(&g.raw.time_class)[k]))).collect();
        if used.len() < 5 {
            return None;
        }
        let avg = |f: fn(&(f64, (f64, f64))) -> f64| mean(&used.iter().map(f).collect::<Vec<_>>());
        let (value, reference) = (avg(|u| u.0), avg(|u| u.1.0));
        Some(Measure { value, reference, z: (value - reference) / avg(|u| u.1.1) })
    })
}
