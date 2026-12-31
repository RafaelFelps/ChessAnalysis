//! Visão geral do perfil: a nota de 0 a 100, de onde ela vem, pontos fortes e fracos, rating e o lance mais caro.
use std::cmp::Reverse;

use super::{digest::Digest, report::*};
use crate::{
    analysis::{fixed, mean, round},
    sources::{LossReason, Outcome},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Overview {
    /// `None` só quando nenhuma partida pôde ser medida
    pub score: Option<u32>,
    pub skills: Vec<Skill>,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    /// Por ritmo, do mais jogado ao menos, com as partidas da mais antiga à mais nova
    pub ratings: Vec<(String, Vec<RatingPoint>)>,
    /// Precisão média de cada grupo de `accuracy_step` partidas, da mais antiga à mais nova
    pub accuracy: Vec<f64>,
    pub accuracy_step: usize,
    /// O lance que mais custou chance de vitória
    pub costliest: Option<Example>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    pub name: &'static str,
    pub about: &'static str,
    /// Peso na nota, em %
    pub weight: u32,
    /// De 0 a 100. `None` quando as partidas não permitem medir, e o peso vai para as outras.
    pub value: Option<f64>,
    pub fact: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RatingPoint {
    pub end_time: i64,
    pub rating: f64,
    pub opponent: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
}

impl Level {
    /// Cada nível e a menor nota dele
    pub const ALL: [(Self, u32); 5] = [(Self::Bronze, 0), (Self::Silver, 40), (Self::Gold, 60), (Self::Platinum, 75), (Self::Diamond, 90)];

    pub fn of(score: u32) -> Self {
        Self::ALL.iter().rev().find(|l| score >= l.1).expect("o primeiro nível começa em 0").0
    }

    /// O próximo nível e quantos pontos faltam
    pub fn next(score: u32) -> Option<(Self, u32)> {
        Self::ALL.iter().find(|l| l.1 > score).map(|l| (l.0, l.1 - score))
    }
}

/// Média das habilidades medidas, pelo peso
fn total(skills: &[Skill]) -> Option<u32> {
    let known = || skills.iter().filter_map(|s| Some((s.value?, f64::from(s.weight))));
    let weight: f64 = known().map(|x| x.1).sum();
    (weight > 0.0).then(|| round(known().map(|(v, w)| v * w).sum::<f64>() / weight) as u32)
}

/// Erros graves do adversário: (aproveitados, todos). Aproveitar é manter, com a resposta, ao menos metade do ganho.
/// `wins`: a sua chance de vitória em cada posição.
fn punished(wins: &[f64], white: bool) -> (usize, usize) {
    let (mut used, mut all) = (0, 0);
    // as posições em que o adversário joga
    for w in wins.windows(3).skip(usize::from(white)).step_by(2) {
        let gift = w[1] - w[0];
        if gift >= 10.0 {
            all += 1;
            used += usize::from(w[2] - w[0] >= gift / 2.0);
        }
    }
    (used, all)
}

fn share(n: usize, all: usize) -> Option<f64> {
    (all > 0).then(|| 100.0 * n as f64 / all as f64)
}

fn all_punished<'a>(games: impl Iterator<Item = &'a Digest>) -> (usize, usize) {
    games.fold((0, 0), |sum, g| {
        let white = g.color == 'w';
        let wins: Vec<f64> = g.evals.iter().map(|e| if white { e.win } else { 100.0 - e.win }).collect();
        let (used, all) = punished(&wins, white);
        (sum.0 + used, sum.1 + all)
    })
}

/// % dos erros graves do adversário que foram aproveitados
pub(super) fn punished_share(games: &[&Digest]) -> Option<f64> {
    let (used, all) = all_punished(games.iter().copied());
    share(used, all)
}

fn comma(x: f64) -> String {
    fixed(x, 1).replace('.', ",")
}

fn skills(games: &[Digest], report: &Report) -> [Skill; 5] {
    let ahead: Vec<&Digest> = games.iter().filter(|g| g.peak_win >= 85.0).collect();
    let won = ahead.iter().filter(|g| g.outcome == Outcome::Win).count();
    let (used, gifts) = all_punished(games.iter());
    let graves = games.iter().flat_map(|g| &g.errors).filter(|e| e.is_grave()).count();
    let per_game = graves as f64 / games.len().max(1) as f64;
    let timed = games.iter().filter(|g| g.raw.time_class != "daily").count();
    let on_time = games.iter().filter(|g| g.raw.time_class != "daily" && g.reason == Some(LossReason::Time)).count();
    [
        Skill {
            name: "Precisão",
            about: "Quão perto dos melhores lances do Stockfish você joga.",
            weight: 40,
            value: report.accuracy,
            fact: report.accuracy.map_or("Sem lances para medir".into(), |a| format!("{}% de precisão média", comma(a))),
        },
        Skill {
            name: "Conversão",
            about: "Quando fica bem na frente, quantas vezes você vence.",
            weight: 15,
            value: share(won, ahead.len()),
            fact: match ahead.len() {
                0 => "Nenhuma partida chegou a 85% de chance de vitória".into(),
                n => format!("Venceu {won} de {n} partidas em que chegou a 85% de chance de vitória"),
            },
        },
        Skill {
            name: "Punir erros",
            about: "Quando o adversário erra feio, quantas vezes você aproveita.",
            weight: 15,
            value: share(used, gifts),
            fact: match gifts {
                0 => "O adversário não cometeu erros graves".into(),
                n => format!("Aproveitou {used} de {n} erros graves do adversário"),
            },
        },
        Skill {
            name: "Controle de erros",
            about: "Quão poucos erros graves você comete por partida.",
            weight: 15,
            value: (!games.is_empty()).then(|| 100.0 * 0.7_f64.powf(per_game)),
            fact: format!("{} erros graves por partida, em média", comma(per_game)),
        },
        Skill {
            name: "Relógio",
            about: "Quão pouco você perde por falta de tempo.",
            weight: 15,
            value: share(on_time, timed).map(|p| (100.0 - 3.0 * p).max(0.0)),
            fact: match (timed, on_time) {
                (0, _) => "Só partidas diárias, sem relógio para medir".into(),
                (n, 0) => format!("Nenhuma derrota no tempo em {n} partidas"),
                (n, t) => format!("Perdeu {t} de {n} partidas no tempo"),
            },
        },
    ]
}

pub const PHASES: [&str; 3] = ["Abertura", "Meio-jogo", "Final"];

/// Até três pontos fortes e três fracos: primeiro as habilidades, depois o erro mais comum, a fase e a cor
fn points(skills: &[Skill], report: &Report) -> (Vec<String>, Vec<String>) {
    // a precisão já aparece na nota e nas fases
    let mut known: Vec<(&Skill, f64)> = skills[1..].iter().filter_map(|s| Some((s, s.value?))).collect();
    known.sort_by(|a, b| b.1.total_cmp(&a.1));
    let text = |s: &Skill| format!("{}: {}", s.name, s.fact.to_lowercase());
    let mut good: Vec<String> = known.iter().filter(|s| s.1 >= 70.0).take(2).map(|s| text(s.0)).collect();
    let mut bad: Vec<String> = known.iter().rev().filter(|s| s.1 < 60.0).take(2).map(|s| text(s.0)).collect();

    if let Some(t) = report.themes.iter().filter(|t| !t.theme.is_broad()).max_by_key(|t| t.count).filter(|t| t.count >= 3) {
        bad.push(format!("Erro mais comum: {} ({} vezes)", t.theme.text().0.to_lowercase(), t.count));
    }
    let mut phases: Vec<(&str, f64)> = PHASES.into_iter().zip(report.phases).filter_map(|(name, a)| Some((name, a?))).collect();
    phases.sort_by(|a, b| b.1.total_cmp(&a.1));
    if let [best, .., worst] = phases[..]
        && best.1 - worst.1 >= 3.0
    {
        good.push(format!("{}: {}% de precisão, a sua melhor fase", best.0, fixed(best.1, 0)));
        bad.push(format!("{}: {}% de precisão, a sua pior fase", worst.0, fixed(worst.1, 0)));
    }
    let (white, black) = (&report.style.white, &report.style.black);
    if white.games >= 5 && black.games >= 5 && white.score.abs_diff(black.score) >= 8 {
        let mut colors = [("brancas", white.score), ("pretas", black.score)];
        colors.sort_by_key(|c| Reverse(c.1));
        good.push(format!("De {}: {}% de aproveitamento", colors[0].0, colors[0].1));
        bad.push(format!("De {}: {}% de aproveitamento", colors[1].0, colors[1].1));
    }
    good.truncate(3);
    bad.truncate(3);
    (good, bad)
}

pub fn build_overview(games: &[Digest], report: &Report) -> Overview {
    let skills = skills(games, report);
    let (strengths, weaknesses) = points(&skills, report);

    let mut games: Vec<&Digest> = games.iter().collect();
    games.sort_by_key(|g| g.raw.end_time);
    let mut ratings: Vec<(String, Vec<RatingPoint>)> = vec![];
    for g in &games {
        let Some(rating) = (if g.color == 'w' { &g.raw.white } else { &g.raw.black }).rating else { continue };
        let point = RatingPoint { end_time: g.raw.end_time, rating, opponent: g.opponent.clone() };
        match ratings.iter_mut().find(|r| r.0 == g.raw.time_class) {
            Some(list) => list.1.push(point),
            None => ratings.push((g.raw.time_class.clone(), vec![point])),
        }
    }
    ratings.retain(|r| r.1.len() >= 2);
    ratings.sort_by_key(|r| Reverse(r.1.len()));

    let accuracies: Vec<f64> = games.iter().filter_map(|g| g.accuracy).collect();
    let accuracy_step = accuracies.len().div_ceil(5).max(1);
    let accuracy = if accuracies.len() >= 10 { accuracies.chunks(accuracy_step).map(mean).collect() } else { vec![] };

    let errors = games.iter().flat_map(|g| g.errors.iter().map(move |e| (g, e)));
    let costliest =
        errors.filter(|(_, e)| e.is_grave()).max_by(|a, b| a.1.loss.total_cmp(&b.1.loss)).map(|(g, e)| Example::new(g, Some(e)));

    Overview { score: total(&skills), skills: skills.into(), strengths, weaknesses, ratings, accuracy, accuracy_step, costliest }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn niveis_nas_bordas() {
        use Level::*;
        assert_eq!(
            [0, 39, 40, 59, 60, 74, 75, 89, 90, 100].map(Level::of),
            [Bronze, Bronze, Silver, Silver, Gold, Gold, Platinum, Platinum, Diamond, Diamond]
        );
        assert_eq!((Level::next(69), Level::next(95)), (Some((Platinum, 6)), None));
    }

    #[test]
    fn habilidade_sem_medida_nao_pesa() {
        let skill = |weight, value| Skill { name: "", about: "", weight, value, fact: String::new() };
        assert_eq!(total(&[skill(40, Some(80.0)), skill(15, Some(25.0)), skill(15, None)]), Some(65));
        assert_eq!(total(&[skill(40, None)]), None);
    }

    #[test]
    fn aproveitar_o_erro_do_adversario() {
        // de brancas: o adversário erra no 2º lance (50 para 80) e a resposta guarda ou devolve o ganho
        assert_eq!(punished(&[50.0, 50.0, 80.0, 78.0], true), (1, 1));
        assert_eq!(punished(&[50.0, 50.0, 80.0, 60.0], true), (0, 1));
        // de pretas, o adversário joga primeiro; o seu próprio erro não conta
        assert_eq!(punished(&[50.0, 70.0, 40.0, 41.0], false), (0, 1));
        assert_eq!(punished(&[50.0, 80.0], false), (0, 0));
    }
}
