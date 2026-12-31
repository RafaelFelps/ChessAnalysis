//! Puzzles da base aberta do Lichess (CC0), sorteados por tema e nível em `ferramentas/puzzles.py`.
use std::{collections::HashMap, sync::LazyLock};

#[derive(Debug, PartialEq)]
pub struct Item {
    pub id: &'static str,
    /// Antes do lance do adversário, que é o primeiro de `moves`
    pub fen: &'static str,
    /// Em UCI: o do adversário, a resposta certa, a réplica dele e assim por diante
    pub moves: Vec<&'static str>,
    pub rating: u32,
    tags: Vec<&'static str>,
}

/// Um assunto de treino: chave, nome e os temas do Lichess que servem (vazio: todos)
pub struct Topic {
    pub key: &'static str,
    pub name: &'static str,
    tags: &'static [&'static str],
}

const fn topic(key: &'static str, name: &'static str, tags: &'static [&'static str]) -> Topic {
    Topic { key, name, tags }
}

pub const TOPICS: [Topic; 18] = [
    topic("mix", "Misturados", &[]),
    topic("hanging", "Peça indefesa", &["hangingPiece"]),
    topic("fork", "Garfo e ataque duplo", &["fork"]),
    topic("pin", "Cravada e raio X", &["pin", "skewer"]),
    topic("discovered", "Ataque descoberto", &["discoveredAttack"]),
    topic("deflection", "Desvio e eliminação da defesa", &["deflection", "capturingDefender"]),
    topic("trapped", "Peça presa", &["trappedPiece"]),
    topic("material", "Ganho de material em 2 lances", &["short"]),
    topic("easy", "Resposta em um lance", &["oneMove"]),
    topic("mate12", "Mate em 1 e 2", &["mateIn1", "mateIn2"]),
    topic("mate2", "Mate em 2", &["mateIn2"]),
    topic("mate3", "Mate em 3", &["mateIn3"]),
    topic("corridor", "Mate do corredor", &["backRankMate"]),
    topic("smothered", "Mate sufocado", &["smotheredMate"]),
    topic("castle", "Ataque ao roque", &["kingsideAttack", "queensideAttack"]),
    topic("defence", "Defesa", &["defensiveMove"]),
    topic("pawns", "Finais de peões", &["pawnEndgame"]),
    topic("rooks", "Finais de torre", &["rookEndgame"]),
];

/// Nome e faixa de rating do Lichess
pub const LEVELS: [(&str, u32, u32); 3] = [("Fácil", 0, 1200), ("Médio", 1200, 1600), ("Difícil", 1600, u32::MAX)];

static ITEMS: LazyLock<Vec<Item>> = LazyLock::new(|| include_str!("../assets/puzzles.csv").lines().filter_map(parse).collect());

fn parse(line: &'static str) -> Option<Item> {
    let mut fields = line.split(';');
    Some(Item {
        id: fields.next()?,
        fen: fields.next()?,
        moves: fields.next()?.split(' ').collect(),
        rating: fields.next()?.parse().ok()?,
        tags: fields.next()?.split(' ').collect(),
    })
}

pub fn topic_name(key: &str) -> &'static str {
    TOPICS.iter().find(|t| t.key == key).map_or("", |t| t.name)
}

/// O próximo do tema e do nível, depois de `current`: primeiro os inéditos, depois os errados e por fim qualquer um
pub fn next(topic: &str, level: usize, tried: &HashMap<String, bool>, current: Option<&str>) -> Option<&'static Item> {
    let tags = TOPICS.iter().find(|t| t.key == topic)?.tags;
    let (_, low, high) = LEVELS[level];
    let fits = |i: &&Item| (low..high).contains(&i.rating) && (tags.is_empty() || i.tags.iter().any(|t| tags.contains(t)));
    let list: Vec<&Item> = ITEMS.iter().filter(fits).collect();
    let start = list.iter().position(|i| Some(i.id) == current).map_or(0, |i| i + 1);
    let mut order: Vec<&Item> = list[start..].iter().chain(&list[..start]).copied().collect();
    order.sort_by_key(|i| match tried.get(i.id) {
        _ if Some(i.id) == current => 3,
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    });
    order.first().copied()
}

/// O que uma tarefa do plano de 30 dias pede para resolver aqui
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drill {
    pub topic: &'static str,
    pub count: u32,
    /// Só conta o acerto de primeira
    pub strict: bool,
}

/// Lê a tarefa pelo texto, para valer também nos planos já guardados
pub fn drill(task: &str) -> Option<Drill> {
    const SUBJECTS: [(&str, &str); 13] = [
        ("peça indefesa", "hanging"),
        ("garfo", "fork"),
        ("cravada", "pin"),
        ("mistos", "mix"),
        ("ganho de material", "material"),
        ("desvio", "deflection"),
        ("mate em 1 e 2", "mate12"),
        ("mate em 2", "mate2"),
        ("mate em 3", "mate3"),
        ("ataque ao roque", "castle"),
        ("problemas de defesa", "defence"),
        ("problemas fáceis", "easy"),
        ("finais de peões", "pawns"),
    ];
    let (_, order) = task.split_once("Resolva ")?;
    let count = order.split(' ').next()?.parse().ok()?;
    let (_, topic) = SUBJECTS.into_iter().find(|(text, _)| order.contains(text))?;
    Some(Drill { topic, count, strict: order.contains("acertar de primeira") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{from_fen, play_uci},
        profile::drills,
    };

    #[test]
    fn todos_os_puzzles_sao_jogaveis_e_cada_tema_tem_bastante() {
        assert_eq!(ITEMS.len(), include_str!("../assets/puzzles.csv").lines().count());
        for i in ITEMS.iter() {
            let mut pos = from_fen(i.fen).expect(i.id);
            assert!(i.moves.len() >= 2 && i.moves.len().is_multiple_of(2), "{}", i.id);
            assert!(i.moves.iter().all(|m| play_uci(&mut pos, m).is_some()), "{}", i.id);
        }
        for t in &TOPICS {
            for (_, low, high) in LEVELS {
                let n = ITEMS
                    .iter()
                    .filter(|i| (low..high).contains(&i.rating) && (t.tags.is_empty() || i.tags.iter().any(|x| t.tags.contains(x))))
                    .count();
                assert!(n >= 100, "{}: {n}", t.key);
            }
        }
    }

    #[test]
    fn toda_tarefa_de_resolver_do_plano_tem_puzzles() {
        let tasks: Vec<&str> = drills().filter(|d| d.starts_with("Resolva")).collect();
        assert!(tasks.len() > 10);
        assert!(tasks.iter().all(|t| drill(t).is_some()), "{:?}", tasks.iter().find(|t| drill(t).is_none()));
        assert_eq!(drill(tasks[0]), Some(Drill { topic: "hanging", count: 15, strict: true }));
        assert_eq!(drill("Proteger o rei: Resolva 20 problemas de mate em 1 e 2 e identifique.").unwrap().topic, "mate12");
        assert_eq!(drill("Jogue 2 partidas."), None);
    }

    #[test]
    fn proximo_prefere_os_ineditos_e_nao_repete_o_atual() {
        let mut tried = HashMap::new();
        let first = next("fork", 0, &tried, None).unwrap();
        let second = next("fork", 0, &tried, Some(first.id)).unwrap();
        assert_ne!(first, second);
        while let Some(i) = next("fork", 0, &tried, None).filter(|i| !tried.contains_key(i.id)) {
            tried.insert(i.id.into(), i != second);
        }
        assert_eq!(next("fork", 0, &tried, Some(first.id)), Some(second));
    }
}
