//! Leitura do PGN: lances, fases, relógio e tempo por lance.
use pgn_reader::{RawTag, Reader, SanPlus, Visitor};
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Move, Position, Role, Square, fen::Fen, uci::UciMove};
use std::{collections::HashMap, ops::ControlFlow};

use crate::analysis::{Class, Eval, Summary};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Opening,
    Middlegame,
    Endgame,
}

/// Um lance. A partir de `judged`, os campos só valem depois da avaliação.
#[derive(Clone, Debug, PartialEq)]
pub struct Ply {
    pub index: usize,
    pub san: String,
    pub uci: String,
    pub from: Square,
    pub to: Square,
    pub piece: Role,
    pub color: Color,
    pub captured: Option<Role>,
    pub promotion: Option<Role>,
    pub before: Chess,
    pub after: Chess,
    pub move_number: u32,
    pub phase: Phase,
    pub legal_count: usize,
    pub clock: Option<f64>,
    pub time_spent: Option<f64>,
    pub judged: Option<Judged>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Judged {
    pub cls: Class,
    pub w_before: f64,
    pub w_after: f64,
    pub loss: f64,
    pub accuracy: f64,
    pub is_best: bool,
    pub best_san: Option<String>,
    pub best_line: Vec<String>,
    pub refutation: Option<String>,
    pub hung_piece: Option<Role>,
    pub allowed_mate: Option<u32>,
    pub missed_mate: Option<u32>,
    pub brilliant: Option<Brilliant>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Brilliant {
    pub idea: String,
    pub line: Vec<String>,
}

impl Ply {
    pub fn new(before: &Chess, m: Move, index: usize) -> Self {
        let mut after = before.clone();
        let san = SanPlus::from_move_and_play_unchecked(&mut after, m).to_string();
        // no roque, a casa de chegada é a do rei (g1), e não a da torre
        let uci = UciMove::from_standard(m);
        let UciMove::Normal { from, to, promotion } = uci else { unreachable!("xadrez comum não tem outro tipo de lance") };
        let move_number = before.fullmoves().get();
        let phase = if non_pawn_material(before) <= 26 {
            Phase::Endgame
        } else if move_number <= 12 {
            Phase::Opening
        } else {
            Phase::Middlegame
        };
        Self {
            index,
            san,
            uci: uci.to_string(),
            from,
            to,
            piece: m.role(),
            color: before.turn(),
            captured: m.capture(),
            promotion,
            before: before.clone(),
            after,
            move_number,
            phase,
            legal_count: before.legal_moves().len(),
            clock: None,
            time_spent: None,
            judged: None,
        }
    }

    /// "12. Nf3" ou "12... Nf6"
    pub fn label(&self) -> String {
        format!("{}{} {}", self.move_number, self.color.fold_wb(".", "..."), self.san)
    }

    pub fn cls(&self) -> Option<Class> {
        self.judged.as_ref().map(|j| j.cls)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub headers: HashMap<String, String>,
    pub start: Chess,
    pub plies: Vec<Ply>,
    pub base_time: Option<f64>,
    pub time_class: String,
    pub opening: String,
    /// Uma avaliação por posição (lances + 1); vazio até a análise terminar.
    pub evals: Vec<Eval>,
    /// Brancas e pretas, depois da análise.
    pub summary: Option<shakmaty::ByColor<Summary>>,
}

pub fn value(role: Role) -> i32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 0,
    }
}

/// Material de `color` menos o do adversário.
pub fn balance(pos: &Chess, color: Color) -> i32 {
    pos.board().iter().map(|(_, p)| if p.color == color { value(p.role) } else { -value(p.role) }).sum()
}

fn non_pawn_material(pos: &Chess) -> i32 {
    pos.board().iter().filter(|(_, p)| p.role != Role::Pawn).map(|(_, p)| value(p.role)).sum()
}

pub fn fen(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

pub fn from_fen(text: &str) -> Option<Chess> {
    text.parse::<Fen>().ok()?.into_position(CastlingMode::Standard).ok()
}

/// Joga um lance UCI, se for legal.
pub fn play_uci(pos: &mut Chess, uci: &str) -> Option<Move> {
    let m = uci.parse::<UciMove>().ok()?.to_move(pos).ok()?;
    pos.play_unchecked(m);
    Some(m)
}

pub fn pv_to_san(pos: &Chess, pv: &[String], max: usize) -> Vec<String> {
    let mut pos = pos.clone();
    pv.iter()
        .take(max)
        .map_while(|u| {
            let m = u.parse::<UciMove>().ok()?.to_move(&pos).ok()?;
            Some(SanPlus::from_move_and_play_unchecked(&mut pos, m).to_string())
        })
        .collect()
}

struct PgnVisitor;

type Headers = HashMap<String, String>;

impl Visitor for PgnVisitor {
    type Tags = Headers;
    type Movetext = (Game, Chess);
    type Output = Result<Game, String>;

    fn begin_tags(&mut self) -> ControlFlow<Self::Output, Headers> {
        ControlFlow::Continue(Headers::new())
    }

    fn tag(&mut self, tags: &mut Headers, name: &[u8], value: RawTag<'_>) -> ControlFlow<Self::Output> {
        tags.insert(String::from_utf8_lossy(name).into(), value.decode_utf8_lossy().into());
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, headers: Headers) -> ControlFlow<Self::Output, Self::Movetext> {
        let start = match headers.get("FEN") {
            None => Chess::default(),
            Some(f) => match from_fen(f) {
                Some(pos) => pos,
                None => return ControlFlow::Break(Err("Posição inicial inválida no PGN.".into())),
            },
        };
        ControlFlow::Continue((Game { headers, start: start.clone(), ..Game::default() }, start))
    }

    fn san(&mut self, (game, pos): &mut Self::Movetext, san: SanPlus) -> ControlFlow<Self::Output> {
        match san.san.to_move(pos) {
            Ok(m) => {
                let ply = Ply::new(pos, m, game.plies.len());
                *pos = ply.after.clone();
                game.plies.push(ply);
                ControlFlow::Continue(())
            }
            Err(_) => ControlFlow::Break(Err(format!("Lance inválido no PGN: {san}"))),
        }
    }

    fn begin_variation(&mut self, _: &mut Self::Movetext) -> ControlFlow<Self::Output, pgn_reader::Skip> {
        ControlFlow::Continue(pgn_reader::Skip(true))
    }

    fn end_game(&mut self, (game, _): Self::Movetext) -> Self::Output {
        Ok(game)
    }
}

pub fn parse_game(pgn: &str) -> Result<Game, String> {
    let mut game = Reader::new(pgn.as_bytes()).read_game(&mut PgnVisitor).map_err(|e| e.to_string())?.ok_or("PGN vazio.")??;

    let clocks: Vec<f64> = pgn.split("%clk").skip(1).filter_map(parse_clock).collect();
    if clocks.len() == game.plies.len() {
        for (ply, clock) in game.plies.iter_mut().zip(&clocks) {
            ply.clock = Some(*clock);
        }
    }

    // "600+5"; partidas diárias ("1/259200") ficam sem tempo base
    let control = game.headers.get("TimeControl").map_or("", String::as_str);
    let (base, inc) = control.split_once('+').unwrap_or((control, ""));
    game.base_time = if base.is_empty() { Some(0.0) } else { base.trim().parse().ok() };
    let inc: f64 = inc.trim().parse().unwrap_or(0.0);
    for i in 0..game.plies.len() {
        let previous = if i >= 2 { game.plies[i - 2].clock } else { game.base_time };
        if let (Some(previous), Some(clock)) = (previous, game.plies[i].clock) {
            game.plies[i].time_spent = Some((previous - clock + inc).max(0.0));
        }
    }
    Ok(game)
}

/// " 0:09:57.3] ..." em segundos
fn parse_clock(text: &str) -> Option<f64> {
    let end = text.find([']', '}'])?;
    let mut parts = text[..end].trim().splitn(3, ':').map(|p| p.parse::<f64>().ok());
    Some(parts.next()?? * 3600.0 + parts.next()?? * 60.0 + parts.next()??)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_por_lance_usa_o_incremento() {
        let g = parse_game("[TimeControl \"60+2\"]\n\n1. e4 {[%clk 0:00:58.5]} e5 {[%clk 0:01:00]} 2. Nf3 {[%clk 0:00:50]} *").unwrap();
        assert_eq!(g.plies.iter().map(|p| p.time_spent.unwrap()).collect::<Vec<_>>(), [3.5, 2.0, 10.5]);
    }

    #[test]
    fn relogio_incompleto_e_ignorado_e_variantes_sao_puladas() {
        let g = parse_game("1. e4 {[%clk 0:00:58]} (1. d4 d5) e5 *").unwrap();
        assert_eq!(g.plies.len(), 2);
        assert!(g.plies.iter().all(|p| p.clock.is_none()));
    }

    #[test]
    fn roque_usa_a_casa_do_rei_e_lance_ilegal_da_erro() {
        let g = parse_game("1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. O-O *").unwrap();
        assert_eq!((g.plies[6].uci.as_str(), g.plies[6].to), ("e1g1", Square::G1));
        assert!(parse_game("1. e4 e5 2. Ke3 *").is_err());
        assert!(parse_game("").is_err());
    }
}
