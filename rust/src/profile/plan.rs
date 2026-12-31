//! Plano de 7 dias, com um foco só: o que mais custou partidas.
use serde::{Deserialize, Serialize};

use super::{
    digest::{Digest, Theme},
    puzzles::Puzzle,
    report::{Report, WON},
};
use crate::sources::{LossReason, Outcome};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Week {
    pub title: String,
    pub why: String,
    pub habit: String,
    pub days: Vec<Day>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Day {
    pub n: u32,
    pub tasks: Vec<String>,
    /// Id de um puzzle tirado dos próprios erros
    pub puzzle: Option<String>,
}

struct Focus {
    title: &'static str,
    weight: Weight,
    /// Erros que o foco ataca; também escolhem os puzzles da semana
    themes: &'static [Theme],
    drills: [&'static str; 6],
    habit: &'static str,
    /// O que comparar no fim do plano, e a frase quando melhorou
    measure: (&'static str, &'static str),
}

/// De onde sai a importância do foco
enum Weight {
    Themes,
    /// Derrotas no tempo
    Clock,
    /// Derrotas em que houve posição ganha
    Convert,
}

const FOCUSES: [Focus; 8] = [
    Focus {
        title: "Parar de entregar material",
        weight: Weight::Themes,
        themes: &[Theme::Hangs, Theme::BadSquare, Theme::BadCapture, Theme::AllowTactic, Theme::Pawn],
        drills: [
            "Resolva 15 problemas de \"peça indefesa\". Só vale acertar de primeira.",
            "Abra 2 derrotas recentes e anote, em cada lance seu, qual peça ficou sem defesa.",
            "Resolva 15 problemas de garfo e ataque duplo, sempre olhando também a defesa.",
            "Resolva 15 problemas de cravada e raio X.",
            "Reveja 3 capturas suas que perderam material (aba Erros repetidos) e conte atacantes e defensores.",
            "Resolva 20 problemas mistos sem limite de tempo, com meta de 85% de acerto.",
        ],
        habit: "Antes de cada lance, pergunte: o que ele pode capturar agora?",
        measure: ("Peças e peões entregues por partida", "Você entregou menos material"),
    },
    Focus {
        title: "Enxergar as suas chances",
        weight: Weight::Themes,
        themes: &[Theme::MissTactic, Theme::MissMate],
        drills: [
            "Resolva 20 problemas de ganho de material em 2 lances.",
            "Resolva 20 problemas de mate em 2.",
            "Reveja 3 chances perdidas (aba Erros repetidos) e escreva qual era o sinal na posição.",
            "Resolva 15 problemas de desvio e eliminação da defesa.",
            "Resolva 10 problemas de mate em 3, calculando tudo antes de mover.",
            "Faça 10 minutos de problemas cronometrados e anote os temas que errou.",
        ],
        habit: "A cada lance do adversário, liste xeques, capturas e ameaças a seu favor.",
        measure: ("Chances perdidas por partida", "Você perdeu menos chances"),
    },
    Focus {
        title: "Proteger o rei",
        weight: Weight::Themes,
        themes: &[Theme::AllowMate, Theme::King],
        drills: [
            "Resolva 20 problemas de mate em 1 e 2 e identifique o padrão de cada um.",
            "Reveja 3 partidas em que levou mate e ache o lance em que o rei ficou exposto.",
            "Estude os padrões de mate mais comuns: corredor, sufocado e beijo da dama.",
            "Resolva 15 problemas de defesa: achar o único lance que segura.",
            "Reveja 2 partidas e marque cada peão que você moveu na frente do rei.",
            "Resolva 15 problemas de ataque ao roque para reconhecer o perigo pelo outro lado.",
        ],
        habit: "Antes de mover um peão na frente do rei, procure outro lance útil.",
        measure: ("Erros com o rei por partida", "Você protegeu melhor o rei"),
    },
    Focus {
        title: "Controlar o relógio",
        weight: Weight::Clock,
        themes: &[],
        drills: [
            "Defina metas de relógio: no lance 10, ao menos 85% do tempo; no lance 20, ao menos 60%.",
            "Abra 2 derrotas no tempo e veja, na aba Lances, os 3 lances em que mais gastou.",
            "Treine finais simples com 1 minuto no relógio: dama e rei, torre e rei.",
            "Resolva 20 problemas fáceis com no máximo 20 segundos cada.",
            "Repasse os 8 primeiros lances das suas aberturas até jogá-los sem pensar.",
            "Jogue 2 partidas com incremento e termine as duas com tempo sobrando.",
        ],
        habit: "Gaste tempo só quando a posição mudar: troca, ataque ou ameaça direta.",
        measure: ("Derrotas no tempo", "Você perdeu menos no relógio"),
    },
    Focus {
        title: "Ganhar as partidas ganhas",
        weight: Weight::Convert,
        themes: &[],
        drills: [
            "Abra 2 partidas em que perdeu uma posição ganha e ache o lance da virada.",
            "Jogue contra o computador uma posição com peça a mais e vença 2 vezes.",
            "Estude quando trocar peças: em vantagem troque peças, não peões.",
            "Jogue contra o computador uma posição com 2 peões a mais e vença 2 vezes.",
            "Resolva 15 problemas de defesa: em vantagem, o que importa é evitar o contra-ataque.",
            "Reveja uma vitória sua e veja onde daria para ganhar de forma mais simples.",
        ],
        habit: "Com vantagem, primeiro elimine a ameaça do adversário, depois avance.",
        measure: ("Posições ganhas que viraram vitória", "Você converteu mais vantagens"),
    },
    Focus {
        title: "Sair bem da abertura",
        weight: Weight::Themes,
        themes: &[Theme::Opening],
        drills: [
            "Reveja as posições repetidas da aba Erros repetidos e decore o lance certo de cada uma.",
            "Escolha a sua abertura de brancas mais jogada e estude 8 lances da linha principal.",
            "Escolha a sua defesa mais jogada contra 1. e4 e estude 8 lances da linha principal.",
            "Escolha a sua defesa mais jogada contra 1. d4 e estude 8 lances da linha principal.",
            "Veja uma partida comentada de mestre em cada uma das suas aberturas.",
            "Jogue 3 partidas só com essas aberturas e confira onde saiu da linha.",
        ],
        habit: "Até o lance 10: centro, peças desenvolvidas e rei em segurança.",
        measure: ("Erros de abertura por partida", "Você errou menos na abertura"),
    },
    Focus {
        title: "Jogar melhor os finais",
        weight: Weight::Themes,
        themes: &[Theme::Endgame],
        drills: [
            "Estude rei e peão contra rei: oposição e regra do quadrado.",
            "Estude a posição de Lucena e vença 3 vezes contra o computador.",
            "Estude a posição de Philidor e empate 3 vezes contra o computador.",
            "Resolva 15 problemas de finais de peões.",
            "Reveja 2 finais que você perdeu e compare com o melhor lance do motor.",
            "Jogue contra o computador um final de torre com um peão a mais.",
        ],
        habit: "Assim que as damas saírem, coloque o rei em jogo.",
        measure: ("Erros de final por partida", "Você errou menos nos finais"),
    },
    Focus {
        title: "Escolher melhores planos",
        weight: Weight::Themes,
        themes: &[Theme::Plan],
        drills: [
            "Abra 2 partidas, pare no lance 15 e escreva qual é a pior peça de cada lado.",
            "Estude colunas abertas e casas fracas em uma partida comentada.",
            "Estude estruturas de peões: peão isolado e peões dobrados.",
            "Reveja 3 erros de plano (aba Erros repetidos) e explique por que o lance do motor é melhor.",
            "Assista ou leia uma partida comentada da sua abertura principal até o fim.",
            "Jogue uma partida lenta e anote o seu plano a cada 5 lances.",
        ],
        habit: "Sem tática na posição, melhore a sua pior peça.",
        measure: ("Erros de plano por partida", "Você escolheu planos melhores"),
    },
];

/// Todos os exercícios que um plano pode ter
#[cfg(test)]
pub fn drills() -> impl Iterator<Item = &'static str> {
    FOCUSES.iter().flat_map(|f| f.drills)
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Os focos e o motivo de cada um, pelo número de derrotas que explicam
fn focuses(r: &Report) -> Vec<(&'static Focus, String)> {
    let l = &r.loss_report;
    let mut list: Vec<(f64, &Focus, String)> = FOCUSES
        .iter()
        .map(|f| {
            let (weight, why) = match f.weight {
                Weight::Themes => {
                    let mine = || r.themes.iter().filter(|t| f.themes.contains(&t.theme));
                    let count: usize = mine().map(|t| t.count).sum();
                    let decisive: usize = mine().map(|t| t.decisive).sum();
                    let why = format!(
                        "{} em {} partidas, {}.",
                        plural(count, "erro grave", "erros graves"),
                        r.games,
                        plural(decisive, "decidiu uma derrota", "decidiram derrotas")
                    );
                    (decisive as f64 + count as f64 / 50.0, why)
                }
                Weight::Clock => (l.on_time as f64, format!("{} no tempo em {}.", plural(l.on_time, "derrota", "derrotas"), l.total)),
                // parte dessas derrotas já conta em outro foco
                Weight::Convert => {
                    (l.had_won as f64 * 0.6, format!("Em {} de {} derrotas você chegou a ter a posição ganha.", l.had_won, l.total))
                }
            };
            (weight, f, why)
        })
        .collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    list.into_iter().map(|(_, f, why)| (f, why)).collect()
}

/// `puzzles`: os que ainda não foram resolvidos
pub fn build_plan(report: &Report, puzzles: &[&Puzzle]) -> Week {
    let (focus, why) = focuses(report).swap_remove(0);
    let mut pool = puzzles.to_vec();
    let mut days: Vec<Day> = (1..)
        .zip(focus.drills)
        .map(|(n, drill)| {
            // o primeiro puzzle do tema, ou o primeiro que sobrar
            let i = pool.iter().position(|p| focus.themes.contains(&p.theme)).unwrap_or(0);
            let puzzle = (i < pool.len()).then(|| pool.remove(i).id.clone());
            let play = if n % 2 == 0 { "Jogue 1 partida" } else { "Jogue 2 partidas" };
            Day { n, tasks: vec![drill.into(), format!("{play} pensando só no hábito do plano.")], puzzle }
        })
        .collect();
    days.push(closing());
    Week { title: focus.title.into(), why, habit: focus.habit.into(), days }
}

pub const REDO: &str = "Refaça os puzzles dos seus erros que ainda não acertou.";
pub const AGAIN: &str = "Analise o perfil de novo: veja o que mudou e receba o próximo plano.";

fn closing() -> Day {
    Day { n: 7, tasks: vec![REDO.into(), AGAIN.into()], puzzle: None }
}

/// A primeira semana de um plano de 30 dias, guardado antes de o plano ter 7
pub(super) fn first_week(mut week: Week) -> Week {
    if let Some((_, title)) = week.title.split_once(": ") {
        week.title = title.into();
    }
    week.days.truncate(6);
    week.days.iter_mut().flat_map(|d| &mut d.tasks).for_each(|t| *t = t.replace("hábito da semana", "hábito do plano"));
    week.days.push(closing());
    week
}

/// Como medir o foco de um plano, pelo título: nome da medida, frase quando melhora e valor de uma lista de partidas
pub(super) fn measure(title: &str, games: &[&Digest]) -> Option<Measured> {
    let focus = FOCUSES.iter().find(|f| f.title == title)?;
    let all = games.len() as f64;
    let count = |test: &dyn Fn(&Digest) -> bool| games.iter().filter(|g| test(g)).count() as f64;
    let (label, better) = focus.measure;
    let (value, percent, lower) = match focus.weight {
        Weight::Themes => {
            let errors = games.iter().flat_map(|g| &g.errors).filter(|e| e.is_grave() && focus.themes.contains(&e.theme)).count();
            (errors as f64 / all, false, true)
        }
        Weight::Clock => (100.0 * count(&|g| g.reason == Some(LossReason::Time)) / all, true, true),
        Weight::Convert => {
            let ahead = count(&|g| g.peak_win >= WON);
            (100.0 * count(&|g| g.peak_win >= WON && g.outcome == Outcome::Win) / ahead, true, false)
        }
    };
    value.is_finite().then_some(Measured { label, better, value, percent, lower })
}

pub(super) struct Measured {
    pub label: &'static str,
    pub better: &'static str,
    pub value: f64,
    pub percent: bool,
    /// Menor é melhor
    pub lower: bool,
}
