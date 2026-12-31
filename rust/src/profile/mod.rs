//! Aba Perfil: resume muitas partidas e junta tudo em causas de derrota, erros repetidos, estilo, plano e puzzles.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::sources::Site;

mod digest;
mod evolution;
mod plan;
mod puzzles;
mod report;
mod score;
mod style;

pub use digest::{Cache, Digest, GameError, Theme, digest_game, digest_key};
pub use evolution::{Change, MIN_NEW, PastPlan, close_plan, new_games};
#[cfg(test)]
pub use plan::drills;
pub use plan::{AGAIN, Day, REDO, Week, build_plan};
pub use puzzles::{Puzzle, build_puzzles};
pub use report::{Example, Opening, Report, build_report};
pub use score::{Level, Overview, PHASES, RatingPoint, Skill, build_overview};

/// O que fica guardado de uma análise de perfil. O relatório é refeito a partir dos resumos das partidas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub username: String,
    pub site: Site,
    /// Na ordem de `sources::SPEEDS`
    pub classes: Vec<String>,
    pub depth: u32,
    /// Em segundos
    pub created_at: i64,
    pub games: usize,
    /// Partidas que não puderam ser lidas
    pub failed: usize,
    pub digest_keys: Vec<String>,
    pub puzzles: Vec<Puzzle>,
    /// Uma semana só. Os relatórios guardados com o plano de 30 dias têm mais, até passar por `upgrade`.
    pub plan: Vec<Week>,
    pub progress: Progress,
    /// Planos já fechados, do mais antigo ao mais novo
    #[serde(default)]
    pub past: Vec<PastPlan>,
    /// Resumos com que o plano atual começou. Vazio: os mesmos do relatório.
    #[serde(default)]
    pub base_keys: Vec<String>,
    /// Partidas novas desde então, ainda poucas para medir a evolução
    #[serde(default)]
    pub pending: usize,
}

impl Saved {
    /// Uma análise nova do mesmo jogador, no mesmo site e nos mesmos ritmos, toma o lugar da antiga
    pub fn id(&self) -> String {
        report_id(self.site, &self.username, &self.classes)
    }

    /// Troca o plano de 30 dias pela primeira semana dele, com o que já foi feito nela
    pub fn upgrade(&mut self) {
        if self.plan.len() > 1 {
            self.plan.truncate(1);
            self.plan = self.plan.drain(..).map(plan::first_week).collect();
            let p = &mut self.progress;
            // o último dia mudou de tarefas
            p.days.retain(|d| *d < 7);
            p.tasks.retain(|t| t.0 < 7);
            p.drills.retain(|d, _| *d < 7);
        }
    }

    /// Ainda sem acerto de primeira, entre os já tentados
    pub fn to_redo(&self) -> usize {
        self.puzzles.iter().filter(|p| self.progress.puzzles.get(&p.id) == Some(&false)).count()
    }
}

pub fn report_id<S: AsRef<str>>(site: Site, nick: &str, classes: &[S]) -> String {
    let classes: Vec<&str> = classes.iter().map(AsRef::as_ref).collect();
    format!("{}:{nick}:{}", site.key(), classes.join("+"))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Resolvido na primeira tentativa ou não, pelo id do puzzle
    pub puzzles: HashMap<String, bool>,
    /// Dias do plano concluídos
    pub days: Vec<u32>,
    /// Tarefas concluídas nos outros dias, como (dia, posição)
    #[serde(default)]
    pub tasks: Vec<(u32, usize)>,
    /// Puzzles do tema já resolvidos em cada dia
    #[serde(default)]
    pub drills: HashMap<u32, u32>,
}

impl Progress {
    pub fn task_done(&self, day: u32, task: usize) -> bool {
        self.days.contains(&day) || self.tasks.contains(&(day, task))
    }

    pub fn set_day(&mut self, day: u32, done: bool) {
        self.days.retain(|d| *d != day);
        self.tasks.retain(|t| t.0 != day);
        if done {
            self.days.push(day);
        } else {
            self.drills.remove(&day);
        }
    }

    /// O dia fica concluído junto com a última das `count` tarefas
    pub fn set_task(&mut self, day: u32, task: usize, count: usize, done: bool) {
        let list: Vec<usize> = (0..count).filter(|i| if *i == task { done } else { self.task_done(day, *i) }).collect();
        self.days.retain(|d| *d != day);
        self.tasks.retain(|t| t.0 != day);
        if list.len() == count {
            self.days.push(day);
        } else {
            self.tasks.extend(list.into_iter().map(|i| (day, i)));
        }
    }

    /// Mais um puzzle do dia resolvido; ao chegar em `goal`, a tarefa fica concluída
    pub fn solve(&mut self, day: u32, task: usize, count: usize, goal: u32) {
        let solved = self.drills.entry(day).or_default();
        *solved += 1;
        if *solved >= goal {
            self.set_task(day, task, count, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Progress;

    #[test]
    fn tarefas_completam_o_dia() {
        let mut p: Progress = serde_json::from_str(r#"{"puzzles":{},"days":[2]}"#).unwrap(); // guardado antes de haver tarefas
        assert!(p.task_done(2, 1));
        p.solve(1, 0, 2, 2);
        assert!(!p.task_done(1, 0));
        p.solve(1, 0, 2, 2);
        assert!(p.task_done(1, 0) && !p.task_done(1, 1));
        p.set_task(1, 1, 2, true);
        assert_eq!(p.days, [2, 1]);
        p.set_task(2, 0, 2, false);
        assert_eq!((p.days.as_slice(), p.tasks.as_slice()), (&[1][..], &[(2, 1)][..]));
        p.set_day(1, false);
        assert!(p.days.is_empty() && p.drills.is_empty() && !p.task_done(1, 1));
    }
}
