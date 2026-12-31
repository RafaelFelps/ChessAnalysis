//! Variantes criadas pelo usuário. Formam uma árvore: cada uma sai de uma posição da partida ou de outra variante.
use shakmaty::{Chess, Move};

use crate::{
    analysis::Eval,
    game::{Game, Ply},
};

pub type LineId = usize;

/// Uma posição, contando os lances já feitos: na partida ou numa variante
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum At {
    Game(usize),
    Line(LineId, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: LineId,
    /// A posição de onde ela sai
    pub origin: At,
    pub moves: Vec<Ply>,
    /// Uma por posição (lances + 1); a primeira só é preenchida se `origin` não tiver avaliação
    evals: Vec<Option<Eval>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    list: Vec<Line>,
    last_id: LineId,
}

/// O que falta avaliar
#[derive(Debug, PartialEq)]
pub enum Pending {
    Position(At, Chess),
    Move { at: At, ply: Box<Ply>, previous: Option<Box<Ply>>, before: Eval, after: Eval },
}

impl Lines {
    pub fn get(&self, id: LineId) -> Option<&Line> {
        self.list.iter().find(|l| l.id == id)
    }

    fn get_mut(&mut self, id: LineId) -> Option<&mut Line> {
        self.list.iter_mut().find(|l| l.id == id)
    }

    /// As variantes que saem de uma posição
    pub fn from(&self, origin: At) -> impl Iterator<Item = &Line> {
        self.list.iter().filter(move |l| l.origin == origin)
    }

    /// Os lances da partida ou da variante onde `at` está
    fn moves<'a>(&'a self, game: &'a Game, at: At) -> (&'a [Ply], usize) {
        match at {
            At::Game(k) => (&game.plies, k),
            At::Line(id, k) => (self.get(id).map_or(&[], |l| &l.moves), k),
        }
    }

    /// O lance que levou a `at`; nenhum na posição inicial da partida
    pub fn ply<'a>(&'a self, game: &'a Game, at: At) -> Option<&'a Ply> {
        match at {
            At::Line(id, 0) => self.ply(game, self.get(id)?.origin),
            _ => {
                let (moves, k) = self.moves(game, at);
                moves.get(k.checked_sub(1)?)
            }
        }
    }

    pub fn position<'a>(&'a self, game: &'a Game, at: At) -> &'a Chess {
        self.ply(game, at).map_or(&game.start, |p| &p.after)
    }

    pub fn eval<'a>(&'a self, game: &'a Game, at: At) -> Option<&'a Eval> {
        match at {
            At::Game(k) => game.evals.get(k),
            At::Line(id, k) => {
                let line = self.get(id)?;
                line.evals.get(k)?.as_ref().or_else(|| if k == 0 { self.eval(game, line.origin) } else { None })
            }
        }
    }

    /// O lance da partida de onde a variante, ou a que a contém, sai
    pub fn root(&self, at: At) -> usize {
        match at {
            At::Game(k) => k,
            At::Line(id, _) => self.get(id).map_or(0, |l| self.root(l.origin)),
        }
    }

    pub fn step(&self, game: &Game, at: At, forward: bool) -> At {
        let (moves, k) = self.moves(game, at);
        let k = if forward { (k + 1).min(moves.len()) } else { k.saturating_sub(1) };
        match at {
            At::Game(_) => At::Game(k),
            // antes do primeiro lance da variante está a posição de onde ela sai
            At::Line(id, _) if k == 0 => self.get(id).map_or(At::Game(0), |l| l.origin),
            At::Line(id, _) => At::Line(id, k),
        }
    }

    /// Joga um lance a partir de `at` e diz onde ele fica. O lance que já existe ali só avança;
    /// no fim de uma variante, ela continua; em outro ponto, nasce uma variante.
    pub fn play(&mut self, game: &Game, at: At, m: Move) -> At {
        let before = self.position(game, at).clone();
        let index = self.root(at) + self.depth(at);
        let ply = Ply::new(&before, m, index);
        let (moves, k) = self.moves(game, at);
        if moves.get(k).is_some_and(|next| next.uci == ply.uci) {
            return self.step(game, at, true);
        }
        if let Some(line) = self.from(at).find(|l| l.moves[0].uci == ply.uci) {
            return At::Line(line.id, 1);
        }
        if let At::Line(id, k) = at
            && k == moves.len()
            && let Some(line) = self.get_mut(id)
        {
            line.moves.push(ply);
            line.evals.push(None);
            return At::Line(id, k + 1);
        }
        self.last_id += 1;
        self.list.push(Line { id: self.last_id, origin: at, moves: vec![ply], evals: vec![None, None] });
        At::Line(self.last_id, 1)
    }

    /// Lances jogados fora da partida até `at`
    fn depth(&self, at: At) -> usize {
        match at {
            At::Game(_) => 0,
            At::Line(id, k) => k + self.get(id).map_or(0, |l| self.depth(l.origin)),
        }
    }

    /// Apaga os lances da variante a partir do lance `from` (0 apaga ela toda) e as variantes que saem deles.
    /// Devolve para onde ir se `at` estava em algum deles.
    pub fn delete(&mut self, id: LineId, from: usize, at: At) -> At {
        let Some(line) = self.get_mut(id) else { return at };
        let left = if from == 0 { line.origin } else { At::Line(id, from) };
        line.moves.truncate(from);
        line.evals.truncate(from + 1);
        // quem nasceu depois sai de quem nasceu antes: uma passada basta
        let mut doomed = vec![];
        self.list.retain(|l| {
            let dies =
                l.moves.is_empty() || matches!(l.origin, At::Line(parent, k) if doomed.contains(&parent) || (parent == id && k > from));
            if dies {
                doomed.push(l.id);
            }
            !dies
        });
        match at {
            At::Line(current, k) if doomed.contains(&current) || (current == id && k > from) => left,
            _ => at,
        }
    }

    /// Para uma nova análise: as variantes ficam, sem as avaliações
    pub fn forget_evals(&mut self) {
        for line in &mut self.list {
            line.evals.fill(None);
            line.moves.iter_mut().for_each(|p| p.judged = None);
        }
    }

    /// O próximo trabalho do motor: primeiro a variante na tela, depois as outras
    pub fn pending(&self, game: &Game, at: At) -> Option<Pending> {
        let current = if let At::Line(id, _) = at { self.get(id) } else { None };
        current.into_iter().chain(&self.list).find_map(|line| {
            (0..=line.moves.len()).find_map(|k| {
                let at = At::Line(line.id, k);
                let Some(after) = self.eval(game, at) else {
                    return Some(Pending::Position(at, self.position(game, at).clone()));
                };
                let ply = line.moves.get(k.checked_sub(1)?).filter(|p| p.judged.is_none())?;
                let previous = At::Line(line.id, k - 1);
                Some(Pending::Move {
                    at,
                    ply: Box::new(ply.clone()),
                    previous: self.ply(game, previous).cloned().map(Box::new),
                    before: self.eval(game, previous)?.clone(),
                    after: after.clone(),
                })
            })
        })
    }

    /// Guarda a avaliação de uma posição. Se a variante foi apagada nesse meio tempo, nada acontece.
    pub fn set_eval(&mut self, at: At, eval: Eval) {
        if let At::Line(id, k) = at
            && let Some(slot) = self.get_mut(id).and_then(|l| l.evals.get_mut(k))
        {
            *slot = Some(eval);
        }
    }

    pub fn set_ply(&mut self, at: At, ply: Ply) {
        if let At::Line(id, k @ 1..) = at
            && let Some(slot) = self.get_mut(id).and_then(|l| l.moves.get_mut(k - 1))
        {
            *slot = ply;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::parse_game;
    use shakmaty::uci::UciMove;

    fn play(lines: &mut Lines, game: &Game, at: At, uci: &str) -> At {
        let m = uci.parse::<UciMove>().unwrap().to_move(lines.position(game, at)).unwrap();
        lines.play(game, at, m)
    }

    #[test]
    fn cria_ramifica_navega_e_apaga() {
        let game = parse_game("1. e4 e5 2. Nf3 Nc6 *").unwrap();
        let mut lines = Lines::default();
        assert_eq!(play(&mut lines, &game, At::Game(1), "e7e5"), At::Game(2)); // o lance da partida só avança
        let c5 = play(&mut lines, &game, At::Game(1), "c7c5");
        let nf3 = play(&mut lines, &game, c5, "g1f3");
        assert_eq!((c5, nf3), (At::Line(1, 1), At::Line(1, 2)));
        let nc3 = play(&mut lines, &game, c5, "b1c3"); // subvariante no lugar de Nf3
        assert_eq!(nc3, At::Line(2, 1));
        assert_eq!(play(&mut lines, &game, At::Game(1), "c7c5"), c5); // já existe: entra nela
        assert_eq!(play(&mut lines, &game, At::Game(4), "f1b5"), At::Line(3, 1)); // depois do fim da partida

        assert_eq!((lines.ply(&game, nc3).unwrap().index, lines.root(nc3)), (2, 1));
        assert_eq!(lines.ply(&game, At::Line(2, 0)).unwrap().san, "c5");
        assert_eq!(lines.step(&game, nc3, true), nc3);
        assert_eq!(lines.step(&game, nc3, false), c5);
        assert_eq!(lines.step(&game, c5, false), At::Game(1));

        assert_eq!(lines.delete(1, 0, nc3), At::Game(1)); // leva a subvariante junto
        assert_eq!(lines.list.len(), 1);
        assert_eq!(lines.delete(3, 0, At::Game(2)), At::Game(2));
    }

    #[test]
    fn apaga_de_um_lance_em_diante() {
        let game = parse_game("1. e4 e5 *").unwrap();
        let mut lines = Lines::default();
        let mut at = At::Game(1);
        for uci in ["c7c5", "g1f3", "d7d6", "d2d4"] {
            at = play(&mut lines, &game, at, uci);
        }
        let instead_of_nf3 = play(&mut lines, &game, At::Line(1, 1), "b1c3");
        let instead_of_d6 = play(&mut lines, &game, At::Line(1, 2), "b8c6");

        // apagar Nf3 leva d6, d4 e a variante que trocava d6; a que trocava o próprio Nf3 fica
        assert_eq!(lines.delete(1, 1, at), At::Line(1, 1));
        assert_eq!(lines.get(1).unwrap().moves.len(), 1);
        assert!(lines.ply(&game, instead_of_nf3).is_some() && lines.ply(&game, instead_of_d6).is_none());
        assert_eq!(lines.delete(1, 1, instead_of_nf3), instead_of_nf3);
        assert_eq!(play(&mut lines, &game, At::Line(1, 1), "g1f3"), At::Line(1, 2)); // a variante continua de onde parou
    }

    #[test]
    fn avalia_so_o_que_falta() {
        let mut game = parse_game("1. e4 e5 *").unwrap();
        let mut lines = Lines::default();
        let first = play(&mut lines, &game, At::Game(1), "c7c5");
        let second = play(&mut lines, &game, At::Game(1), "e7e6");
        let position = |p: Option<Pending>| if let Some(Pending::Position(at, _)) = p { Some(at) } else { None };
        assert_eq!(position(lines.pending(&game, At::Game(0))), Some(At::Line(1, 0))); // a partida ainda não foi avaliada
        game.evals = vec![Eval::default(); 3];
        assert_eq!(position(lines.pending(&game, At::Game(0))), Some(first));
        assert_eq!(position(lines.pending(&game, second)), Some(second)); // a da tela vem antes

        lines.set_eval(first, Eval::default());
        let Some(Pending::Move { at, ply, previous, .. }) = lines.pending(&game, first) else { panic!("faltava classificar") };
        assert_eq!((at, ply.san.as_str(), previous.unwrap().san.as_str()), (first, "c5", "e4"));
        lines.delete(1, 0, first);
        lines.set_eval(first, Eval::default()); // resposta que chegou tarde
        assert_eq!(position(lines.pending(&game, first)), Some(second));
    }
}
