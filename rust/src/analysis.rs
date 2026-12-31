//! Avaliação das posições, classe de cada lance, precisão e rating estimado.
use futures_util::stream::{self, StreamExt, TryStreamExt};
use serde::{Deserialize, Serialize};
use shakmaty::{ByColor, Chess, Color, Position};
use std::io;

use crate::{
    brilliant,
    engine::Search,
    game::{Brilliant, Game, Judged, Phase, Ply, balance, fen, play_uci, pv_to_san, value},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Brilliant,
    Great,
    Best,
    Excellent,
    Good,
    Forced,
    Inaccuracy,
    Mistake,
    Miss,
    Blunder,
}

impl Class {
    /// Do melhor ao pior, na ordem do resumo. A posição de cada uma é o índice em `Summary::counts`.
    pub const ALL: [Self; 10] = [
        Self::Brilliant,
        Self::Great,
        Self::Best,
        Self::Excellent,
        Self::Good,
        Self::Forced,
        Self::Inaccuracy,
        Self::Mistake,
        Self::Miss,
        Self::Blunder,
    ];

    /// Nome, símbolo e cor
    pub const fn look(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Brilliant => ("Brilhante", "!!", "#1baca6"),
            Self::Great => ("Ótimo lance", "!", "#5c8bb0"),
            Self::Best => ("Melhor", "★", "#81b64c"),
            Self::Excellent => ("Excelente", "✦", "#96bc4b"),
            Self::Good => ("Bom", "✓", "#95b776"),
            Self::Forced => ("Forçado", "→", "#97a38f"),
            Self::Inaccuracy => ("Imprecisão", "?!", "#f0c02e"),
            Self::Mistake => ("Erro", "?", "#e58f2a"),
            Self::Miss => ("Chance perdida", "✕", "#ee6b5d"),
            Self::Blunder => ("Capivarada", "??", "#ca3431"),
        }
    }

    /// Erro, chance perdida ou capivarada
    pub fn is_serious(self) -> bool {
        matches!(self, Self::Mistake | Self::Miss | Self::Blunder)
    }

    pub fn is_error(self) -> bool {
        self == Self::Inaccuracy || self.is_serious()
    }

    fn may_be_brilliant(self) -> bool {
        matches!(self, Self::Best | Self::Great | Self::Excellent)
    }
}

/// Avaliação de uma posição, do ponto de vista das brancas. Os nomes no JSON são os do app em JavaScript.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Eval {
    pub cp: Option<i32>,
    pub mate: Option<i32>,
    /// Chance de vitória das brancas, de 0 a 100
    pub win: f64,
    #[serde(default)]
    pub best: Option<String>,
    pub lines: Vec<EvalLine>,
    /// Fim de partida: não há o que calcular
    #[serde(default)]
    pub terminal: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvalLine {
    pub cp: Option<i32>,
    pub mate: Option<i32>,
    pub win: f64,
    pub pv: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub accuracy: Option<f64>,
    /// Na ordem de `Class::ALL`
    pub counts: [usize; 10],
    /// Abertura, meio-jogo e final
    pub phases: [PhaseStat; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaseStat {
    pub phase: Phase,
    pub moves: usize,
    pub accuracy: Option<f64>,
}

pub fn win_pct(cp: i32) -> f64 {
    50.0 + 50.0 * (2.0 / (1.0 + (-0.00368208 * f64::from(cp.clamp(-1000, 1000))).exp()) - 1.0)
}

/// Placar do motor em chance de vitória: mate vale 100 ou 0.
pub fn score_win(cp: Option<i32>, mate: Option<i32>) -> f64 {
    match mate {
        Some(m) if m > 0 => 100.0,
        Some(_) => 0.0,
        None => win_pct(cp.unwrap_or(0)),
    }
}

/// Chance de vitória das brancas vista por `color`
pub fn persp(color: Color, win: f64) -> f64 {
    color.fold_wb(win, 100.0 - win)
}

/// Lances até o mate, se quem dá o mate é `color`
pub fn mate_for(color: Color, mate: Option<i32>) -> Option<u32> {
    mate.filter(|m| (*m > 0) == color.is_white()).map(i32::unsigned_abs)
}

pub fn format_eval(ev: &Eval) -> String {
    if ev.terminal {
        return if ev.win == 100.0 {
            "1-0"
        } else if ev.win == 0.0 {
            "0-1"
        } else {
            "½-½"
        }
        .into();
    }
    match (ev.mate, ev.cp.unwrap_or(0)) {
        (Some(m), _) => format!("{}M{}", if m > 0 { '+' } else { '-' }, m.abs()),
        (None, cp) => format!("{}{:.2}", if cp > 0 { "+" } else { "" }, f64::from(cp) / 100.0),
    }
}

pub async fn evaluate_position(pos: &Chess, depth: u32, analyse: &impl AsyncFn(String, u32) -> io::Result<Search>) -> io::Result<Eval> {
    let terminal = |win, cp| Eval { terminal: true, win, cp, ..Eval::default() };
    if pos.is_checkmate() {
        return Ok(terminal(pos.turn().fold_wb(0.0, 100.0), None));
    }
    if pos.is_stalemate() || pos.is_insufficient_material() || pos.halfmoves() >= 100 {
        return Ok(terminal(50.0, Some(0)));
    }
    let r = analyse(fen(pos), depth).await?;
    let sign = pos.turn().fold_wb(1, -1);
    let lines: Vec<EvalLine> = r
        .lines
        .into_iter()
        .map(|l| {
            let (cp, mate) = (l.cp.map(|v| sign * v), l.mate.map(|v| sign * v));
            EvalLine { cp, mate, win: score_win(cp, mate), pv: l.pv }
        })
        .collect();
    Ok(match lines.first() {
        Some(top) => {
            Eval { cp: top.cp, mate: top.mate, win: top.win, best: top.pv.first().cloned().or(Some(r.bestmove)), lines, terminal: false }
        }
        None => Eval { cp: Some(0), win: 50.0, best: Some(r.bestmove), ..Eval::default() },
    })
}

/// Avalia todas as posições e preenche a partida, com até `parallel` pedidos ao motor de cada vez.
/// Para cancelar, basta soltar o futuro.
pub async fn analyze_game(
    game: &mut Game,
    depth: u32,
    parallel: usize,
    analyse: impl AsyncFn(String, u32) -> io::Result<Search>,
    mut progress: impl FnMut(usize, usize),
) -> io::Result<()> {
    let total = game.plies.len() + 1;
    let mut evals = Vec::with_capacity(total);
    let mut waiting = stream::iter(std::iter::once(&game.start).chain(game.plies.iter().map(|p| &p.after)))
        .map(|pos| evaluate_position(pos, depth, &analyse))
        .buffered(parallel);
    while let Some(eval) = waiting.next().await {
        evals.push(eval?);
        progress(evals.len(), total);
    }
    drop(waiting);
    for i in 0..game.plies.len() {
        judge(&mut game.plies, i, &evals[i], &evals[i + 1]);
    }
    let brilliants: Vec<_> = stream::iter(game.plies.iter().zip(evals.windows(2)))
        .map(|(ply, e)| find_brilliant(ply, &e[0], &e[1], depth, &analyse))
        .buffered(parallel)
        .try_collect()
        .await?;
    for (ply, b) in game.plies.iter_mut().zip(brilliants) {
        if let Some(b) = b {
            set_brilliant(ply, b);
        }
    }
    finish(game, evals);
    Ok(())
}

/// Uma análise guardada: o que veio do motor. O resto é recalculado ao abrir.
#[derive(Serialize, Deserialize)]
pub struct Saved {
    /// Versão do Stockfish: a análise de outra versão é refeita
    pub engine: String,
    pub depth: u32,
    /// "Stockfish 19 · profundidade 16 · 12s"
    pub info: String,
    pub evals: Vec<Eval>,
    /// (índice do lance, ideia)
    pub brilliants: Vec<(usize, Brilliant)>,
}

/// `None` se a partida ainda não foi analisada
pub fn pack_analysis(game: &Game, engine: &str, depth: u32, info: String) -> Option<Saved> {
    game.summary.as_ref()?;
    let mut evals = game.evals.clone();
    // a tela mostra até 8 lances da linha do motor
    evals.iter_mut().flat_map(|e| &mut e.lines).for_each(|l| l.pv.truncate(8));
    let brilliants = game.plies.iter().filter_map(|p| Some((p.index, p.judged.as_ref()?.brilliant.clone()?))).collect();
    Some(Saved { engine: engine.into(), depth, info, evals, brilliants })
}

/// Remonta uma análise guardada, sem usar o motor. `None` se ela não é desta partida.
pub fn restore_analysis(game: &mut Game, evals: Vec<Eval>, brilliants: Vec<(usize, Brilliant)>) -> Option<()> {
    if evals.len() != game.plies.len() + 1 || brilliants.iter().any(|(i, _)| *i >= game.plies.len()) {
        return None;
    }
    for i in 0..game.plies.len() {
        judge(&mut game.plies, i, &evals[i], &evals[i + 1]);
    }
    for (i, b) in brilliants {
        set_brilliant(&mut game.plies[i], b);
    }
    finish(game, evals);
    Some(())
}

/// Guarda as avaliações na partida e resume os dois lados
pub(crate) fn finish(game: &mut Game, evals: Vec<Eval>) {
    game.evals = evals;
    game.summary = Some(ByColor::new_with(|c| summarize(game, c)));
}

/// O lance bom que é um sacrifício com ideia merece "Brilhante".
async fn find_brilliant(
    ply: &Ply,
    before: &Eval,
    after: &Eval,
    depth: u32,
    analyse: &impl AsyncFn(String, u32) -> io::Result<Search>,
) -> io::Result<Option<Brilliant>> {
    if ply.cls().is_some_and(Class::may_be_brilliant) { brilliant::detect(ply, before, after, depth, analyse).await } else { Ok(None) }
}

/// Classifica um lance avulso, de uma variante; `previous` é o que veio antes dele, se houver.
pub async fn judge_one(
    ply: Ply,
    previous: Option<Ply>,
    before: &Eval,
    after: &Eval,
    depth: u32,
    analyse: impl AsyncFn(String, u32) -> io::Result<Search>,
) -> io::Result<Ply> {
    let mut plies: Vec<Ply> = previous.into_iter().chain([ply]).collect();
    let i = plies.len() - 1;
    judge(&mut plies, i, before, after);
    let mut ply = plies.remove(i);
    if let Some(b) = find_brilliant(&ply, before, after, depth, &analyse).await? {
        set_brilliant(&mut ply, b);
    }
    Ok(ply)
}

fn set_brilliant(ply: &mut Ply, b: Brilliant) {
    if let Some(j) = &mut ply.judged {
        j.cls = Class::Brilliant;
        j.brilliant = Some(b);
    }
}

/// Precisão de um lance pela chance de vitória antes e depois (fórmula pública do Lichess)
fn move_accuracy(before: f64, after: f64) -> f64 {
    if after >= before {
        return 100.0;
    }
    let raw = 103.1668100711649 * (-0.04354415386753951 * (before - after)).exp() - 3.166924740191411;
    (raw + 1.0).clamp(0.0, 100.0) // +1: bônus de incerteza do motor
}

/// Quanto material o jogador perde seguindo a melhor linha do motor após o lance
fn material_lost(ply: &Ply, after: &Eval) -> i32 {
    let mut pos = ply.after.clone();
    let mut kept = None;
    for (k, uci) in after.lines.first().map_or(&[][..], |l| &l.pv).iter().take(4).enumerate() {
        if play_uci(&mut pos, uci).is_none() {
            break;
        }
        if k % 2 == 1 {
            kept = kept.max(Some(balance(&pos, ply.color)));
        }
    }
    kept.map_or(0, |k| balance(&ply.before, ply.color) - k)
}

/// Classifica o lance `i` a partir das avaliações antes e depois; o lance anterior conta para chance perdida e recaptura.
pub fn judge(plies: &mut [Ply], i: usize, before: &Eval, after: &Eval) {
    let (done, rest) = plies.split_at_mut(i);
    let (ply, prev) = (&mut rest[0], done.last());
    let color = ply.color;
    let w_before = persp(color, before.win);
    let w_after = persp(color, after.win);
    let is_best = before.best.as_ref() == Some(&ply.uci);
    let loss = if is_best { 0.0 } else { (w_before - w_after).max(0.0) };
    let prev_loss = prev.and_then(|p| p.judged.as_ref()).map_or(0.0, |j| j.loss);

    let cls = if ply.legal_count == 1 {
        Class::Forced
    } else if is_best {
        let recapture = ply.captured.is_some() && prev.is_some_and(|p| p.captured.is_some() && p.to == ply.to);
        match before.lines.get(1) {
            Some(second) if w_before - persp(color, second.win) >= 15.0 && !recapture => Class::Great,
            _ => Class::Best,
        }
    } else if loss < 2.0 {
        Class::Excellent
    } else if loss < 5.0 {
        Class::Good
    } else if loss >= 10.0 && prev_loss >= 10.0 && w_before >= 55.0 && w_after >= 30.0 {
        Class::Miss
    } else if loss < 10.0 {
        Class::Inaccuracy
    } else if loss < 20.0 {
        Class::Mistake
    } else {
        Class::Blunder
    };

    let mut judged = Judged {
        cls,
        w_before,
        w_after,
        loss,
        accuracy: move_accuracy(w_before, w_after),
        is_best,
        best_san: before.best.as_ref().and_then(|b| pv_to_san(&ply.before, std::slice::from_ref(b), 1).pop()),
        best_line: before.lines.first().map_or_else(Vec::new, |l| pv_to_san(&ply.before, &l.pv, 8)),
        refutation: None,
        hung_piece: None,
        allowed_mate: None,
        missed_mate: None,
        brilliant: None,
    };
    if cls.is_error() {
        if let Some(best) = &after.best {
            judged.refutation = pv_to_san(&ply.after, std::slice::from_ref(best), 1).pop();
            judged.hung_piece = play_uci(&mut ply.after.clone(), best)
                .and_then(|m| m.capture())
                .filter(|r| value(*r) >= 3 && material_lost(ply, after) >= 2);
        }
        judged.allowed_mate = mate_for(!color, after.mate);
        judged.missed_mate = mate_for(color, before.mate);
    }
    ply.judged = Some(judged);
}

fn harmonic_mean(v: &[f64]) -> f64 {
    v.len() as f64 / v.iter().map(|x| 1.0 / x.max(1.0)).sum::<f64>()
}

pub(crate) fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

fn std_dev(v: &[f64]) -> f64 {
    let m = mean(v);
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
}

/// Método do Lichess: média ponderada pela volatilidade da avaliação (momentos críticos pesam mais),
/// combinada com a média harmônica, que pune erros graves.
fn game_accuracy(game: &Game, color: Color) -> Option<f64> {
    let wins: Vec<f64> = game.evals.iter().map(|e| e.win).collect();
    let size = (game.plies.len() / 10).clamp(2, 8);
    let first = &wins[..size.min(wins.len())];
    let weights: Vec<f64> = std::iter::repeat_n(first, size - 2).chain(wins.windows(size)).map(|w| std_dev(w).clamp(0.5, 12.0)).collect();
    let (mut accs, mut sum, mut total) = (vec![], 0.0, 0.0);
    for (i, p) in game.plies.iter().enumerate().filter(|(_, p)| p.color == color) {
        let weight = weights.get(i).or(weights.last()).copied().unwrap_or(1.0);
        let acc = p.judged.as_ref()?.accuracy;
        accs.push(acc);
        sum += acc * weight;
        total += weight;
    }
    (!accs.is_empty()).then(|| (sum / total + harmonic_mean(&accs)) / 2.0)
}

fn accuracy_of(moves: &[&Ply]) -> Option<f64> {
    let accs: Vec<f64> = moves.iter().filter_map(|p| p.judged.as_ref()).filter(|j| j.cls != Class::Forced).map(|j| j.accuracy).collect();
    (!accs.is_empty()).then(|| (mean(&accs) + harmonic_mean(&accs)) / 2.0)
}

fn summarize(game: &Game, color: Color) -> Summary {
    let moves: Vec<&Ply> = game.plies.iter().filter(|p| p.color == color).collect();
    Summary {
        accuracy: game_accuracy(game, color),
        counts: Class::ALL.map(|c| moves.iter().filter(|p| p.cls() == Some(c)).count()),
        phases: [Phase::Opening, Phase::Middlegame, Phase::Endgame].map(|phase| {
            let m: Vec<&Ply> = moves.iter().copied().filter(|p| p.phase == phase).collect();
            PhaseStat { phase, moves: m.len(), accuracy: accuracy_of(&m) }
        }),
    }
}

/// Precisão em rating. A relação real é muito ruidosa: numa única partida ela varia bastante para o mesmo jogador.
const ACC_TO_PERF: [(f64, f64); 11] = [
    (50.0, 200.0),
    (60.0, 400.0),
    (70.0, 700.0),
    (80.0, 1100.0),
    (85.0, 1400.0),
    (90.0, 1800.0),
    (93.0, 2200.0),
    (95.0, 2500.0),
    (97.0, 2800.0),
    (99.0, 3200.0),
    (100.0, 3400.0),
];
/// Quanto uma partida completa move a estimativa a partir do rating real
const SHRINK: f64 = 0.35;

fn perf_from_accuracy(acc: f64) -> f64 {
    let a = acc.clamp(50.0, 100.0);
    ACC_TO_PERF.windows(2).find(|w| a <= w[1].0).map_or(3400.0, |w| w[0].1 + (a - w[0].0) / (w[1].0 - w[0].0) * (w[1].1 - w[0].1))
}

/// Parte do rating real, quando conhecido, e anda em direção ao desempenho da partida conforme a quantidade de lances.
pub fn estimate_rating(summary: &Summary, real: Option<f64>) -> Option<f64> {
    let counted = summary.counts.iter().sum::<usize>() - summary.counts[Class::Forced as usize];
    let perf = perf_from_accuracy(summary.accuracy?);
    if counted < 8 {
        return None; // partida curta demais
    }
    let est = match real.filter(|r| *r > 0.0) {
        Some(prior) => prior + SHRINK * (counted as f64 / 30.0).min(1.0) * (perf - prior),
        None => perf,
    };
    Some(round(est / 25.0) * 25.0)
}

/// `Math.round` do JavaScript: meio sempre para cima
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `toFixed` do JavaScript para valores positivos: o empate exato sobe, e o `format!` arredondaria para o par.
pub fn fixed(x: f64, digits: usize) -> String {
    let tie = (x * f64::from(1 << (digits + 1))).fract() == 0.0;
    format!("{:.digits$}", if tie { x + 1e-9 } else { x })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arredonda_como_o_javascript() {
        assert_eq!([fixed(2.5, 0), fixed(72.4, 0), fixed(2.25, 1), fixed(1.15, 1)], ["3", "72", "2.3", "1.1"]);
        assert_eq!(round(2.5), 3.0);
    }

    #[test]
    fn placar_formatado() {
        let ev = |cp, mate| Eval { cp, mate, ..Eval::default() };
        assert_eq!(
            [(Some(34), None), (Some(-120), None), (None, Some(-3))].map(|(c, m)| format_eval(&ev(c, m))),
            ["+0.34", "-1.20", "-M3"]
        );
    }

    #[test]
    fn analise_de_outra_partida_e_recusada() {
        let mut g = crate::game::parse_game("1. e4 e5 *").unwrap();
        assert!(restore_analysis(&mut g, vec![Eval::default(); 2], vec![]).is_none());
        let idea = Brilliant { idea: String::new(), line: vec![] };
        assert!(restore_analysis(&mut g, vec![Eval::default(); 3], vec![(7, idea)]).is_none());
    }
}
