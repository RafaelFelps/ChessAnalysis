//! Tela Puzzles: a base do Lichess, por tema. O plano de 30 dias manda para cá com uma meta.
use dioxus::prelude::*;
use shakmaty::{Chess, Move, Position};
use std::{collections::HashMap, time::Duration};
use tokio::time::sleep;

use super::{
    Heading, Pill, Screen,
    board::{Arrow, Board, toggle_mark},
    components::{button::*, card::*, icons::*, progress::Progress},
    profile_state::ProfileState,
    state::{State, pref, set_pref},
};
use crate::{
    game::{Ply, from_fen, play_uci},
    training::{Item, LEVELS, TOPICS, next, topic_name},
};

#[derive(Clone, Copy)]
pub struct TrainingState {
    topic: Signal<&'static str>,
    level: Signal<usize>,
    item: Signal<Option<&'static Item>>,
    /// Acertou de primeira ou não, pelo id do puzzle
    tried: Signal<HashMap<String, bool>>,
    goal: Signal<Option<Goal>>,
}

/// A tarefa do plano que trouxe o usuário para cá
#[derive(Clone, PartialEq)]
pub struct Goal {
    /// O relatório do plano e quando ele foi criado: uma análise nova troca o plano
    pub report: (String, i64),
    pub day: u32,
    /// Posição da tarefa e quantas o dia tem
    pub task: (usize, usize),
    pub topic: &'static str,
    pub strict: bool,
    pub solved: u32,
    pub count: u32,
}

impl TrainingState {
    pub fn new() -> Self {
        let state = Self {
            topic: Signal::new("mix"),
            level: Signal::new(pref("puzzleLevel").filter(|l| *l < LEVELS.len()).unwrap_or(0)),
            item: Signal::new(None),
            tried: Signal::new(pref("puzzles").unwrap_or_default()),
            goal: Signal::new(None),
        };
        state.next();
        state
    }

    fn next(mut self) {
        let current = (*self.item.peek()).map(|i| i.id);
        let item = next(*self.topic.peek(), *self.level.peek(), &self.tried.peek(), current);
        self.item.set(item);
    }

    fn choose(mut self, topic: &'static str) {
        self.topic.set(topic);
        self.next();
    }

    pub fn start(mut self, goal: Goal) {
        self.choose(goal.topic);
        self.goal.set(Some(goal));
    }

    /// `first`: acertou de primeira; `seen`: olhou a solução
    fn finish(mut self, profile: ProfileState, id: &str, first: bool, seen: bool) {
        self.tried.write().insert(id.into(), first);
        set_pref("puzzles", &*self.tried.peek());
        if let Some(goal) = self.goal.write().as_mut().filter(|g| g.solved < g.count && !seen && (first || !g.strict)) {
            goal.solved += 1;
            profile.solve_drill(goal);
        }
    }
}

#[component]
pub fn Training() -> Element {
    let training = use_context::<TrainingState>();
    // a chave só recria o componente dentro de uma lista: cada puzzle começa do zero
    rsx! { for item in (training.item)() { PuzzlePlay { key: "{item.id}", item } } }
}

#[component]
fn PuzzlePlay(item: &'static Item) -> Element {
    let (training, profile, state) = (use_context::<TrainingState>(), use_context::<ProfileState>(), use_context::<State>());
    let TrainingState { topic, mut level, mut goal, tried, .. } = training;
    // lances já jogados na linha; o primeiro é do adversário
    let mut step = use_signal(|| 0usize);
    let mut mate = use_signal(|| None::<Ply>);
    let mut wrong = use_signal(|| None::<String>);
    let mut failed = use_signal(|| false);
    let mut seen = use_signal(|| false);
    let mut marks = use_signal(Vec::<Arrow>::new);
    use_future(move || async move {
        sleep(Duration::from_millis(600)).await;
        step.set(1);
    });

    let Some((start, pos, last)) = replay(item, step()) else { return rsx! {} };
    let me = !start.turn();
    let total = item.moves.len();
    let done = step() >= total || mate.read().is_some();
    let (shown, last) = match &*mate.read() {
        Some(ply) => (ply.after.clone(), Some((ply.from, ply.to))),
        None => (pos.clone(), last),
    };
    let onmove = move |m: Move| {
        marks.write().clear();
        let ply = Ply::new(&pos, m, 0);
        let right = item.moves.get(step()) == Some(&ply.uci.as_str());
        if !right && !ply.san.ends_with('#') {
            wrong.set(Some(ply.san));
            failed.set(true);
            return;
        }
        wrong.set(None);
        if right {
            step += 1;
        } else {
            mate.set(Some(ply)); // qualquer mate também resolve
        }
        if !right || step() >= total {
            return training.finish(profile, item.id, !failed(), false);
        }
        spawn(async move {
            sleep(Duration::from_millis(500)).await;
            step += 1;
        });
    };
    let solution = move |_| {
        seen.set(true);
        wrong.set(None);
        training.finish(profile, item.id, false, true);
        spawn(async move {
            while step() < total {
                step += 1;
                sleep(Duration::from_millis(900)).await;
            }
        });
    };
    let side = me.fold_wb("brancas", "pretas");
    let (border, text) = match &*wrong.read() {
        _ if seen() => ("border-l-muted-foreground", "Esta é a solução.".into()),
        _ if done && failed() => ("border-l-primary", "Resolvido, mas não de primeira.".into()),
        _ if done => ("border-l-primary", "Certo, de primeira!".into()),
        Some(san) => ("border-l-destructive", format!("{san} não é o melhor. Tente de novo.")),
        None if step() > 1 => ("border-l-primary", "Isso! Continue a sequência.".into()),
        None => ("border-l-transparent", format!("Você joga de {side}. Qual é o melhor lance?")),
    };
    let solved = tried.read().values().filter(|ok| **ok).count();
    rsx! {
        div { class: "grid grid-cols-[min(600px,max(320px,calc(100vh-190px)))_minmax(0,1fr)] items-start gap-6 max-[900px]:grid-cols-1",
            div {
                div { class: "flex",
                    Board {
                        pos: shown,
                        flipped: me.is_black(),
                        last,
                        animation: (state.animation)(),
                        marks: marks(),
                        onmove: (step() % 2 == 1 && !done && !seen()).then(|| EventHandler::new(onmove)),
                        onmark: move |m| toggle_mark(&mut marks.write(), m),
                    }
                }
                p { class: "mt-1.5 text-xs text-muted-foreground", "Arraste ou clique para jogar. Com o botão direito você desenha setas e círculos." }
            }
            Card { class: "gap-0 p-4",
                if let Some(g) = goal() {
                    div { class: "mb-4 rounded-lg bg-secondary p-3",
                        div { class: "flex items-center justify-between gap-3",
                            b { "Plano, dia {g.day}: {topic_name(g.topic).to_lowercase()}" }
                            b { class: "text-primary tabular-nums", "{g.solved} de {g.count}" }
                        }
                        Progress { class: "my-2 bg-background", value: f64::from(g.solved), max: f64::from(g.count) }
                        p { class: "mb-2 text-[13px] text-muted-foreground",
                            if g.solved >= g.count { "Tarefa concluída. Ela já está marcada no plano." } else if g.strict { "Só conta quando você acerta de primeira." } else { "Conta todo puzzle resolvido sem ver a solução." }
                        }
                        Button {
                            variant: if g.solved >= g.count { ButtonVariant::Default } else { ButtonVariant::Outline },
                            size: ButtonSize::Sm,
                            onclick: move |_| {
                                goal.set(None);
                                profile.show_plan(&g.report.0);
                                state.show(Screen::Profile);
                            },
                            ArrowLeft {} "Voltar ao plano"
                        }
                    }
                } else {
                    h2 { class: "text-[22px] font-bold", "Puzzles" }
                    p { class: "mb-1 text-[13px] text-muted-foreground", "Da base do Lichess, por tema. Resolvidos de primeira: {solved}." }
                }
                div { class: "rounded-lg border-l-4 bg-secondary px-3 py-2.5 font-semibold {border}", role: "status", "{text}" }
                div { class: "mt-3 flex flex-wrap items-center gap-2",
                    if done { Button { onclick: move |_| training.next(), "Próximo" } }
                    else {
                        Button { variant: ButtonVariant::Outline, disabled: seen() || step() == 0, onclick: solution, "Mostrar solução" }
                        Button { variant: ButtonVariant::Ghost, onclick: move |_| training.next(), "Pular" }
                    }
                    Button { class: "ml-auto px-0 text-[13px] font-normal text-muted-foreground", variant: ButtonVariant::Link, size: ButtonSize::Sm, href: "https://lichess.org/training/{item.id}", "ver no Lichess" ExternalLink {} }
                }
                if done { p { class: "mt-2 text-[13px] text-muted-foreground", "Dificuldade deste puzzle no Lichess: {item.rating}." } }
                Heading { "Nível" }
                div { class: "flex flex-wrap gap-2",
                    for (i, (name, ..)) in LEVELS.iter().enumerate() {
                        Pill { key: "{name}", active: level() == i, onclick: move |_| { level.set(i); set_pref("puzzleLevel", &i); training.next() }, "{name}" }
                    }
                }
                // durante uma tarefa, o tema é o dela
                if goal.read().is_none() {
                    Heading { "Tema" }
                    div { class: "flex flex-wrap gap-2",
                        for t in &TOPICS { Pill { key: "{t.key}", active: topic() == t.key, onclick: move |_| training.choose(t.key), "{t.name}" } }
                    }
                }
            }
        }
    }
}

type Squares = (shakmaty::Square, shakmaty::Square);

/// A posição inicial, a posição depois de `step` lances da linha e as casas do último
fn replay(item: &Item, step: usize) -> Option<(Chess, Chess, Option<Squares>)> {
    let start = from_fen(item.fen)?;
    let mut pos = start.clone();
    let mut last = None;
    for uci in &item.moves[..step] {
        play_uci(&mut pos, uci)?;
        last = Arrow::from_uci(uci, "").map(|a| (a.from, a.to));
    }
    Some((start, pos, last))
}
