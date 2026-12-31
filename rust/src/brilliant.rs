//! Lance brilhante: um sacrifício real, necessário e com uma ideia concreta por trás.
use shakmaty::{Chess, Color, Move, Position, Role, Square, san::SanPlus};
use std::io;

use crate::{
    analysis::{Eval, mate_for, persp, round, score_win},
    engine::Search,
    game::{Brilliant, Ply, balance, fen, play_uci, pv_to_san, value},
    insights::with_article,
};

/// Saldo de material a cada lance da linha e as peças (não peões) que `color` perdeu no caminho
fn walk(pos: &Chess, pv: &[String], color: Color, plies: usize) -> (Vec<i32>, Vec<Role>) {
    let mut pos = pos.clone();
    let (mut bal, mut lost) = (vec![], vec![]);
    for uci in pv.iter().take(plies) {
        let mover = pos.turn();
        let Some(m) = play_uci(&mut pos, uci) else { break };
        lost.extend(m.capture().filter(|r| mover != color && *r != Role::Pawn));
        bal.push(balance(&pos, color));
    }
    (bal, lost)
}

/// Peça parada onde o adversário a captura com lucro (sem contar a recaptura de quem capturou)
fn hanging_on(pos: &Chess, sq: Square, color: Color) -> bool {
    let board = pos.board();
    let Some(piece) = board.piece_at(sq).filter(|p| !matches!(p.role, Role::Pawn | Role::King)) else { return false };
    let attackers = board.attacks_to(sq, !color, board.occupied());
    let Some(cheapest) = attackers.into_iter().filter_map(|s| board.role_at(s)).map(|r| if r == Role::King { 99 } else { value(r) }).min()
    else {
        return false;
    };
    board.attacks_to(sq, color, board.occupied()).is_empty() || value(piece.role) - cheapest >= 2
}

/// Capturar a peça oferecida
struct Offer {
    capture: String,
    pos: Chess,
    win: f64,
    mate: Option<i32>,
    pv: Vec<String>,
}

/// A peça fica pendurada mas o motor não a captura: confirma que capturar é ruim para o adversário.
async fn try_offer(
    ply: &Ply,
    w_after: f64,
    depth: u32,
    analyse: &mut impl AsyncFnMut(String, u32) -> io::Result<Search>,
) -> io::Result<Option<Offer>> {
    // A mais barata primeiro; no empate, a ordem de geração do chess.js (a8 a h1, cavalo a dama)
    let order = |m: &Move| {
        let from = m.from().unwrap_or(ply.to);
        (value(m.role()), 7 - from.rank() as i32, from.file() as i32, m.promotion().map_or(0, value), m.promotion() == Some(Role::Bishop))
    };
    let Some(capture) = ply.after.legal_moves().into_iter().filter(|m| m.is_capture() && m.to() == ply.to).min_by_key(order) else {
        return Ok(None);
    };
    let mut pos = ply.after.clone();
    let capture = SanPlus::from_move_and_play_unchecked(&mut pos, capture).to_string();
    let offer = if pos.is_checkmate() {
        Offer { win: persp(ply.color, pos.turn().fold_wb(0.0, 100.0)), mate: None, pv: vec![], capture, pos }
    } else {
        let Some(line) = analyse(fen(&pos), depth).await?.lines.into_iter().next() else { return Ok(None) };
        let sign = if pos.turn() == ply.color { 1 } else { -1 };
        let (cp, mate) = (line.cp.map(|v| sign * v), line.mate.map(|v| sign * v));
        Offer { win: score_win(cp, mate), mate, pv: line.pv, capture, pos }
    };
    Ok((offer.win >= 50.0 && offer.win >= w_after - 10.0).then_some(offer))
}

/// Critérios, todos obrigatórios:
/// 1. é o melhor lance, ou empatado com ele, e não era forçado;
/// 2. a posição não estava já ganha e não fica perdida depois;
/// 3. há um sacrifício real de peça: ou o material não volta no lance seguinte, ou a peça fica oferecida e capturá-la é um erro;
/// 4. a peça não estava já perdida: a alternativa também não perderia material;
/// 5. é necessário: as alternativas são claramente piores, ou o sacrifício leva a mate.
pub async fn detect(
    ply: &Ply,
    before: &Eval,
    after: &Eval,
    depth: u32,
    analyse: &mut impl AsyncFnMut(String, u32) -> io::Result<Search>,
) -> io::Result<Option<Brilliant>> {
    let color = ply.color;
    let Some(j) = &ply.judged else { return Ok(None) };
    if ply.legal_count == 1 || j.loss > 1.0 || j.w_after < 50.0 {
        return Ok(None);
    }
    let start = balance(&ply.before, color);
    let mate = mate_for(color, after.mate);
    let alt = before.lines.get(1);
    // posição já ganha: só conta se o sacrifício força um mate que a alternativa não tinha, ou mais rápido
    if j.w_before > 90.0 {
        let Some(mate) = mate else { return Ok(None) };
        if alt.and_then(|a| mate_for(color, a.mate)).is_some_and(|a| a <= mate) {
            return Ok(None);
        }
    }

    // sacrifício aceito na linha principal: 2 ou mais pontos abaixo depois da resposta E do nosso lance seguinte
    let main_pv = after.lines.first().map_or(&[][..], |l| &l.pv);
    let (bal, lost) = walk(&ply.after, main_pv, color, 10);
    let down = |k: usize| bal.get(k).is_some_and(|b| *b <= start - 2);
    let accepted = down(0) && down(1) && (bal.len() < 4 || down(3) || mate.is_some()) && !lost.is_empty();

    // sacrifício oferecido: precisa valer 2 pontos a mais do que o lance já capturou, senão é só troca
    let mut offered = None;
    if !accepted {
        let at_stake = value(ply.promotion.unwrap_or(ply.piece)) - ply.captured.map_or(0, value);
        let takes_now = main_pv.first().is_some_and(|u| u.get(2..4) == Some(ply.to.to_string().as_str()));
        if at_stake >= 2 && !takes_now && hanging_on(&ply.after, ply.to, color) {
            offered = try_offer(ply, j.w_after, depth, analyse).await?;
        }
        if offered.is_none() {
            return Ok(None);
        }
    }

    // peça condenada levando algo junto, ou a melhor alternativa também perde material
    if ply.captured.is_some() && hanging_on(&ply.before, ply.from, color) {
        return Ok(None);
    }
    if let Some((first, rest)) = alt.and_then(|a| a.pv.split_first()) {
        let mut pos = ply.before.clone();
        if play_uci(&mut pos, first).is_some() {
            let (alt_bal, _) = walk(&pos, rest, color, 4);
            if alt_bal.len() >= 2 && alt_bal[0].max(alt_bal[1]) <= start - 2 {
                return Ok(None);
            }
        }
    }

    let gap = alt.map_or(100.0, |a| j.w_before - persp(color, a.win));
    if mate.is_none() && gap < 5.0 {
        return Ok(None);
    }

    let san = &ply.san;
    Ok(Some(if let Some(o) = offered {
        let piece = with_article(ply.promotion.unwrap_or(ply.piece));
        let cont = pv_to_san(&o.pos, &o.pv, 6);
        let then = match o.mate {
            Some(m) if m > 0 => format!("segue mate em {m}"),
            _ => format!("{} e a posição fica ainda melhor para você", cont[..cont.len().min(3)].join(" ")),
        };
        let idea = format!("{san} deixa {piece} oferecid{}, mas capturar é um erro: após {}, {then}.", &piece[..1], o.capture);
        Brilliant { idea, line: std::iter::once(o.capture).chain(cont).collect() }
    } else {
        let piece = with_article(lost[0]);
        let end = *bal.last().unwrap_or(&start);
        let why = match mate {
            Some(1) => "para forçar mate no lance seguinte".into(),
            Some(m) => format!("para forçar mate em {m} lances"),
            None if end > start => "e recupera ainda mais material na sequência".into(),
            None if end >= start - 1 => "temporariamente: o material volta e a posição melhora".into(),
            None => format!(
                "em troca de iniciativa: mesmo com material a menos, sua chance de vitória fica em {}% (a melhor alternativa dava {}%)",
                round(j.w_after),
                round(persp(color, alt.map_or(50.0, |a| a.win)))
            ),
        };
        Brilliant { idea: format!("{san} sacrifica {piece} {why}."), line: pv_to_san(&ply.after, main_pv, 8) }
    }))
}
