//! Estado das telas: jogador buscado, partidas abertas, preferências e a análise de cada partida.
use dioxus::{
    core::{Task, spawn_forever},
    prelude::*,
};
use serde::{Serialize, de::DeserializeOwned};
use shakmaty::{Color, Move};
use std::{cell::LazyCell, collections::HashMap, io, time::Instant};

use super::{Screen, board::Arrow};
use crate::{
    analysis::{Saved, analyze_game, evaluate_position, judge_one, pack_analysis, restore_analysis},
    engine::{parallel, search},
    game::{Game, parse_game},
    jobs::Turn,
    lines::{At, LineId, Lines, Pending},
    profile::Digest,
    sources::{Account, RawGame, Site, opening_name},
    store::{Shop, Store, data_dir},
};

pub const ENGINE: &str = "Stockfish 19";

#[derive(Clone, Copy)]
pub struct State {
    pub screen: Signal<Screen>,
    pub account: Signal<Option<Account>>,
    pub tabs: Signal<Vec<Open>>,
    pub active: Signal<usize>,
    /// Havia uma partida na tela ao sair para o Perfil
    pub was_open: Signal<bool>,
    pub depth: Signal<u32>,
    pub animation: Signal<u32>,
}

/// Uma partida aberta. Copiar é barato: são só referências para os dados.
// shortcut: os dados de uma aba fechada (poucos KB) só são liberados ao fechar o app
#[derive(Clone, Copy, PartialEq)]
pub struct Open {
    pub raw: Signal<RawGame>,
    /// Nick do dono da lista, em minúsculas
    pub user: Signal<String>,
    pub me: Color,
    pub game: Signal<Game>,
    pub at: Signal<At>,
    pub lines: Signal<Lines>,
    /// Setas e círculos desenhados em cada posição; no círculo, as duas casas são a mesma
    pub marks: Signal<HashMap<At, Vec<Arrow>>>,
    pub flipped: Signal<bool>,
    /// Aberta pelo relatório do Perfil: é para lá que ela volta
    pub from_profile: Signal<bool>,
    /// Aba do painel: "summary" ou "moves"
    pub panel: Signal<String>,
    pub status: Signal<Status>,
    task: Signal<Option<Task>>,
    /// A avaliação das variantes, que corre junto com a da partida
    pub lines_task: Signal<Option<Task>>,
    /// A vez desta partida entre as que estão em análise
    turn: Signal<Turn>,
    /// Profundidade da última análise: as variantes usam a mesma
    depth: Signal<u32>,
}

#[derive(Clone, PartialEq)]
pub enum Status {
    Loading,
    Running {
        done: usize,
        total: usize,
        depth: u32,
        seconds_left: Option<u64>,
    },
    /// Pronta. `info`: motor, profundidade e tempo
    Done {
        info: String,
        seen: bool,
    },
    /// Interrompida ou com falha
    Stopped(String),
}

impl State {
    pub fn new() -> Self {
        Self {
            screen: Signal::new(Screen::Search),
            account: Signal::new(None),
            tabs: Signal::new(vec![]),
            active: Signal::new(0),
            was_open: Signal::new(false),
            depth: Signal::new(pref("depth").unwrap_or(16)),
            animation: Signal::new(pref("anim").unwrap_or(220)),
        }
    }

    /// A partida na tela
    pub fn current(&self) -> Option<Open> {
        self.tabs.read().get((self.active)()).copied().filter(|_| (self.screen)() == Screen::Review)
    }

    pub fn show_tab(mut self, i: usize) {
        self.active.set(i);
        self.screen.set(Screen::Review);
        let open = self.tabs.peek()[i];
        open.mark_seen();
        open.turn.peek().raise();
    }

    /// Em análise, mas atrás de outra partida
    pub fn queued(&self, open: Open) -> bool {
        let running = |o: &Open| matches!(&*o.status.read(), Status::Loading | Status::Running { .. });
        let rank = |o: &Open| o.turn.read().rank();
        running(&open) && self.tabs.read().iter().any(|o| running(o) && rank(o) > rank(&open))
    }

    /// Volta à partida que estava aberta, ou à lista
    pub fn back_to_matches(self) {
        let active = *self.active.peek();
        if *self.was_open.peek() && active < self.tabs.peek().len() { self.show_tab(active) } else { self.show_games() }
    }

    /// Abre a partida numa aba nova, ou volta para a aba dela
    pub fn open(self, raw: RawGame, user: &str) {
        let (mut open, is_new) = self.tab_for(raw, user);
        open.from_profile.set(false);
        if is_new && !self.reopen(open) {
            self.analyse(open);
        }
    }

    /// Abre no lance `at`. Vale qualquer análise guardada desta partida e, sem ela, a do perfil.
    pub fn open_from_profile(self, digest: Digest, user: &str, depth: u32, at: usize) {
        let (mut open, is_new) = self.tab_for(digest.raw, user);
        open.from_profile.set(true);
        if is_new {
            let info = format!("{ENGINE} · profundidade {depth}, na análise de perfil");
            let mine = Saved { engine: ENGINE.into(), depth, info, evals: digest.evals, brilliants: vec![] };
            let full = stored(Shop::Analyses, &open.raw.peek().url);
            if !full.is_some_and(|s| self.restore(open, s)) && !self.restore(open, mine) {
                self.analyse(open);
            }
        }
        let last = open.game.peek().plies.len();
        open.at.set(At::Game(at.min(last)));
    }

    /// Mostra a aba da partida; a segunda resposta diz se ela é nova
    fn tab_for(mut self, raw: RawGame, user: &str) -> (Open, bool) {
        let known = self.tabs.peek().iter().position(|o| o.raw.peek().url == raw.url && *o.user.peek() == user);
        if let Some(i) = known {
            self.show_tab(i);
            return (self.tabs.peek()[i], false);
        }
        let me = if raw.white.username.to_lowercase() == user { Color::White } else { Color::Black };
        let root = ScopeId::ROOT;
        let open = Open {
            game: Signal::new_in_scope(Game::default(), root),
            raw: Signal::new_in_scope(raw, root),
            user: Signal::new_in_scope(user.into(), root),
            me,
            at: Signal::new_in_scope(At::Game(0), root),
            lines: Signal::new_in_scope(Lines::default(), root),
            marks: Signal::new_in_scope(HashMap::new(), root),
            flipped: Signal::new_in_scope(me.is_black(), root),
            from_profile: Signal::new_in_scope(false, root),
            panel: Signal::new_in_scope("summary".into(), root),
            status: Signal::new_in_scope(Status::Loading, root),
            task: Signal::new_in_scope(None, root),
            lines_task: Signal::new_in_scope(None, root),
            turn: Signal::new_in_scope(Turn::new(), root),
            depth: Signal::new_in_scope(0, root),
        };
        self.tabs.write().push(open);
        self.show_tab(self.tabs.peek().len() - 1);
        (open, true)
    }

    /// Mostra a análise guardada, se ela é deste motor e da profundidade escolhida agora
    fn reopen(self, open: Open) -> bool {
        let depth = *self.depth.peek();
        let saved = stored::<Saved>(Shop::Analyses, &open.raw.peek().url).filter(|s| s.engine == ENGINE && s.depth == depth);
        saved.is_some_and(|s| self.restore(open, s))
    }

    fn restore(self, mut open: Open, saved: Saved) -> bool {
        let Ok(mut game) = build_game(&open.raw.peek()) else { return false };
        if restore_analysis(&mut game, saved.evals, saved.brilliants).is_none() {
            return false;
        }
        open.game.set(game);
        open.depth.set(saved.depth);
        open.status.set(Status::Done { info: saved.info, seen: true });
        true
    }

    /// Fechar a aba que está na tela volta para a lista; fechar outra não muda a tela
    pub fn close(mut self, i: usize) {
        let open = self.tabs.write().remove(i);
        open.cancel();
        open.cancel_lines();
        let active = *self.active.peek();
        if i == active && *self.screen.peek() == Screen::Review {
            self.show_games();
        }
        if i < active {
            self.active.set(active - 1);
        }
    }

    pub fn show_profile(mut self) {
        self.screen.set(Screen::Profile);
    }

    pub fn show_games(mut self) {
        let screen = if self.account.peek().is_some() { Screen::Games } else { Screen::Search };
        self.screen.set(screen);
    }

    /// Analisa do começo, com a profundidade escolhida agora. Continua mesmo fora da tela.
    pub fn analyse(self, mut open: Open) {
        open.cancel();
        open.cancel_lines();
        let mut game = match build_game(&open.raw.peek()) {
            Ok(g) => g,
            Err(e) => return open.status.set(Status::Stopped(format!("Não consegui ler esta partida: {e}"))),
        };
        open.game.set(game.clone());
        open.status.set(Status::Loading);
        let depth = *self.depth.peek();
        let turn = open.turn.peek().clone();
        turn.raise();
        open.depth.set(depth);
        open.lines.write().forget_evals();
        open.evaluate_lines();
        open.task.set(Some(spawn_forever(async move {
            // shortcut: conta também a espera na fila; medir por busca se o tempo restante confundir
            let started = Instant::now();
            let progress = |done: usize, total: usize| {
                let left = started.elapsed().as_secs_f64() / done as f64 * (total - done) as f64;
                open.status.set(Status::Running { done, total, depth, seconds_left: (done > 2).then_some(left.round() as u64) });
            };
            let result = analyze_game(&mut game, depth, parallel(), async |fen, depth| search(&fen, depth, 2, &turn).await, progress).await;
            open.task.set(None);
            match result {
                Ok(()) => {
                    let info = format!("{ENGINE} · profundidade {depth} · {}s", started.elapsed().as_secs_f64().round());
                    if let Some(saved) = pack_analysis(&game, ENGINE, depth, info.clone()) {
                        store(Shop::Analyses, &open.raw.peek().url, &saved);
                    }
                    open.game.set(game);
                    let seen = self.current() == Some(open);
                    open.status.set(Status::Done { info, seen });
                }
                Err(e) => open.status.set(Status::Stopped(format!("Falha na análise: {e}"))),
            }
        })));
    }
}

impl Open {
    /// Nome e rating do adversário; o rating pode faltar
    pub fn opponent(&self) -> (String, Option<f64>) {
        let raw = self.raw.read();
        let side = self.me.fold_wb(&raw.black, &raw.white);
        (side.username.clone(), side.rating)
    }

    pub fn stop(mut self) {
        self.cancel();
        self.status.set(Status::Stopped("Análise interrompida. Clique em \"Analisar novamente\" para refazer.".into()));
    }

    fn cancel(mut self) {
        if let Some(task) = self.task.write().take() {
            task.cancel();
        }
    }

    fn mark_seen(mut self) {
        if matches!(&*self.status.peek(), Status::Done { seen: false, .. })
            && let Status::Done { seen, .. } = &mut *self.status.write()
        {
            *seen = true;
        }
    }

    fn cancel_lines(mut self) {
        if let Some(task) = self.lines_task.write().take() {
            task.cancel();
        }
    }

    /// Joga um lance no tabuleiro: avança, ou cria e continua uma variante
    pub fn play(mut self, m: Move) {
        let at = *self.at.peek();
        let next = self.lines.write().play(&self.game.peek(), at, m);
        self.at.set(next);
        if matches!(next, At::Line(..)) {
            self.panel.set("moves".into());
            self.evaluate_lines();
        }
    }

    /// Apaga a variante a partir do lance `from`; 0 apaga ela toda
    pub fn delete_line(mut self, id: LineId, from: usize) {
        // a resposta de um lance apagado não pode cair no que for jogado no lugar dele
        self.cancel_lines();
        let at = *self.at.peek();
        let next = self.lines.write().delete(id, from, at);
        self.at.set(next);
        self.evaluate_lines();
    }

    /// Avalia o que falta nas variantes, uma posição por vez, sem parar a análise da partida
    fn evaluate_lines(mut self) {
        if self.lines_task.peek().is_some() {
            return; // a que está correndo já vai chegar no lance novo
        }
        self.lines_task.set(Some(spawn_forever(async move {
            if let Err(e) = self.evaluate_pending().await {
                eprintln!("A variante não foi avaliada: {e}");
            }
            self.lines_task.set(None);
        })));
    }

    async fn evaluate_pending(mut self) -> io::Result<()> {
        let depth = *self.depth.peek();
        let turn = Turn::urgent();
        let analyse = async |fen: String, depth: u32| search(&fen, depth, 2, &turn).await;
        loop {
            let next = self.lines.peek().pending(&self.game.peek(), *self.at.peek());
            match next {
                Some(Pending::Position(at, pos)) => {
                    let eval = evaluate_position(&pos, depth, &analyse).await?;
                    self.lines.write().set_eval(at, eval);
                }
                Some(Pending::Move { at, ply, previous, before, after }) => {
                    let ply = judge_one(*ply, previous.map(|p| *p), &before, &after, depth, &analyse).await?;
                    self.lines.write().set_ply(at, ply);
                }
                None => return Ok(()),
            }
        }
    }

    /// Desenha uma marca nesta posição, ou apaga a que já está ali. `None` limpa todas.
    pub fn mark(mut self, mark: Option<Arrow>) {
        let mut all = self.marks.write();
        let marks = all.entry(*self.at.peek()).or_default();
        let Some(mark) = mark else { return marks.clear() };
        let repeated = marks.contains(&mark);
        marks.retain(|m| (m.from, m.to) != (mark.from, mark.to));
        if !repeated {
            marks.push(mark);
        }
    }

    pub fn step(mut self, forward: bool) {
        let next = self.lines.peek().step(&self.game.peek(), *self.at.peek(), forward);
        self.at.set(next);
    }

    pub fn go_to_end(mut self) {
        let last = self.game.peek().plies.len();
        self.at.set(At::Game(last));
    }

    pub fn key(mut self, key: &str) {
        match key {
            "ArrowLeft" => self.step(false),
            "ArrowRight" => self.step(true),
            "Home" | "ArrowUp" => self.at.set(At::Game(0)),
            "End" | "ArrowDown" => self.go_to_end(),
            "Escape" => {
                let root = self.lines.peek().root(*self.at.peek());
                self.at.set(At::Game(root));
            }
            _ => self.flipped.toggle(),
        }
    }
}

fn build_game(raw: &RawGame) -> Result<Game, String> {
    let mut game = parse_game(raw.pgn.as_deref().unwrap_or_default())?;
    game.time_class.clone_from(&raw.time_class);
    game.opening = opening_name(raw);
    // o PGN do Lichess só diz "Normal" ou "Time forfeit"; a descrição completa vem do site
    if let Some(t) = &raw.termination {
        game.headers.insert("Termination".into(), t.clone());
    }
    Ok(game)
}

// ---------- dados salvos ----------

thread_local! {
    /// `None` se a pasta de dados não puder ser usada: o app funciona, só não lembra de nada
    static STORE: LazyCell<Option<Store>> = const { LazyCell::new(|| {
        Store::open(&data_dir().join("dados.db")).map_err(|e| eprintln!("Dados não serão salvos: {e}")).ok()
    }) };
}

pub fn stored<T: DeserializeOwned>(shop: Shop, key: &str) -> Option<T> {
    STORE.with(|s| s.as_ref()?.get(shop, key).ok()?)
}

pub fn store(shop: Shop, key: &str, value: &impl Serialize) {
    STORE.with(|s| {
        if let Some(Err(e)) = s.as_ref().map(|s| s.put(shop, key, value)) {
            eprintln!("{key} não foi salvo: {e}");
        }
    });
}

pub fn stored_keys(shop: Shop) -> Vec<String> {
    STORE.with(|s| s.as_ref()?.keys(shop).ok()).unwrap_or_default()
}

pub fn remove(shop: Shop, key: &str) {
    STORE.with(|s| {
        if let Some(Err(e)) = s.as_ref().map(|s| s.delete(shop, key)) {
            eprintln!("{key} não foi apagado: {e}");
        }
    });
}

pub fn last_site() -> Site {
    if pref::<String>("lastPlatform").as_deref() == Some(Site::Lichess.key()) { Site::Lichess } else { Site::ChessCom }
}

/// O último nick buscado no site
pub fn last_nick(site: Site) -> String {
    pref(&format!("lastUser:{}", site.key())).unwrap_or_default()
}

pub fn set_last(site: Site, nick: &str) {
    set_pref("lastPlatform", &site.key());
    set_pref(&format!("lastUser:{}", site.key()), &nick);
}

pub fn pref<T: DeserializeOwned>(name: &str) -> Option<T> {
    stored(Shop::Prefs, name)
}

pub fn set_pref(name: &str, value: &impl Serialize) {
    store(Shop::Prefs, name, value);
}
