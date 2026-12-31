//! Estado da aba Perfil: o jogador escolhido, a análise em andamento e o relatório aberto. A análise continua fora da aba.
use chrono::Local;
use dioxus::{
    core::{Task, spawn_forever},
    prelude::*,
};
use futures_util::stream::{self, StreamExt};
use std::{collections::HashSet, io, pin::pin, rc::Rc, time::Instant};

use super::{
    state::{ENGINE, State, last_site, remove, set_last, store, stored, stored_keys},
    training::Goal,
};
use crate::{
    engine::{parallel, search},
    jobs::Turn,
    profile::{
        Cache, Digest, MIN_NEW, Overview, Progress, Puzzle, Report, Saved, build_overview, build_plan, build_puzzles, build_report,
        close_plan, digest_game, digest_key, new_games, report_id,
    },
    sources::{SPEEDS, Site, last_games, player_counts},
    store::Shop,
    training::Rating,
};

pub const PUZZLES: usize = 30;
const MIN_GAMES: usize = 5;

#[derive(Clone, Copy)]
pub struct ProfileState {
    pub site: Signal<Site>,
    pub player: Signal<Option<Player>>,
    /// A escolha das partidas, que continua a mesma depois de parar ou sair
    pub classes: Signal<Vec<&'static str>>,
    pub max: Signal<usize>,
    pub depth: Signal<usize>,
    pub job: Signal<Option<Job>>,
    pub error: Signal<String>,
    /// Relatórios guardados, do mais novo ao mais antigo. O progresso de cada um pode estar atrasado.
    pub list: Signal<Vec<Saved>>,
    /// O relatório na tela
    pub open: Signal<Option<Saved>>,
    pub report: Signal<Option<Rc<Report>>>,
    pub overview: Signal<Option<Rc<Overview>>>,
    /// O rating do jogador na partida mais nova do relatório
    pub rating: Signal<Option<Rating>>,
    pub tab: Signal<String>,
    pub puzzle: Signal<usize>,
    task: Signal<Option<Task>>,
}

/// Quantas partidas uma análise pode ter
pub const AMOUNTS: &[(&str, usize)] = &[("Últimas 50", 50), ("Últimas 100", 100), ("Últimas 300", 300)];

#[derive(Clone, PartialEq)]
pub struct Player {
    pub site: Site,
    /// Em minúsculas
    pub nick: String,
    /// Partidas em cada ritmo já jogado
    pub counts: Vec<(&'static str, u64)>,
}

#[derive(Clone, PartialEq)]
pub struct Job {
    pub text: String,
    pub done: usize,
    pub total: usize,
}

#[derive(Clone, PartialEq)]
pub struct Choice {
    pub player: Player,
    pub classes: Vec<&'static str>,
    pub max: usize,
    pub depth: u32,
}

impl ProfileState {
    pub fn new() -> Self {
        Self {
            site: Signal::new(last_site()),
            player: Signal::new(None),
            classes: Signal::new(vec![]),
            max: Signal::new(300),
            depth: Signal::new(12),
            job: Signal::new(None),
            error: Signal::new(String::new()),
            list: Signal::new(saved_reports()),
            open: Signal::new(None),
            report: Signal::new(None),
            overview: Signal::new(None),
            rating: Signal::new(None),
            tab: Signal::new(String::new()),
            puzzle: Signal::new(0),
            task: Signal::new(None),
        }
    }

    pub async fn find(mut self, site: Site, nick: String) {
        self.error.set(String::new());
        match player_counts(site, &nick).await {
            Ok(counts) if counts.is_empty() => self.error.set("Esse usuário não tem partidas públicas.".into()),
            Ok(counts) => {
                set_last(site, &nick);
                let same = self.player.peek().as_ref().is_some_and(|p| (p.site, &p.nick) == (site, &nick));
                if !same {
                    // começa com o ritmo mais jogado; no empate, o mais rápido
                    self.classes.set(counts.iter().rev().max_by_key(|c| c.1).map(|c| c.0).into_iter().collect());
                }
                self.player.set(Some(Player { site, nick, counts }));
            }
            Err(e) => self.error.set(e),
        }
    }

    pub fn start(mut self, choice: Choice) {
        if choice.classes.is_empty() {
            return self.error.set("Escolha pelo menos um ritmo.".into());
        }
        self.error.set(String::new());
        self.progress("Buscando partidas…".into(), 0, choice.max);
        self.task.set(Some(spawn_forever(async move {
            let result = self.analyse(&choice).await;
            self.task.set(None);
            self.job.set(None);
            if let Err(e) = result {
                self.error.set(e);
            }
        })));
    }

    /// Fecha o plano: a mesma análise, com as partidas de agora
    pub fn start_again(self) {
        let Some(saved) = self.open.peek().clone() else { return };
        self.close();
        self.start(Choice {
            player: Player { site: saved.site, nick: saved.username, counts: vec![] },
            classes: SPEEDS.into_iter().filter(|s| saved.classes.iter().any(|c| c == s)).collect(),
            max: AMOUNTS.iter().map(|a| a.1).find(|n| *n >= saved.games + saved.failed).unwrap_or(300),
            depth: saved.depth,
        });
    }

    /// As partidas já resumidas ficam guardadas
    pub fn stop(mut self) {
        if let Some(task) = self.task.take() {
            task.cancel();
        }
        self.job.set(None);
    }

    fn progress(mut self, text: String, done: usize, total: usize) {
        self.job.set(Some(Job { text, done, total }));
    }

    async fn analyse(mut self, choice: &Choice) -> Result<(), String> {
        let Choice { player: Player { site, nick, .. }, classes, max, depth } = choice;
        let (site, max, depth) = (*site, *max, *depth);
        let games = last_games(site, nick, classes, max, |n| self.progress(format!("Buscando partidas… {n} de {max}"), n, max)).await?;
        if games.len() < MIN_GAMES {
            return Err(format!("Só encontrei {} partida(s) nesse ritmo. São necessárias pelo menos {MIN_GAMES}.", games.len()));
        }

        // atrás das partidas que o usuário abrir enquanto isso
        let turn = Turn::new();
        let engine_error = |e: io::Error| format!("Falha na análise: {e}");
        let key = |url: &str| digest_key(ENGINE, depth, nick, url);
        let mut digests: Vec<Option<Digest>> = games.iter().map(|g| stored(Shop::Digests, &key(&g.url))).collect();
        let pending: Vec<usize> = (0..games.len()).filter(|i| digests[*i].is_none()).collect();
        let (todo, cached) = (pending.len(), games.len() - pending.len());
        let cache = Cache::default();
        let analyse = async |fen: String, depth: u32| search(&fen, depth, 1, &turn).await;
        let mut running = pin!(
            stream::iter(pending)
                .map(|i| {
                    let (raw, cache, analyse) = (&games[i], &cache, &analyse);
                    async move { (i, digest_game(raw, nick, depth, cache, analyse).await) }
                })
                .buffer_unordered(parallel())
        );
        let started = Instant::now();
        let (mut done, mut failed) = (0, 0);
        loop {
            let left = started.elapsed().as_secs_f64() / f64::from(done.max(1)) * (todo as f64 - f64::from(done));
            let left = if done < 5 || left == 0.0 { String::new() } else { remaining(left) };
            let ready = cached + done as usize;
            self.progress(format!("Analisando partidas: {ready} de {}{left}", games.len()), ready, games.len());
            let Some((i, digest)) = running.next().await else { break };
            match digest.map_err(engine_error)? {
                Some(digest) => {
                    store(Shop::Digests, &key(&games[i].url), &digest);
                    digests[i] = Some(digest);
                }
                None => failed += 1, // PGN que não deu para ler: segue sem ela
            }
            done += 1;
        }
        let digests: Vec<Digest> = digests.into_iter().flatten().collect();
        if digests.len() < MIN_GAMES {
            return Err("Não consegui analisar partidas suficientes para montar o perfil.".into());
        }

        let report = build_report(&digests);
        let progress = |n: usize| self.progress(format!("Montando os puzzles dos seus erros: {n} de {PUZZLES}"), n, PUZZLES);
        progress(0);
        let deep = async |fen: String, depth: u32| search(&fen, depth, 3, &turn).await;
        let puzzles = build_puzzles(&digests, PUZZLES, parallel(), deep, progress).await.map_err(engine_error)?;
        let load = |keys: &[String]| -> Vec<Digest> { keys.iter().filter_map(|k| stored(Shop::Digests, k)).collect() };
        let mut old = stored::<Saved>(Shop::Reports, &report_id(site, nick, classes));
        let mut base_keys = vec![];
        let mut base = vec![];
        if let Some(old) = &mut old {
            old.upgrade();
            base_keys = if old.base_keys.is_empty() { old.digest_keys.clone() } else { old.base_keys.clone() };
            base = load(&base_keys);
        }
        let pending = new_games(&base, &digests).len();
        let news = old.is_some();
        let mut saved = Saved {
            username: nick.clone(),
            site,
            classes: classes.iter().map(|c| c.to_string()).collect(),
            depth,
            created_at: Local::now().timestamp(),
            games: digests.len(),
            failed,
            digest_keys: digests.iter().map(|g| key(&g.raw.url)).collect(),
            plan: vec![],
            puzzles,
            progress: Progress::default(),
            past: vec![],
            base_keys: vec![],
            pending: 0,
        };
        match old {
            // poucas partidas novas: o plano continua, e elas se somam às próximas
            Some(old) if !base.is_empty() && pending < MIN_NEW => {
                saved = Saved { plan: old.plan, puzzles: old.puzzles, progress: old.progress, past: old.past, base_keys, pending, ..saved };
            }
            old => {
                if let Some(mut old) = old {
                    saved.past = std::mem::take(&mut old.past);
                    saved.past.extend(close_plan(&old, &base, &digests));
                    // puzzles já resolvidos continuam marcados e não voltam ao plano
                    saved.progress.puzzles = old.progress.puzzles;
                }
                let fresh: Vec<&Puzzle> = saved.puzzles.iter().filter(|p| saved.progress.puzzles.get(&p.id) != Some(&true)).collect();
                saved.plan = vec![build_plan(&report, &fresh)];
            }
        }
        store(Shop::Reports, &saved.id(), &saved);
        self.list.set(saved_reports());
        self.show(saved, report, &digests);
        if news {
            self.tab.set("plan".into());
        }
        Ok(())
    }

    fn show(mut self, saved: Saved, report: Report, digests: &[Digest]) {
        let newest = digests.iter().max_by_key(|g| g.raw.end_time);
        self.rating.set(newest.and_then(|g| {
            let mine = if g.color == 'w' { &g.raw.white } else { &g.raw.black };
            Some(Rating { site: saved.site, speed: g.raw.time_class.clone(), value: mine.rating? as u32 })
        }));
        self.tab.set("overview".into());
        let next = saved.puzzles.iter().position(|p| saved.progress.puzzles.get(&p.id) != Some(&true));
        self.puzzle.set(next.unwrap_or(0));
        self.overview.set(Some(Rc::new(build_overview(digests, &report))));
        self.report.set(Some(Rc::new(report)));
        self.open.set(Some(saved));
    }

    pub fn open_saved(mut self, id: &str) {
        self.error.set(String::new());
        let Some(mut saved) = stored::<Saved>(Shop::Reports, id) else { return self.list.set(saved_reports()) };
        saved.upgrade();
        let digests: Vec<Digest> = saved.digest_keys.iter().filter_map(|k| stored(Shop::Digests, k)).collect();
        if digests.is_empty() {
            return self.error.set("Os dados dessa análise não estão mais salvos. Rode a análise de novo.".into());
        }
        self.show(saved, build_report(&digests), &digests);
    }

    pub fn close(mut self) {
        self.open.set(None);
        self.report.set(None);
    }

    /// Apaga o relatório, com plano e puzzles, e os resumos que nenhum outro relatório usa
    pub fn delete(mut self, id: &str) {
        let (mine, others): (Vec<Saved>, Vec<Saved>) = saved_reports().into_iter().partition(|r| r.id() == id);
        let used: HashSet<&String> = others.iter().flat_map(|r| &r.digest_keys).collect();
        remove(Shop::Reports, id);
        mine.iter().flat_map(|r| &r.digest_keys).filter(|k| !used.contains(k)).for_each(|k| remove(Shop::Digests, k));
        self.list.set(others);
    }

    /// Muda o progresso do relatório na tela e guarda
    pub fn update(mut self, change: impl FnOnce(&mut Saved)) {
        if let Some(saved) = &mut *self.open.write() {
            change(saved);
            store(Shop::Reports, &saved.id(), saved);
        }
    }

    /// Conta mais um puzzle na tarefa do plano, mesmo com o relatório fechado
    pub fn solve_drill(self, goal: &Goal) {
        let (id, created_at) = &goal.report;
        let solve = |s: &mut Saved| {
            if s.created_at == *created_at {
                s.progress.solve(goal.day, goal.task.0, goal.task.1, goal.count);
            }
        };
        if self.open.peek().as_ref().is_some_and(|s| s.id() == *id) {
            self.update(solve);
        } else if let Some(mut saved) = stored::<Saved>(Shop::Reports, id) {
            saved.upgrade();
            solve(&mut saved);
            store(Shop::Reports, id, &saved);
        }
    }

    /// Marca no plano a tarefa de resolver este puzzle dos próprios erros
    pub fn solve_task(self, puzzle: &str) {
        self.update(|s| {
            if let Some(d) = s.plan.first().and_then(|w| w.days.iter().find(|d| d.puzzle.as_deref() == Some(puzzle))) {
                s.progress.set_task(d.n, d.tasks.len(), d.tasks.len() + 1, true);
            }
        });
    }

    /// Vai para o primeiro puzzle que ainda não teve acerto de primeira
    pub fn show_redo(mut self) {
        let first = self.open.peek().as_ref().and_then(|s| s.puzzles.iter().position(|p| s.progress.puzzles.get(&p.id) == Some(&false)));
        self.puzzle.set(first.unwrap_or(0));
    }

    pub fn show_plan(mut self, id: &str) {
        if self.open.peek().as_ref().is_none_or(|s| s.id() != id) {
            self.open_saved(id);
        }
        self.tab.set("plan".into());
    }

    /// Abre uma partida do relatório, depois do lance `at`, com a análise que o perfil já fez
    pub fn open_game(self, state: State, url: &str, at: usize) {
        let digest = self.open.peek().as_ref().and_then(|s| {
            let digest: Digest = stored(Shop::Digests, &digest_key(ENGINE, s.depth, &s.username, url))?;
            Some((digest, s.username.clone(), s.depth))
        });
        if let Some((digest, nick, depth)) = digest {
            state.open_from_profile(digest, &nick, depth, at);
        }
    }
}

fn saved_reports() -> Vec<Saved> {
    let mut list: Vec<Saved> = stored_keys(Shop::Reports).iter().filter_map(|k| stored(Shop::Reports, k)).collect();
    list.sort_by_key(|r| std::cmp::Reverse(r.created_at));
    list
}

fn remaining(seconds: f64) -> String {
    if seconds >= 90.0 {
        format!(" · cerca de {} min restantes", (seconds / 60.0).round())
    } else {
        format!(" · cerca de {} s restantes", ((seconds / 5.0).ceil() * 5.0).max(5.0))
    }
}
