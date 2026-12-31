//! Estado das telas: jogador buscado, partidas abertas, preferências e a análise de cada partida.
use dioxus::{
    core::{Task, spawn_forever},
    prelude::*,
};
use serde::{Serialize, de::DeserializeOwned};
use shakmaty::Color;
use std::{cell::LazyCell, io, thread, time::Instant};
use tokio::sync::Mutex;

use super::{
    Screen,
    moves::{At, Variation},
};
use crate::{
    analysis::analyze_game,
    engine::{Engine, Search, engine_path},
    game::{Game, parse_game},
    sources::{Account, RawGame, opening_name},
    store::{Shop, Store, data_dir},
};

#[derive(Clone, Copy)]
pub struct State {
    pub screen: Signal<Screen>,
    pub account: Signal<Option<Account>>,
    pub tabs: Signal<Vec<Open>>,
    pub active: Signal<usize>,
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
    pub line: Signal<Option<Variation>>,
    pub flipped: Signal<bool>,
    /// Aba do painel: "summary" ou "moves"
    pub panel: Signal<String>,
    pub status: Signal<Status>,
    task: Signal<Option<Task>>,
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
        self.tabs.peek()[i].mark_seen();
    }

    /// Abre a partida numa aba nova, ou volta para a aba dela
    pub fn open(mut self, raw: RawGame, user: &str) {
        let known = self.tabs.peek().iter().position(|o| o.raw.peek().url == raw.url && *o.user.peek() == user);
        if let Some(i) = known {
            return self.show_tab(i);
        }
        let me = if raw.white.username.to_lowercase() == user { Color::White } else { Color::Black };
        let root = ScopeId::ROOT;
        let open = Open {
            game: Signal::new_in_scope(Game::default(), root),
            raw: Signal::new_in_scope(raw, root),
            user: Signal::new_in_scope(user.into(), root),
            me,
            at: Signal::new_in_scope(At::Game(0), root),
            line: Signal::new_in_scope(None, root),
            flipped: Signal::new_in_scope(me.is_black(), root),
            panel: Signal::new_in_scope("summary".into(), root),
            status: Signal::new_in_scope(Status::Loading, root),
            task: Signal::new_in_scope(None, root),
        };
        self.tabs.write().push(open);
        self.show_tab(self.tabs.peek().len() - 1);
        self.analyse(open);
    }

    /// Fechar a aba que está na tela volta para a lista; fechar outra não muda a tela
    pub fn close(mut self, i: usize) {
        self.tabs.write().remove(i).cancel();
        let active = *self.active.peek();
        if i == active && *self.screen.peek() == Screen::Review {
            self.show_games();
        }
        if i < active {
            self.active.set(active - 1);
        }
    }

    pub fn show_games(mut self) {
        let screen = if self.account.peek().is_some() { Screen::Games } else { Screen::Search };
        self.screen.set(screen);
    }

    /// Analisa do começo, com a profundidade escolhida agora. Continua mesmo fora da tela.
    pub fn analyse(self, mut open: Open) {
        open.cancel();
        let mut game = match build_game(&open.raw.peek()) {
            Ok(g) => g,
            Err(e) => return open.status.set(Status::Stopped(format!("Não consegui ler esta partida: {e}"))),
        };
        open.game.set(game.clone());
        open.status.set(Status::Loading);
        let depth = *self.depth.peek();
        open.task.set(Some(spawn_forever(async move {
            let started = Instant::now();
            let progress = |done: usize, total: usize| {
                let left = started.elapsed().as_secs_f64() / done as f64 * (total - done) as f64;
                open.status.set(Status::Running { done, total, depth, seconds_left: (done > 2).then_some(left.round() as u64) });
            };
            let result = analyze_game(&mut game, depth, async |fen, depth| search(&fen, depth).await, progress).await;
            open.task.set(None);
            match result {
                Ok(()) => {
                    let seconds = started.elapsed().as_secs_f64().round();
                    open.game.set(game);
                    let seen = self.current() == Some(open);
                    open.status.set(Status::Done { info: format!("{} · profundidade {depth} · {seconds}s", engine_name()), seen });
                }
                Err(e) => open.status.set(Status::Stopped(format!("Falha na análise: {e}"))),
            }
        })));
    }
}

impl Open {
    pub fn opponent(&self) -> String {
        let raw = self.raw.read();
        self.me.fold_wb(&raw.black, &raw.white).username.clone()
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

    pub fn step(mut self, forward: bool) {
        let last = self.game.peek().plies.len();
        let at = *self.at.peek();
        let next = match (at, self.line.peek().as_ref()) {
            (At::Game(k), _) => At::Game(if forward { (k + 1).min(last) } else { k.saturating_sub(1) }),
            (At::Line(1), Some(l)) if !forward => At::Game(l.base),
            (At::Line(k), Some(l)) => At::Line(if forward { (k + 1).min(l.moves.len()) } else { k - 1 }),
            (At::Line(_), None) => At::Game(0),
        };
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
            "Home" => self.at.set(At::Game(0)),
            "End" => self.go_to_end(),
            "Escape" => {
                let (at, base) = (*self.at.peek(), self.line.peek().as_ref().map(|l| l.base));
                if let (At::Line(_), Some(base)) = (at, base) {
                    self.at.set(At::Game(base));
                }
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

// ---------- motor ----------

// shortcut: um motor para todas as partidas, que se revezam posição a posição; a fila com prioridade é a T030
static ENGINE: Mutex<Option<Engine>> = Mutex::const_new(None);

async fn search(fen: &str, depth: u32) -> io::Result<Search> {
    let mut slot = ENGINE.lock().await;
    if slot.is_none() {
        // na primeira vez, o portátil grava o motor no disco: fora da linha da tela, para não travar
        let path = tokio::task::spawn_blocking(engine_path).await.map_err(io::Error::other)??;
        *slot = Some(Engine::start(&path, threads(), 2, 64).await?);
    }
    let result = slot.as_mut().expect("motor iniciado").analyse(fen, depth).await;
    if result.is_err() {
        *slot = None; // o motor caiu: o próximo pedido abre outro
    }
    result
}

/// Deixa um núcleo livre para a tela
fn threads() -> usize {
    thread::available_parallelism().map_or(1, |n| (n.get() - 1).clamp(1, 8))
}

pub fn engine_name() -> String {
    let n = threads();
    format!("Stockfish 19, {n} thread{}", if n == 1 { "" } else { "s" })
}

// ---------- preferências ----------

thread_local! {
    /// `None` se a pasta de dados não puder ser usada: o app funciona, só não lembra das escolhas
    static STORE: LazyCell<Option<Store>> = const { LazyCell::new(|| {
        Store::open(&data_dir().join("dados.db")).map_err(|e| eprintln!("Dados não serão salvos: {e}")).ok()
    }) };
}

pub fn pref<T: DeserializeOwned>(name: &str) -> Option<T> {
    STORE.with(|s| s.as_ref()?.get(Shop::Prefs, name).ok()?)
}

pub fn set_pref(name: &str, value: &impl Serialize) {
    STORE.with(|s| {
        if let Some(Err(e)) = s.as_ref().map(|s| s.put(Shop::Prefs, name, value)) {
            eprintln!("Preferência {name} não foi salva: {e}");
        }
    });
}
