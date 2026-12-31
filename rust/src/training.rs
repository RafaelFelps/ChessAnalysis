//! Puzzles da base aberta do Lichess (CC0), sorteados por tema e nível em `ferramentas/puzzles.py`.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::LazyLock};

use crate::sources::Site;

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

/// O rating do jogador num site, para escolher a dificuldade
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rating {
    pub site: Site,
    pub speed: String,
    pub value: u32,
}

impl Rating {
    /// Na escala do Lichess, a dos puzzles.
    // shortcut: aproximação linear para o chess.com, onde o mesmo jogador tem número menor; ajustar se os puzzles saírem fáceis ou difíceis demais
    pub fn on_lichess(&self) -> u32 {
        match self.site {
            Site::Lichess => self.value,
            Site::ChessCom => self.value + 2300u32.saturating_sub(self.value) / 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Range {
    /// Posição em `LEVELS`
    Level(usize),
    /// Os mais próximos deste rating do Lichess
    Near(u32),
}

/// O próximo do tema e da dificuldade, depois de `current`: primeiro os inéditos, depois os errados e por fim qualquer um
pub fn next(topic: &str, range: Range, tried: &HashMap<String, bool>, current: Option<&str>) -> Option<&'static Item> {
    let tags = TOPICS.iter().find(|t| t.key == topic)?.tags;
    let in_range = |i: &Item| match range {
        Range::Level(l) => (LEVELS[l].1..LEVELS[l].2).contains(&i.rating),
        Range::Near(_) => true,
    };
    // de 100 em 100 pontos de distância, para não repetir sempre a mesma ordem
    let far = |i: &Item| if let Range::Near(r) = range { i.rating.abs_diff(r) / 100 } else { 0 };
    let fits = |i: &&Item| in_range(i) && (tags.is_empty() || i.tags.iter().any(|t| tags.contains(t)));
    let list: Vec<&Item> = ITEMS.iter().filter(fits).collect();
    let start = list.iter().position(|i| Some(i.id) == current).map_or(0, |i| i + 1);
    let mut order: Vec<&Item> = list[start..].iter().chain(&list[..start]).copied().collect();
    let class = |i: &Item| match tried.get(i.id) {
        _ if Some(i.id) == current => 3,
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    order.sort_by_key(|i| (class(i), far(i)));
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
        let first = next("fork", Range::Level(0), &tried, None).unwrap();
        let second = next("fork", Range::Level(0), &tried, Some(first.id)).unwrap();
        assert_ne!(first, second);
        while let Some(i) = next("fork", Range::Level(0), &tried, None).filter(|i| !tried.contains_key(i.id)) {
            tried.insert(i.id.into(), i != second);
        }
        assert_eq!(next("fork", Range::Level(0), &tried, Some(first.id)), Some(second));
    }

    #[test]
    fn pelo_rating_vem_os_mais_proximos() {
        let rating = |site, value| Rating { site, speed: "rapid".into(), value }.on_lichess();
        assert_eq!((rating(Site::Lichess, 1500), rating(Site::ChessCom, 900), rating(Site::ChessCom, 2500)), (1500, 1250, 2500));
        let mut tried = HashMap::new();
        for _ in 0..30 {
            let i = next("hanging", Range::Near(1250), &tried, None).unwrap();
            assert!(i.rating.abs_diff(1250) < 100);
            tried.insert(i.id.into(), true);
        }
    }
}
