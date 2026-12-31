//! A evolução de um plano para o outro, medida nas partidas novas, não importa quanto tempo passou.
use serde::{Deserialize, Serialize};

use super::{
    Saved,
    digest::Digest,
    plan::measure,
    report::build_report,
    score::{build_overview, punished_share},
};
use crate::analysis::mean;

/// Partidas novas necessárias para medir a evolução; até lá, o plano continua
pub const MIN_NEW: usize = 5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PastPlan {
    /// O foco
    pub title: String,
    /// Dias concluídos
    pub days: usize,
    /// Nota das partidas com que o plano começou
    pub before: Option<u32>,
    /// Nota só das partidas novas
    pub score: Option<u32>,
    pub headline: String,
    /// Quantas partidas novas, e com quantas foram comparadas
    pub games: (usize, usize),
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub label: String,
    pub before: f64,
    pub after: f64,
    pub percent: bool,
    /// Menor é melhor
    pub lower: bool,
    /// É a medida do foco
    pub focus: bool,
}

impl Change {
    /// `Some(true)` se melhorou, `Some(false)` se piorou, `None` se ficou praticamente igual
    pub fn better(&self) -> Option<bool> {
        let gain = if self.lower { self.before - self.after } else { self.after - self.before };
        let clear = if self.percent { 1.0 } else { 0.1 };
        (gain.abs() >= clear).then_some(gain > 0.0)
    }
}

/// As partidas jogadas depois da última que `base` tinha. Vale a data das partidas, e não a da análise,
/// porque o chess.com demora a entregar as recentes.
pub fn new_games<'a>(base: &[Digest], digests: &'a [Digest]) -> Vec<&'a Digest> {
    let last = base.iter().map(|g| g.raw.end_time).max();
    digests.iter().filter(|g| Some(g.raw.end_time) > last).collect()
}

/// Fecha o plano de `old`: as partidas novas contra as de `base`, com que ele começou, sem misturar os dois lados.
/// `None` se não há partidas para comparar.
pub fn close_plan(old: &Saved, base: &[Digest], digests: &[Digest]) -> Option<PastPlan> {
    let plan = old.plan.first()?;
    let new = new_games(base, digests);
    if new.len() < MIN_NEW || base.len() < MIN_NEW {
        return None;
    }
    let mut progress = old.progress.clone();
    // a análise nova é a última tarefa do último dia
    if let Some(last) = plan.days.last() {
        progress.set_task(last.n, last.tasks.len() - 1, last.tasks.len(), true);
    }
    let score = |list: &[Digest]| build_overview(list, &build_report(list)).score;
    let mut past = PastPlan {
        title: plan.title.clone(),
        days: progress.days.len(),
        before: score(base),
        score: score(&new.iter().map(|g| (*g).clone()).collect::<Vec<_>>()),
        headline: String::new(),
        games: (new.len(), base.len()),
        changes: vec![],
    };
    let before: Vec<&Digest> = base.iter().collect();

    let graves = |list: &[&Digest]| Some(list.iter().flat_map(|g| &g.errors).filter(|e| e.is_grave()).count() as f64 / list.len() as f64);
    let accuracy = |list: &[&Digest]| {
        let known: Vec<f64> = list.iter().filter_map(|g| g.accuracy).collect();
        (!known.is_empty()).then(|| mean(&known))
    };
    let mut add = |label: &str, value: (Option<f64>, Option<f64>), percent: bool, lower: bool, focus: bool| {
        if let (Some(before), Some(after)) = value {
            past.changes.push(Change { label: label.into(), before, after, percent, lower, focus });
        }
    };
    add("Erros graves por partida", (graves(&before), graves(&new)), false, true, false);
    let focus = measure(&plan.title, &before).zip(measure(&plan.title, &new));
    if let Some((a, b)) = &focus {
        add(a.label, (Some(a.value), Some(b.value)), a.percent, a.lower, true);
    }
    add("Precisão média", (accuracy(&before), accuracy(&new)), true, false, false);
    add("Erros do adversário aproveitados", (punished_share(&before), punished_share(&new)), true, false, false);

    past.headline = match past.changes.iter().find(|c| c.focus).map(Change::better) {
        Some(Some(true)) => focus.map_or(String::new(), |f| f.0.better.into()),
        Some(Some(false)) => "O foco do plano piorou".into(),
        Some(None) => "O foco do plano ficou igual".into(),
        None => "O que mudou".into(),
    };
    Some(past)
}

#[cfg(test)]
mod tests {
    use super::Change;

    #[test]
    fn mudanca_pequena_nao_conta() {
        let change = |before, after, percent, lower| Change { label: String::new(), before, after, percent, lower, focus: false }.better();
        assert_eq!(change(3.9, 3.1, false, true), Some(true));
        assert_eq!(change(3.9, 3.95, false, true), None);
        assert_eq!(change(57.0, 55.0, true, false), Some(false));
        assert_eq!(change(76.5, 76.9, true, false), None);
    }
}
