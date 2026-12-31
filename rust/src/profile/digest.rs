//! Resumo de cada partida para o perfil: erros, tema de cada um, tempo e hábitos.
use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Color, Position, Role};
use std::{cell::RefCell, collections::HashMap, io};

use super::style::{Habits, style_of};
use crate::{
    analysis::{Class, Eval, evaluate_position, finish, judge, mean, persp},
    engine::Search,
    game::{Phase, Ply, balance, fen, parse_game, play_uci},
    sources::{LossReason, Outcome, RawGame, loss_reason, opening_name, outcome_for},
};

/// Muda quando o formato ou o critério do resumo muda, para não reaproveitar resumos antigos
const VERSION: u32 = 1;

pub fn digest_key(engine: &str, depth: u32, nick: &str, url: &str) -> String {
    format!("{VERSION}|{engine}|{depth}|{nick}|{url}")
}

/// Posição sem os contadores de lances: a mesma posição em partidas diferentes tem a mesma chave
pub fn pos_key(fen: &str) -> &str {
    fen.match_indices(' ').nth(3).map_or(fen, |(i, _)| &fen[..i])
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Digest {
    pub raw: RawGame,
    pub color: char,
    pub outcome: Outcome,
    /// Só nas derrotas
    pub reason: Option<LossReason>,
    pub opponent: String,
    pub opening: String,
    pub moves: usize,
    pub accuracy: Option<f64>,
    /// Precisão e lances na abertura, no meio-jogo e no final
    pub phases: [(Option<f64>, usize); 3],
    /// Chance de vitória no fim, a maior e a menor da partida
    pub final_win: f64,
    pub peak_win: f64,
    pub low_win: f64,
    pub errors: Vec<GameError>,
    /// Para abrir a partida depois sem analisar de novo
    pub evals: Vec<Eval>,
    pub time: TimeUse,
    pub style: Habits,
}

impl Digest {
    /// O último erro grave da derrota, cometido quando ainda havia jogo
    pub fn decisive(&self) -> Option<&GameError> {
        self.errors.iter().find(|e| e.decisive)
    }
}

/// Lances com relógio, depois do terceiro
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeUse {
    pub moves: usize,
    pub low_moves: usize,
    /// Erros graves nesses lances
    pub errors: usize,
    pub low_errors: usize,
}

/// Um lance que perdeu 5 pontos ou mais de chance de vitória
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameError {
    pub ply: usize,
    pub move_number: u32,
    pub color: char,
    pub san: String,
    pub uci: String,
    pub fen: String,
    pub phase: Phase,
    pub loss: f64,
    pub w_before: f64,
    pub w_after: f64,
    pub theme: Theme,
    pub best_uci: Option<String>,
    pub best_san: Option<String>,
    pub refutation: Option<String>,
    /// Com o relógio no fim
    pub low: bool,
    /// Rápido demais, com tempo sobrando
    pub rushed: bool,
    pub decisive: bool,
}

impl GameError {
    pub fn is_grave(&self) -> bool {
        self.loss >= 10.0
    }
}

/// Cada erro tem um único tema
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    AllowMate,
    MissMate,
    Hangs,
    BadSquare,
    BadCapture,
    MissTactic,
    AllowTactic,
    Pawn,
    King,
    Opening,
    Plan,
    Endgame,
}

impl Theme {
    /// Nome e dica
    pub const fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::AllowMate => ("Permitir mate forçado", "Antes de jogar, confira todos os xeques que o adversário tem."),
            Self::MissMate => ("Não ver um mate a seu favor", "Com o rei adversário exposto, calcule todos os xeques até o fim."),
            Self::Hangs => ("Deixar peça desprotegida", "Antes de soltar a peça, veja o que o seu lance deixou de defender."),
            Self::BadSquare => ("Colocar a peça onde ela é capturada", "Confira quem ataca a casa de destino antes de jogar."),
            Self::BadCapture => ("Capturas que perdem material", "Conte atacantes e defensores, e calcule a recaptura antes de tomar."),
            Self::MissTactic => {
                ("Não ver um ganho de material", "A cada lance do adversário, liste xeques, capturas e ameaças disponíveis para você.")
            }
            Self::AllowTactic => (
                "Permitir uma tática do adversário",
                "Procure garfos, cravadas e ataques duplos contra você antes de confirmar o lance.",
            ),
            Self::Pawn => ("Entregar um peão", "Confira se todos os seus peões continuam defendidos depois do lance."),
            Self::King => ("Enfraquecer o próprio rei", "Evite mover os peões na frente do rei sem um motivo concreto."),
            Self::Opening => ("Outros erros de abertura", "Revise as linhas que você mais joga e as posições em que já errou."),
            Self::Plan => ("Outros erros de meio-jogo", "Sem tática na posição, melhore a sua pior peça."),
            Self::Endgame => ("Outros erros de final", "Ative o rei e estude os finais básicos de peões e torres."),
        }
    }

    /// Sem um motivo tático claro, agrupado pela fase da partida
    pub fn is_broad(self) -> bool {
        matches!(self, Self::Opening | Self::Plan | Self::Endgame)
    }
}

/// Avaliações das posições de abertura, que se repetem muito entre partidas
pub type Cache = RefCell<HashMap<String, Eval>>;

/// `nick`: em minúsculas. `None` se o PGN não puder ser lido ou se o jogador não chegou a jogar; erro só se o motor falhar.
pub async fn digest_game(
    raw: &RawGame,
    nick: &str,
    depth: u32,
    cache: &Cache,
    analyse: &impl AsyncFn(String, u32) -> io::Result<Search>,
) -> io::Result<Option<Digest>> {
    let Ok(mut game) = parse_game(raw.pgn.as_deref().unwrap_or_default()) else { return Ok(None) };
    let color = if raw.white.username.to_lowercase() == nick { Color::White } else { Color::Black };
    if game.plies.iter().all(|p| p.color != color) {
        return Ok(None);
    }
    let mut evals = Vec::with_capacity(game.plies.len() + 1);
    for (i, pos) in std::iter::once(&game.start).chain(game.plies.iter().map(|p| &p.after)).enumerate() {
        let key = (i <= 24).then(|| pos_key(&fen(pos)).to_string());
        let known = key.as_ref().and_then(|k| cache.borrow().get(k).cloned());
        let eval = match known {
            Some(eval) => eval,
            None => evaluate_position(pos, depth, analyse).await?,
        };
        if let Some(key) = key.filter(|_| !eval.terminal) {
            cache.borrow_mut().insert(key, eval.clone());
        }
        evals.push(eval);
    }
    for i in 0..game.plies.len() {
        judge(&mut game.plies, i, &evals[i], &evals[i + 1]);
    }
    finish(&mut game, evals);

    let mine: Vec<&Ply> = game.plies.iter().filter(|p| p.color == color).collect();
    let wins: Vec<f64> = game.evals.iter().map(|e| persp(color, e.win)).collect();
    let base = game.base_time.filter(|b| *b > 0.0 && raw.time_class != "daily");
    // relógio e tempo gasto nos lances que contam
    let timed = |p: &Ply| Some((p.clock?, p.time_spent?)).filter(|_| base.is_some() && p.move_number > 3);
    let spent: Vec<f64> = mine.iter().filter_map(|p| Some(timed(p)?.1)).collect();
    let average = if spent.is_empty() { 0.0 } else { mean(&spent) };
    let base = base.unwrap_or(0.0);
    let bullet = raw.time_class == "bullet";
    let low_limit = if bullet { 10.0 } else { (base * 0.1).max(20.0) };
    let is_low = |p: &Ply| timed(p).is_some_and(|(clock, _)| clock < low_limit);
    let is_rushed = |p: &Ply| !bullet && timed(p).is_some_and(|(clock, time)| clock >= base * 0.2 && time < (average * 0.4).max(2.0));

    let mut errors: Vec<GameError> = vec![];
    for p in &mine {
        let Some(j) = p.judged.as_ref().filter(|j| j.loss >= 5.0 && j.cls != Class::Forced) else { continue };
        errors.push(GameError {
            ply: p.index,
            move_number: p.move_number,
            color: color.char(),
            san: p.san.clone(),
            uci: p.uci.clone(),
            fen: fen(&p.before),
            phase: p.phase,
            loss: j.loss,
            w_before: j.w_before,
            w_after: j.w_after,
            theme: theme_of(p, &game.plies, &game.evals),
            best_uci: game.evals[p.index].best.clone(),
            best_san: j.best_san.clone(),
            refutation: j.refutation.clone(),
            low: is_low(p),
            rushed: is_rushed(p),
            decisive: false,
        });
    }
    let time = TimeUse {
        moves: spent.len(),
        low_moves: mine.iter().filter(|p| is_low(p)).count(),
        errors: errors.iter().filter(|e| e.is_grave() && timed(&game.plies[e.ply]).is_some()).count(),
        low_errors: errors.iter().filter(|e| e.is_grave() && e.low).count(),
    };

    let final_win = wins[wins.len() - 1];
    let outcome = outcome_for(raw, nick);
    let reason = (outcome == Outcome::Loss).then(|| loss_reason(raw, nick));
    // perder no tempo com a posição em jogo não foi culpa de um lance
    if reason.is_some_and(|r| r != LossReason::Time || final_win < 40.0)
        && let Some(e) = errors.iter_mut().rev().find(|e| e.is_grave() && e.w_before >= 40.0)
    {
        e.decisive = true;
    }

    let summary = game.summary.as_ref().expect("resumida acima").get(color);
    let mut evals = game.evals.clone();
    evals.iter_mut().flat_map(|e| &mut e.lines).for_each(|l| l.pv.truncate(8));
    Ok(Some(Digest {
        color: color.char(),
        outcome,
        reason,
        opponent: color.fold_wb(&raw.black, &raw.white).username.clone(),
        opening: opening_name(raw),
        moves: mine.len(),
        accuracy: summary.accuracy,
        phases: summary.phases.map(|p| (p.accuracy, p.moves)),
        final_win,
        peak_win: wins.iter().copied().fold(f64::MIN, f64::max),
        low_win: wins.iter().copied().fold(f64::MAX, f64::min),
        errors,
        evals,
        time,
        style: style_of(&game, color, &raw.time_class),
        raw: raw.clone(),
    }))
}

/// Variação de material (em pontos, para `color`) ao seguir uma linha.
/// Mede sempre depois de um lance do adversário, para contar a recaptura dele.
fn material_swing(pos: &Chess, eval: &Eval, color: Color, start: i32) -> i32 {
    let mut pos = pos.clone();
    let mut swing = balance(&pos, color) - start;
    let closing = usize::from(pos.turn() == color); // a linha fecha num lance do adversário
    for (k, uci) in eval.lines.first().map_or(&[][..], |l| &l.pv).iter().take(7).enumerate() {
        if play_uci(&mut pos, uci).is_none() {
            break;
        }
        if k % 2 == closing {
            swing = balance(&pos, color) - start;
        }
    }
    swing
}

fn weakens_king(p: &Ply, plies: &[Ply]) -> bool {
    if p.phase == Phase::Endgame {
        return false;
    }
    if p.piece == Role::King && !p.san.starts_with("O-O") {
        return true;
    }
    let castle = plies[..p.index].iter().find(|x| x.color == p.color && x.san.starts_with("O-O"));
    let Some(castle) = castle.filter(|_| p.piece == Role::Pawn) else { return false };
    let files = if castle.san.starts_with("O-O-O") { "abc" } else { "fgh" };
    files.contains(p.from.file().char())
}

/// O tema do erro, do mais concreto para o mais geral
fn theme_of(p: &Ply, plies: &[Ply], evals: &[Eval]) -> Theme {
    let j = p.judged.as_ref().expect("lance já classificado");
    if j.allowed_mate.is_some() {
        return Theme::AllowMate;
    }
    if j.missed_mate.is_some() {
        return Theme::MissMate;
    }
    if j.hung_piece.is_some() {
        return match &j.refutation {
            _ if p.captured.is_some() => Theme::BadCapture,
            Some(r) if r.contains(&format!("x{}", p.to)) => Theme::BadSquare,
            _ => Theme::Hangs,
        };
    }
    // compara o material no fim da melhor linha com o do fim da linha que o lance permitiu
    let start = balance(&p.before, p.color);
    let best = material_swing(&p.before, &evals[p.index], p.color, start);
    let actual = material_swing(&p.after, &evals[p.index + 1], p.color, start);
    if best - actual >= 2 {
        return if actual <= -2 || best < 2 { Theme::AllowTactic } else { Theme::MissTactic };
    }
    if weakens_king(p, plies) {
        return Theme::King;
    }
    if best - actual >= 1 {
        return Theme::Pawn;
    }
    match p.phase {
        Phase::Opening => Theme::Opening,
        Phase::Middlegame => Theme::Plan,
        Phase::Endgame => Theme::Endgame,
    }
}
