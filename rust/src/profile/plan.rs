//! Plano de 30 dias: três semanas nos focos que mais custaram partidas, uma de consolidação e dois dias de fechamento.
use serde::{Deserialize, Serialize};

use super::{digest::Theme, puzzles::Puzzle, report::Report};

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

pub fn build_plan(report: &Report, puzzles: &[Puzzle]) -> Vec<Week> {
    let mut main = focuses(report);
    main.truncate(3);
    let mut pool: Vec<&Puzzle> = puzzles.iter().collect();
    let mut n = 0;
    // o primeiro puzzle do tema, ou o primeiro que sobrar
    let mut day = |themes: &[Theme], tasks: Vec<String>| {
        let i = pool.iter().position(|p| themes.contains(&p.theme)).unwrap_or(0);
        let puzzle = (i < pool.len()).then(|| pool.remove(i).id.clone());
        n += 1;
        Day { n, tasks, puzzle }
    };
    let mut weeks: Vec<Week> = vec![];
    for (w, (f, why)) in main.iter().enumerate() {
        let mut days: Vec<Day> = (f.drills.iter().enumerate())
            .map(|(i, drill)| {
                let play = if i % 2 == 1 { "Jogue 1 partida" } else { "Jogue 2 partidas" };
                day(f.themes, vec![drill.to_string(), format!("{play} pensando só no hábito da semana.")])
            })
            .collect();
        days.push(day(
            f.themes,
            vec![
                "Revisão: refaça os puzzles que errou nesta semana.".into(),
                "Analise no app a sua pior partida da semana e anote uma lição.".into(),
            ],
        ));
        weeks.push(Week { title: format!("Semana {}: {}", w + 1, f.title), why: why.clone(), habit: f.habit.into(), days });
    }

    let mut days: Vec<Day> = (0..6)
        .map(|i| {
            let f = main[i % 3].0;
            let drill = f.drills[if i < 3 { 0 } else { 3 }];
            day(f.themes, vec![format!("{}: {drill}", f.title), "Jogue 2 partidas e analise a pior no app.".into()])
        })
        .collect();
    days.push(day(
        &[],
        vec!["Revisão: refaça todos os puzzles que ainda não acertou.".into(), "Releia as lições anotadas nas 4 semanas.".into()],
    ));
    weeks.push(Week {
        title: "Semana 4: juntar tudo".into(),
        why: "Alterna os três focos para fixar os hábitos em partida.".into(),
        habit: "Use os três hábitos das semanas anteriores em toda partida.".into(),
        days,
    });
    weeks.push(Week {
        title: "Fechamento: medir a evolução".into(),
        why: "Compara o seu jogo de agora com o do início do plano.".into(),
        habit: "Jogue como num torneio: sem pressa e sem distração.".into(),
        days: vec![
            day(&[], vec!["Jogue 3 partidas no seu ritmo principal aplicando os três hábitos.".into()]),
            day(&[], vec!["Rode a análise de perfil de novo e compare as causas de derrota com as de hoje.".into()]),
        ],
    });
    weeks
}
