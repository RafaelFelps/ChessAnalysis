//! Puzzles do Lichess: a tela Puzzles, em que o usuário escolhe tema e dificuldade, e as tarefas do plano de 30 dias,
//! que abrem dentro da análise de perfil. As duas só dividem o tabuleiro e a lista do que já foi resolvido.
use dioxus::prelude::*;
use shakmaty::{Chess, Move, Position};
use std::{collections::HashMap, rc::Rc, time::Duration};
use tokio::time::sleep;

use super::{
    Heading, Pill, Screen,
    board::{Arrow, Board, toggle_mark},
    components::{button::*, card::*, icons::*, progress::Progress},
    profile_state::ProfileState,
    state::{State, last_nick, last_site, pref, set_pref},
    time_class,
};
use crate::{
    game::{Ply, from_fen},
    sources::Account,
    training::{Item, LEVELS, Range, Rating, TOPICS, next, topic_name},
};

/// A opção "Meu rating", depois dos níveis de `LEVELS`
const BY_RATING: usize = LEVELS.len();

#[derive(Clone, Copy)]
pub struct TrainingState {
    topic: Signal<&'static str>,
    level: Signal<usize>,
    /// Do último jogador buscado
    rating: Signal<Option<Rating>>,
    /// O puzzle da tela Puzzles; sem ele, a tela mostra a escolha
    item: Signal<Option<&'static Item>>,
    /// A tarefa do plano em andamento
    pub drill: Signal<Option<Goal>>,
    drill_item: Signal<Option<&'static Item>>,
    /// Acertou de primeira ou não, pelo id do puzzle
    tried: Signal<HashMap<String, bool>>,
}

/// Uma tarefa do plano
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
    /// Define a dificuldade; sem ele, vale o nível mais fácil
    pub rating: Option<Rating>,
}

impl TrainingState {
    pub fn new() -> Self {
        Self {
            topic: Signal::new("mix"),
            level: Signal::new(pref("puzzleLevel").filter(|l| *l <= BY_RATING).unwrap_or(BY_RATING)),
            rating: Signal::new(pref("rating")),
            item: Signal::new(None),
            drill: Signal::new(None),
            drill_item: Signal::new(None),
            tried: Signal::new(pref("puzzles").unwrap_or_default()),
        }
    }

    /// Guarda o rating do jogador buscado: o do ritmo mais lento comum, que é o mais parecido com resolver puzzles
    pub fn remember(mut self, account: &Account) {
        let found = ["rapid", "blitz", "bullet", "classical"].into_iter().find_map(|speed| {
            let (_, text) = account.ratings.iter().find(|r| r.0 == speed)?;
            Some(Rating { site: account.site, speed: speed.into(), value: text.trim_end_matches('?').parse().ok()? })
        });
        if let Some(rating) = found {
            set_pref("rating", &rating);
            self.rating.set(Some(rating));
        }
    }

    fn next(mut self) {
        let range = match (*self.level.peek(), &*self.rating.peek()) {
            (BY_RATING, Some(r)) => Range::Near(r.on_lichess()),
            (level, _) => Range::Level(level % BY_RATING),
        };
        let current = (*self.item.peek()).map(|i| i.id);
        let item = next(*self.topic.peek(), range, &self.tried.peek(), current);
        self.item.set(item);
    }

    /// Volta para a escolha de tema e dificuldade
    pub fn leave(mut self) {
        self.item.set(None);
    }

    fn next_drill(mut self) {
        let Some(goal) = self.drill.peek().clone() else { return };
        let range = goal.rating.map_or(Range::Level(0), |r| Range::Near(r.on_lichess()));
        let current = (*self.drill_item.peek()).map(|i| i.id);
        let item = next(goal.topic, range, &self.tried.peek(), current);
        self.drill_item.set(item);
    }

    pub fn start(mut self, goal: Goal) {
        self.drill.set(Some(goal));
        self.next_drill();
    }

    fn mark(mut self, id: &str, first: bool) {
        self.tried.write().insert(id.into(), first);
        set_pref("puzzles", &*self.tried.peek());
    }
}

/// Como um puzzle terminou
#[derive(Clone, Copy, PartialEq)]
struct Finish {
    /// Acertou de primeira, sem dica
    first: bool,
    seen: bool,
}

fn rating_text(r: &Rating) -> String {
    format!("{} em {} no {}", r.value, time_class(&r.speed), r.site.name())
}

// ---------- tela Puzzles ----------

#[component]
pub fn Training() -> Element {
    let training = use_context::<TrainingState>();
    let Some(current) = (training.item)() else { return rsx! { Selection {} } };
    let level = match &*training.rating.read() {
        Some(r) if (training.level)() == BY_RATING => format!("perto do seu rating ({})", r.value),
        _ => LEVELS[(training.level)() % BY_RATING].0.to_lowercase(),
    };
    rsx! {
        // a chave só recria o componente dentro de uma lista: cada puzzle começa do zero
        for item in [current] {
            PuzzlePlay { key: "{item.id}", item, onnext: move |()| training.next(), onfinish: move |f: Finish| training.mark(item.id, f.first),
                div { class: "mb-4 flex items-start justify-between gap-3",
                    div {
                        h2 { class: "text-[22px] leading-tight font-bold", {topic_name((training.topic)())} }
                        p { class: "text-[13px] text-muted-foreground", "Dificuldade: {level}" }
                    }
                    Button { variant: ButtonVariant::Outline, size: ButtonSize::Sm, onclick: move |_| training.leave(), ArrowLeft {} "Trocar tema" }
                }
            }
        }
    }
}

#[component]
fn Selection() -> Element {
    let (training, state) = (use_context::<TrainingState>(), use_context::<State>());
    let TrainingState { mut topic, mut level, rating, tried, .. } = training;
    // quem já buscou o nick numa versão anterior ainda não tem o rating guardado
    let loading = use_resource(move || async move {
        let site = last_site();
        let nick = last_nick(site);
        if rating.peek().is_none()
            && !nick.is_empty()
            && let Ok(account) = Account::find(site, &nick).await
        {
            training.remember(&account);
        }
    });
    let by_rating = level() == BY_RATING;
    let missing = by_rating && rating.read().is_none();
    let solved = tried.read().values().filter(|ok| **ok).count();
    rsx! {
        div { class: "mx-auto max-w-[760px]",
            h1 { class: "mt-3 mb-2 text-[28px] leading-tight font-bold", "Puzzles" }
            p { class: "text-muted-foreground", "Escolha a dificuldade e o tema. Os puzzles são da base do Lichess e funcionam sem internet. Você já resolveu {solved} de primeira." }
            Heading { "Dificuldade" }
            div { class: "flex flex-wrap gap-2",
                Pill { active: by_rating, onclick: move |_| { level.set(BY_RATING); set_pref("puzzleLevel", &BY_RATING) }, "Meu rating" }
                for (i, (name, ..)) in LEVELS.iter().enumerate() {
                    Pill { key: "{name}", active: level() == i, onclick: move |_| { level.set(i); set_pref("puzzleLevel", &i) }, "{name}" }
                }
            }
            if by_rating {
                p { class: "mt-2 text-[13px] text-muted-foreground",
                    if let Some(r) = &*rating.read() {
                        "Você tem {rating_text(r)}. "
                        if r.on_lichess() != r.value { "Na escala do Lichess, isso equivale a cerca de {r.on_lichess()}. " }
                        "Os puzzles começam perto desse número."
                    } else if loading.read().is_none() {
                        "Buscando o seu rating…"
                    } else {
                        "Ainda não sei o seu rating. Busque o seu nick no Início ou escolha um nível. "
                        Button { variant: ButtonVariant::Link, size: ButtonSize::Sm, class: "h-auto px-0 text-[13px]", onclick: move |_| state.show(Screen::Search), "Ir para o Início" }
                    }
                }
            }
            Heading { "Tema" }
            div { class: "flex flex-wrap gap-2",
                for t in &TOPICS { Pill { key: "{t.key}", active: topic() == t.key, onclick: move |_| topic.set(t.key), "{t.name}" } }
            }
            Button { class: "mt-7 h-12 px-8 text-[15px] font-bold", disabled: missing, onclick: move |_| training.next(), "Começar" }
        }
    }
}

// ---------- tarefa do plano, dentro da análise de perfil ----------

#[component]
pub fn Drill() -> Element {
    let (training, profile) = (use_context::<TrainingState>(), use_context::<ProfileState>());
    let TrainingState { mut drill, drill_item, .. } = training;
    let goal = drill.read();
    let Some(g) = goal.as_ref() else { return rsx! {} };
    let (id, full) = (g.report.0.clone(), g.solved >= g.count);
    let back = move |_| {
        drill.set(None);
        profile.show_plan(&id);
    };
    let mut onfinish = move |item: &'static Item, f: Finish| {
        training.mark(item.id, f.first);
        if let Some(goal) = drill.write().as_mut().filter(|g| g.solved < g.count && !f.seen && (f.first || !g.strict)) {
            goal.solved += 1;
            profile.solve_drill(goal);
        }
    };
    rsx! {
        for item in drill_item() {
            PuzzlePlay { key: "{item.id}", item, onnext: move |()| training.next_drill(), onfinish: move |f| onfinish(item, f),
                div { class: "mb-4 rounded-lg bg-secondary p-3",
                    div { class: "flex items-center justify-between gap-3",
                        b { "Plano, dia {g.day}: {topic_name(g.topic).to_lowercase()}" }
                        b { class: "text-primary tabular-nums", "{g.solved} de {g.count}" }
                    }
                    Progress { class: "my-2 bg-background", value: f64::from(g.solved), max: f64::from(g.count) }
                    p { class: "mb-2 text-[13px] text-muted-foreground",
                        if full { "Tarefa concluída. Ela já está marcada no plano." }
                        else {
                            if g.strict { "Só conta quando você acerta de primeira, sem dica." } else { "Conta todo puzzle resolvido sem ver a solução." }
                            if let Some(r) = &g.rating { " A dificuldade segue o seu rating: {rating_text(r)}." }
                        }
                    }
                    Button { variant: if full { ButtonVariant::Default } else { ButtonVariant::Outline }, size: ButtonSize::Sm, onclick: back.clone(), ArrowLeft {} "Voltar ao plano" }
                }
            }
        }
    }
}

// ---------- o puzzle ----------

/// A posição inicial e a linha toda, já com nomes e posições
fn read_line(item: &Item) -> Option<(Chess, Vec<Ply>)> {
    let start = from_fen(item.fen)?;
    let mut line: Vec<Ply> = vec![];
    for uci in &item.moves {
        let before = line.last().map_or(&start, |p| &p.after);
        let m = uci.parse::<shakmaty::uci::UciMove>().ok()?.to_move(before).ok()?;
        line.push(Ply::new(before, m, line.len()));
    }
    Some((start, line))
}

/// `children`: o que aparece no alto do painel
#[component]
fn PuzzlePlay(item: &'static Item, onnext: EventHandler<()>, onfinish: EventHandler<Finish>, children: Element) -> Element {
    let state = use_context::<State>();
    let line = use_hook(|| Rc::new(read_line(item)));
    // lances já jogados na linha; o primeiro é do adversário
    let mut step = use_signal(|| 0usize);
    let mut mate = use_signal(|| None::<Ply>);
    let mut wrong = use_signal(|| None::<String>);
    let mut failed = use_signal(|| false);
    let mut seen = use_signal(|| false);
    let mut hint = use_signal(|| false);
    // quantos lances mostrar ao rever a linha
    let mut view = use_signal(|| None::<usize>);
    let mut marks = use_signal(Vec::<Arrow>::new);
    use_future(move || async move {
        sleep(Duration::from_millis(900)).await;
        step.set(1);
    });

    let Some((start, line)) = &*line else { return rsx! {} };
    let me = !start.turn();
    let total = line.len();
    let played: Vec<Ply> = line[..step()].iter().cloned().chain(mate()).collect();
    let done = step() >= total || mate.read().is_some();
    let shown = view().unwrap_or(played.len()).min(played.len());
    let last = shown.checked_sub(1).map(|i| &played[i]);
    let pos = last.map_or(start, |p| &p.after).clone();
    let mine = step() % 2 == 1 && !done && !seen() && shown == played.len();
    let expected = line.get(step()).filter(|_| mine).map(|p| (p.uci.clone(), p.from));

    let onmove = {
        let (pos, expected) = (pos.clone(), expected.clone());
        move |m: Move| {
            marks.write().clear();
            let ply = Ply::new(&pos, m, 0);
            let right = expected.as_ref().is_some_and(|e| e.0 == ply.uci);
            if !right && !ply.san.ends_with('#') {
                wrong.set(Some(ply.san));
                failed.set(true);
                return;
            }
            wrong.set(None);
            hint.set(false);
            if right {
                step += 1;
            } else {
                mate.set(Some(ply)); // qualquer mate também resolve
            }
            if !right || step() >= total {
                return onfinish.call(Finish { first: !failed(), seen: false });
            }
            spawn(async move {
                sleep(Duration::from_millis(500)).await;
                step += 1;
            });
        }
    };
    let solution = move |_| {
        seen.set(true);
        wrong.set(None);
        hint.set(false);
        view.set(None);
        onfinish.call(Finish { first: false, seen: true });
        spawn(async move {
            while step() < total {
                step += 1;
                sleep(Duration::from_millis(900)).await;
            }
        });
    };
    let count = played.len();
    let mut go = move |to: usize| view.set((to < count).then_some(to));
    let onkeydown = move |e: KeyboardEvent| {
        let to = match e.key() {
            Key::ArrowLeft => shown.saturating_sub(1),
            Key::ArrowRight => shown + 1,
            Key::ArrowUp => 0,
            Key::ArrowDown => count,
            _ => return,
        };
        e.prevent_default();
        go(to);
    };
    let side = me.fold_wb("brancas", "pretas");
    let first = played.first().map(|p| p.san.clone());
    let (border, text) = match (&*wrong.read(), first) {
        _ if seen() => ("border-l-muted-foreground", "Esta é a solução.".into()),
        _ if done && failed() => ("border-l-primary", "Resolvido, mas não de primeira.".into()),
        _ if done => ("border-l-primary", "Certo, de primeira!".into()),
        (Some(san), _) => ("border-l-destructive", format!("{san} não é o melhor. Tente de novo.")),
        _ if step() > 1 => ("border-l-primary", "Isso! Continue a sequência.".into()),
        (_, Some(san)) => ("border-l-transparent", format!("O adversário jogou {san}. Você joga de {side}: qual é o melhor lance?")),
        _ => ("border-l-transparent", "Veja o lance do adversário…".into()),
    };
    let move_class = |on: bool| if on { "bg-raised font-semibold shadow-[inset_0_-2px_0_var(--primary)]" } else { "" };
    rsx! {
            div {
                class: "grid grid-cols-[min(600px,max(320px,calc(100vh-190px)))_minmax(0,1fr)] items-start gap-6 outline-none! max-[900px]:grid-cols-1",
                // recebe o foco ao abrir, para as setas do teclado reverem os lances
                tabindex: "-1",
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                onkeydown,
                div {
                    div { class: "flex",
                        Board {
                            pos: pos.clone(),
                            flipped: me.is_black(),
                            last: last.map(|p| (p.from, p.to)),
                            animation: (state.animation)(),
                            marks: marks(),
                            hint: expected.as_ref().filter(|_| hint()).map(|e| e.1),
                            onmove: mine.then(|| EventHandler::new(onmove)),
                            onmark: move |m| toggle_mark(&mut marks.write(), m),
                        }
                    }
                    p { class: "mt-1.5 text-xs text-muted-foreground", "Arraste ou clique para jogar. Com o botão direito você desenha setas e círculos. As setas do teclado reveem os lances." }
                }
                Card { class: "gap-0 p-4",
                    {children}
                    div { class: "rounded-lg border-l-4 bg-secondary px-3 py-2.5 font-semibold {border}", role: "status", "{text}" }
                    div { class: "mt-3 flex flex-wrap items-center gap-2",
                        if done { Button { onclick: move |_| onnext.call(()), "Próximo" } }
                        else {
                            Button { variant: ButtonVariant::Outline, disabled: !mine || hint(), title: "Destaca a peça certa. O puzzle deixa de contar como acerto de primeira.", onclick: move |_| { hint.set(true); failed.set(true) }, "Dica" }
                            Button { variant: ButtonVariant::Outline, disabled: seen() || step() == 0, onclick: solution, "Mostrar solução" }
                            Button { variant: ButtonVariant::Ghost, onclick: move |_| onnext.call(()), "Pular" }
                        }
                        Button { class: "ml-auto px-0 text-[13px] font-normal text-muted-foreground", variant: ButtonVariant::Link, size: ButtonSize::Sm, href: "https://lichess.org/training/{item.id}", "ver no Lichess" ExternalLink {} }
                    }
                    if done { p { class: "mt-2 text-[13px] text-muted-foreground", "Dificuldade deste puzzle no Lichess: {item.rating}." } }
                    Heading { "Lances" }
                    div { class: "flex flex-wrap items-center gap-1 text-sm",
                        button { r#type: "button", class: "cursor-pointer rounded px-1.5 py-0.5 transition-colors hover:bg-foreground/10 {move_class(shown == 0)}", onclick: move |_| go(0), "Antes" }
                        for (i, p) in played.iter().enumerate() {
    span { class: "inline-flex items-center",
                            if p.color.is_white() || i == 0 { span { class: "ml-1 text-xs text-muted-foreground tabular-nums", "{p.move_number}{p.color.fold_wb(\".\", \"…\")}" } }
                            button { r#type: "button", class: "cursor-pointer rounded px-1.5 py-0.5 transition-colors hover:bg-foreground/10 {move_class(shown == i + 1)}", onclick: move |_| go(i + 1), "{p.san}" }
    }
                        }
                    }
                    p { class: "mt-1.5 text-[13px] text-muted-foreground",
                        if shown < count { "Você está revendo a linha. Clique no último lance para voltar a jogar." }
                        else { "Clique em \"Antes\" para ver a posição sem o primeiro lance, que é do adversário." }
                    }
                }
            }
        }
}
