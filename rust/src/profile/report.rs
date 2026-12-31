//! Relatório: causas de derrota, erros repetidos, relógio, fases e estilo.
use serde::Serialize;
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    hash::Hash,
};

use super::{
    digest::{Digest, GameError, Theme, TimeUse, pos_key},
    style::{Habit, style_profile},
};
use crate::{
    analysis::{fixed, round},
    game::Phase,
    sources::{LossReason, Outcome},
};

/// % de chance de vitória a partir da qual a posição conta como ganha
pub(super) const WON: f64 = 75.0;
/// Partidas em cada lista da tela
const LIST_MAX: usize = 12;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    pub games: usize,
    pub wins: usize,
    pub losses: usize,
    pub draws: usize,
    pub accuracy: Option<f64>,
    pub from: i64,
    pub to: i64,
    pub loss_report: LossReport,
    pub themes: Vec<ThemeReport>,
    pub repeated: Vec<Repeated>,
    pub moves: Vec<RepeatedMove>,
    pub time: Option<TimeReport>,
    /// Precisão na abertura, no meio-jogo e no final
    pub phases: [Option<f64>; 3],
    pub style: Style,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LossReport {
    pub headline: String,
    pub total: usize,
    pub causes: Vec<Cause>,
    pub endings: Vec<(&'static str, usize)>,
    pub on_time: usize,
    pub had_won: usize,
    /// Fase do erro decisivo: abertura, meio-jogo e final
    pub by_phase: [usize; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cause {
    pub label: &'static str,
    pub count: usize,
    pub examples: Vec<Example>,
}

/// Uma partida e, quando há, o erro que ela ilustra. As listas trazem só as `LIST_MAX` primeiras.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Example {
    pub url: String,
    pub opponent: String,
    pub time_class: String,
    pub end_time: i64,
    pub final_win: f64,
    pub error: Option<GameError>,
}

impl Example {
    pub(super) fn new(g: &Digest, error: Option<&GameError>) -> Self {
        Self {
            url: g.raw.url.clone(),
            opponent: g.opponent.clone(),
            time_class: g.raw.time_class.clone(),
            end_time: g.raw.end_time,
            final_win: g.final_win,
            error: error.cloned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ThemeReport {
    pub theme: Theme,
    pub count: usize,
    pub games: usize,
    pub decisive: usize,
    pub loss: f64,
    pub examples: Vec<Example>,
}

/// O mesmo lance ruim na mesma posição
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Repeated {
    pub error: GameError,
    pub opening: String,
    pub count: usize,
    pub losses: usize,
}

/// O mesmo lance, como "Bg5", como erro grave em posições diferentes
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RepeatedMove {
    pub san: String,
    pub color: char,
    pub count: usize,
    pub games: usize,
    pub losses: usize,
    pub examples: Vec<Example>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimeReport {
    pub low_rate: Option<f64>,
    pub ok_rate: Option<f64>,
    pub errors: usize,
    pub rushed: usize,
    pub low: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Style {
    pub name: String,
    pub axes: Vec<Axis>,
    pub notes: Vec<String>,
    pub white_openings: Vec<Opening>,
    pub black_openings: Vec<Opening>,
    pub ahead: usize,
    pub conversion: Option<u32>,
    pub behind: usize,
    pub resilience: Option<u32>,
    pub white: Score,
    pub black: Score,
}

/// `z`: distância da média, em desvios
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Axis {
    pub left: &'static str,
    pub right: &'static str,
    pub z: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Opening {
    pub name: String,
    pub games: usize,
    pub score: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Score {
    pub games: usize,
    pub score: u32,
}

/// Agrupa por chave, na ordem em que cada chave aparece pela primeira vez
fn group_by<T, K: Hash + Eq + Clone>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> K) -> Vec<(K, Vec<T>)> {
    let mut place = HashMap::new();
    let mut groups: Vec<(K, Vec<T>)> = vec![];
    for item in items {
        let key = key(&item);
        let i = *place.entry(key.clone()).or_insert_with(|| {
            groups.push((key, vec![]));
            groups.len() - 1
        });
        groups[i].1.push(item);
    }
    groups
}

fn count(games: &[Digest], test: impl Fn(&Digest) -> bool) -> usize {
    games.iter().filter(|g| test(g)).count()
}

fn pct(n: f64, total: usize) -> u32 {
    if total == 0 { 0 } else { round(100.0 * n / total as f64) as u32 }
}

fn graves(g: &Digest) -> impl Iterator<Item = (&Digest, &GameError)> {
    g.errors.iter().filter(|e| e.is_grave()).map(move |e| (g, e))
}

/// Partidas diferentes numa lista de erros
fn distinct_games(list: &[(&Digest, &GameError)], test: impl Fn(&Digest) -> bool) -> usize {
    list.iter().filter(|(g, _)| test(g)).map(|(g, _)| &g.raw.url).collect::<HashSet<_>>().len()
}

fn examples(list: &[(&Digest, &GameError)]) -> Vec<Example> {
    list.iter().take(LIST_MAX).map(|(g, e)| Example::new(g, Some(e))).collect()
}

pub fn build_report(games: &[Digest]) -> Report {
    let of = |o: Outcome| count(games, |g| g.outcome == o);
    let accuracies: Vec<f64> = games.iter().filter_map(|g| g.accuracy).collect();
    Report {
        games: games.len(),
        wins: of(Outcome::Win),
        losses: of(Outcome::Loss),
        draws: of(Outcome::Draw),
        accuracy: (!accuracies.is_empty()).then(|| crate::analysis::mean(&accuracies)),
        from: games.iter().map(|g| g.raw.end_time).min().unwrap_or(0),
        to: games.iter().map(|g| g.raw.end_time).max().unwrap_or(0),
        loss_report: loss_report(games),
        themes: themes(games),
        repeated: repeated_positions(games),
        moves: repeated_moves(games),
        time: time_report(games),
        phases: std::array::from_fn(|k| {
            let list = || games.iter().filter_map(move |g| Some((g.phases[k].0?, g.phases[k].1))).filter(|(_, n)| *n >= 4);
            let moves: usize = list().map(|x| x.1).sum();
            (moves > 0).then(|| list().map(|(accuracy, n)| accuracy * n as f64).sum::<f64>() / moves as f64)
        }),
        style: style(games),
    }
}

// ---------- derrotas ----------

type CauseTest = fn(&Digest) -> bool;
/// Cada derrota entra na primeira causa que servir, então a soma fecha com o total
const CAUSES: [(&str, CauseTest); 9] = {
    use LossReason::{Abandon, Resign, Time};
    [
        ("No tempo, com posição ganha", |g| g.reason == Some(Time) && g.final_win >= WON),
        ("No tempo, com jogo em aberto", |g| g.reason == Some(Time) && g.final_win >= 25.0),
        ("No tempo, já em posição perdida", |g| g.reason == Some(Time)),
        ("Abandono (saiu ou ficou sem jogar)", |g| g.reason == Some(Abandon)),
        ("Desistiu com jogo em aberto", |g| g.reason == Some(Resign) && g.final_win >= 40.0),
        ("Tinha posição ganha e errou", |g| g.peak_win >= WON),
        ("Ficou perdido na abertura", |g| g.decisive().is_some_and(|e| e.phase == Phase::Opening)),
        ("Um erro grave decidiu um jogo equilibrado", |g| g.decisive().is_some_and(|e| e.loss >= 20.0)),
        ("Foi superado aos poucos", |_| true),
    ]
};

fn ending(reason: LossReason) -> &'static str {
    match reason {
        LossReason::Time => "no tempo",
        LossReason::Mate => "por xeque-mate",
        LossReason::Resign => "por desistência",
        LossReason::Abandon => "por abandono",
        LossReason::Other => "de outra forma",
    }
}

fn loss_report(games: &[Digest]) -> LossReport {
    let losses: Vec<&Digest> = games.iter().filter(|g| g.outcome == Outcome::Loss).collect();
    let total = losses.len();
    let mut buckets: [Vec<&Digest>; CAUSES.len()] = Default::default();
    for g in &losses {
        buckets[CAUSES.iter().position(|(_, test)| test(g)).expect("a última causa serve para todas")].push(g);
    }
    let time_won = buckets[0].len();
    let mut causes: Vec<Cause> = CAUSES
        .iter()
        .zip(buckets)
        .filter(|(_, list)| !list.is_empty())
        .map(|((label, _), list)| Cause {
            label,
            count: list.len(),
            examples: list.iter().take(LIST_MAX).map(|g| Example::new(g, g.decisive())).collect(),
        })
        .collect();
    causes.sort_by_key(|c| Reverse(c.count));

    let mut endings: Vec<_> =
        group_by(losses.iter().filter_map(|g| g.reason), |r| ending(*r)).into_iter().map(|(label, list)| (label, list.len())).collect();
    endings.sort_by_key(|e| Reverse(e.1));
    let on_time = losses.iter().filter(|g| g.reason == Some(LossReason::Time)).count();
    let had_won = losses.iter().filter(|g| g.peak_win >= WON).count();
    let share = |n: usize| n as f64 / total as f64;
    let headline = if total == 0 {
        "Nenhuma derrota nesse período.".into()
    } else if share(on_time) >= 0.2 {
        let were = if on_time == 1 { "foi" } else { "foram" };
        let won = if time_won > 0 { format!(", e em {time_won} delas você estava com a posição ganha") } else { String::new() };
        format!("{on_time} das {total} derrotas {were} no tempo{won}.")
    } else if share(had_won) >= 0.3 {
        format!("Em {had_won} das {total} derrotas você chegou a ter a posição ganha.")
    } else {
        format!("A causa mais comum: {} ({} de {total} derrotas).", causes[0].label.to_lowercase(), causes[0].count)
    };
    let mut by_phase = [0; 3];
    for e in losses.iter().filter_map(|g| g.decisive()) {
        by_phase[e.phase as usize] += 1;
    }
    LossReport { headline, total, causes, endings, on_time, had_won, by_phase }
}

// ---------- erros repetidos ----------

fn themes(games: &[Digest]) -> Vec<ThemeReport> {
    let mut themes: Vec<ThemeReport> = group_by(games.iter().flat_map(graves), |(_, e)| e.theme)
        .into_iter()
        .map(|(theme, mut list)| {
            let (count, loss) = (list.len(), list.iter().map(|(_, e)| e.loss).sum());
            let score = |e: &GameError| e.loss + if e.decisive { 100.0 } else { 0.0 };
            list.sort_by(|a, b| score(b.1).total_cmp(&score(a.1)));
            ThemeReport {
                theme,
                count,
                games: distinct_games(&list, |_| true),
                decisive: list.iter().filter(|(_, e)| e.decisive).count(),
                loss,
                examples: examples(&list),
            }
        })
        .collect();
    themes.sort_by(|a, b| b.decisive.cmp(&a.decisive).then(b.loss.total_cmp(&a.loss)));
    themes
}

fn repeated_positions(games: &[Digest]) -> Vec<Repeated> {
    let all = games.iter().flat_map(|g| g.errors.iter().map(move |e| (g, e)));
    let mut list: Vec<Repeated> = group_by(all, |(_, e)| (pos_key(&e.fen), &e.uci))
        .into_iter()
        // conta cada partida uma vez
        .map(|(_, list)| group_by(list, |(g, _)| &g.raw.url).into_iter().filter_map(|(_, mut same)| same.pop()).collect::<Vec<_>>())
        .filter(|list| list.len() >= 2)
        .map(|list| Repeated {
            error: list[0].1.clone(),
            opening: list[0].0.opening.clone(),
            count: list.len(),
            losses: distinct_games(&list, |g| g.outcome == Outcome::Loss),
        })
        .collect();
    list.sort_by(|a, b| (b.count, b.losses).cmp(&(a.count, a.losses)).then(b.error.loss.total_cmp(&a.error.loss)));
    list.truncate(6);
    list
}

fn repeated_moves(games: &[Digest]) -> Vec<RepeatedMove> {
    let mut list: Vec<RepeatedMove> = group_by(games.iter().flat_map(graves), |(_, e)| (e.color, e.san.replace(['+', '#'], "")))
        .into_iter()
        .map(|((color, san), list)| RepeatedMove {
            san,
            color,
            count: list.len(),
            games: distinct_games(&list, |_| true),
            losses: distinct_games(&list, |g| g.outcome == Outcome::Loss),
            examples: examples(&list),
        })
        .filter(|m| m.games >= 3)
        .collect();
    list.sort_by_key(|m| Reverse((m.games, m.losses)));
    list.truncate(6);
    list
}

// ---------- relógio ----------

fn time_report(games: &[Digest]) -> Option<TimeReport> {
    let timed: Vec<&Digest> = games.iter().filter(|g| g.time.moves > 0).collect();
    if timed.is_empty() {
        return None;
    }
    let sum = |f: fn(&TimeUse) -> usize| timed.iter().map(|g| f(&g.time)).sum::<usize>();
    let (low_moves, low_errors) = (sum(|t| t.low_moves), sum(|t| t.low_errors));
    let rate = |errors: usize, moves: usize| (moves >= 30).then(|| 100.0 * errors as f64 / moves as f64);
    let errors: Vec<_> = timed.iter().flat_map(|g| graves(g)).map(|(_, e)| e).collect();
    Some(TimeReport {
        low_rate: rate(low_errors, low_moves),
        ok_rate: rate(sum(|t| t.errors) - low_errors, sum(|t| t.moves) - low_moves),
        errors: errors.len(),
        rushed: errors.iter().filter(|e| e.rushed).count(),
        low: errors.iter().filter(|e| e.low).count(),
    })
}

// ---------- estilo ----------

/// "Sicilian Defense Najdorf Variation" vira "Sicilian Defense"
fn family(name: &str) -> &str {
    let base = name.split(':').next().unwrap_or_default().trim();
    let is_kind = |w: &str| matches!(w, "Defense" | "Game" | "Opening" | "Gambit" | "Attack" | "System");
    let word = base.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').find(|w| is_kind(w));
    // `word` é um pedaço de `base`: a diferença dos endereços é a posição dele
    let end = word.map_or(base.len(), |w| w.as_ptr() as usize - base.as_ptr() as usize + w.len());
    if base.is_empty() { "Sem nome" } else { &base[..end] }
}

fn score<'a>(games: impl IntoIterator<Item = &'a Digest>) -> Score {
    let (mut n, mut points) = (0, 0.0);
    for g in games {
        n += 1;
        points += match g.outcome {
            Outcome::Win => 1.0,
            Outcome::Draw => 0.5,
            Outcome::Loss => 0.0,
        };
    }
    Score { games: n, score: pct(points, n) }
}

fn openings(games: &[Digest], color: char) -> Vec<Opening> {
    let mine = games.iter().filter(|g| g.color == color && !g.opening.is_empty());
    let mut list: Vec<Opening> = group_by(mine, |g| family(&g.opening))
        .into_iter()
        .filter(|(_, l)| l.len() >= 2)
        .map(|(name, l)| Opening { name: name.into(), games: l.len(), score: score(l).score })
        .collect();
    list.sort_by_key(|o| Reverse(o.games));
    list.truncate(6);
    list
}

fn style(games: &[Digest]) -> Style {
    use Habit::{Advance, Captures, Castled, Checks, OppCastle, QueenTrade, TimeUse};
    /// Distância da média, em desvios, a partir da qual o hábito chama atenção
    const LIMIT: f64 = 0.5;

    let habits = style_profile(games);
    let habit = |k: Habit| habits[k as usize];
    let z = |k: Habit| habit(k).map_or(0.0, |h| h.z);
    // ataque: xeques e peças no campo adversário; simplificação: trocas e damas fora cedo
    let attack = (z(Checks) + z(Advance) + 0.5 * z(OppCastle)) / 2.5;
    let simplify = (z(Captures) + z(QueenTrade)) / 2.0;
    let fast = -z(TimeUse);
    let axes = [
        ("Posicional", "Atacante", attack, Checks),
        ("Mantém a tensão", "Simplifica", simplify, Captures),
        ("Pensa bastante", "Joga rápido", fast, TimeUse),
        ("Adia o roque", "Roca cedo", z(Castled), Castled),
    ];
    let axes = axes.into_iter().filter(|a| habit(a.3).is_some()).map(|(left, right, z, _)| Axis { left, right, z }).collect();

    let name = if attack.abs().max(simplify.abs()) < LIMIT {
        "Equilibrado"
    } else if attack.abs() >= simplify.abs() {
        if attack > 0.0 { "Atacante" } else { "Posicional" }
    } else if simplify > 0.0 {
        "Simplificador"
    } else {
        "Jogador de tensão"
    };
    let pace = if fast >= LIMIT {
        " que joga rápido"
    } else if fast <= -LIMIT {
        " que pensa bastante"
    } else {
        ""
    };

    let note = |k: Habit, digits: usize, before: &str, after: &str| {
        let h = habit(k)?;
        let compared = if h.z >= LIMIT {
            "mais que a média"
        } else if h.z <= -LIMIT {
            "menos que a média"
        } else {
            "como a média"
        };
        Some(format!("{before}{}% {after}, {compared} ({}%).", fixed(h.value, digits), fixed(h.reference, digits)))
    };
    let notes = [
        note(Advance, 0, "", "dos lances de peça vão para o campo adversário"),
        note(Checks, 1, "Dá xeque em ", "dos lances"),
        note(QueenTrade, 0, "Em ", "das partidas longas as damas saem até o lance 25"),
        note(Castled, 0, "Roca até o lance 10 em ", "das partidas"),
        note(TimeUse, 0, "No lance 20 já gastou ", "do tempo"),
    ];

    let ahead = count(games, |g| g.peak_win >= 85.0);
    let behind = count(games, |g| g.low_win <= 15.0);
    let share = |n: usize, total: usize| (total > 0).then(|| pct(n as f64, total));
    Style {
        name: format!("{name}{pace}"),
        axes,
        notes: notes.into_iter().flatten().collect(),
        white_openings: openings(games, 'w'),
        black_openings: openings(games, 'b'),
        ahead,
        conversion: share(count(games, |g| g.peak_win >= 85.0 && g.outcome == Outcome::Win), ahead),
        behind,
        resilience: share(count(games, |g| g.low_win <= 15.0 && g.outcome != Outcome::Loss), behind),
        white: score(games.iter().filter(|g| g.color == 'w')),
        black: score(games.iter().filter(|g| g.color == 'b')),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn familia_da_abertura() {
        assert_eq!(family("Sicilian Defense: Najdorf Variation"), "Sicilian Defense");
        assert_eq!(family("Queens Pawn Opening Zukertort Variation"), "Queens Pawn Opening");
        assert_eq!(family("Réti Gambit Accepted"), "Réti Gambit");
        assert_eq!(family("Ruy Lopez"), "Ruy Lopez");
        assert_eq!(family(": x"), "Sem nome");
    }
}
