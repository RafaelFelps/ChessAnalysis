//! Resumo em linguagem natural: pontos fortes, pontos fracos e onde melhorar.
use shakmaty::{Color, Role};

use crate::{
    analysis::{Class, fixed, persp, round},
    game::{Game, Judged, Phase, Ply},
    sources::Outcome,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub title: &'static str,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Insights {
    pub headline: &'static str,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub tips: Vec<Tip>,
    /// Índices dos lances
    pub key_moments: Vec<usize>,
    pub turning_point: Option<usize>,
    pub termination: String,
}

pub const fn piece_name(role: Role) -> &'static str {
    match role {
        Role::Pawn => "peão",
        Role::Knight => "cavalo",
        Role::Bishop => "bispo",
        Role::Rook => "torre",
        Role::Queen => "dama",
        Role::King => "rei",
    }
}

/// "a dama", "o cavalo"
pub fn with_article(role: Role) -> String {
    format!("{} {}", if matches!(role, Role::Queen | Role::Rook) { "a" } else { "o" }, piece_name(role))
}

fn fmt_time(s: f64) -> String {
    if s >= 60.0 { format!("{}min{:02}s", (s / 60.0).floor(), round(s % 60.0)) } else { format!("{}s", fixed(s, 1)) }
}

const fn phase_in(p: Phase) -> &'static str {
    match p {
        Phase::Opening => "na abertura",
        Phase::Middlegame => "no meio-jogo",
        Phase::Endgame => "no final",
    }
}

const fn phase_your(p: Phase) -> &'static str {
    match p {
        Phase::Opening => "Sua abertura",
        Phase::Middlegame => "Seu meio-jogo",
        Phase::Endgame => "Seu final",
    }
}

type Move<'a> = (&'a Ply, &'a Judged);

fn join<'a>(moves: impl IntoIterator<Item = &'a Move<'a>>, sep: &str, text: impl Fn(&Move) -> String) -> String {
    moves.into_iter().map(text).collect::<Vec<_>>().join(sep)
}

fn label((p, _): &Move) -> String {
    p.label()
}

fn mean(v: impl Iterator<Item = f64>) -> Option<f64> {
    let v: Vec<f64> = v.collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

/// `None` se a partida ainda não foi analisada.
pub fn build_insights(game: &Game, color: Color, outcome: Outcome) -> Option<Insights> {
    let summary = game.summary.as_ref()?.get(color);
    let moves: Vec<Move> = game.plies.iter().filter(|p| p.color == color).filter_map(|p| Some((p, p.judged.as_ref()?))).collect();
    let of = |cls: Class| moves.iter().copied().filter(|(_, j)| j.cls == cls).collect::<Vec<_>>();
    let (mut strengths, mut weaknesses, mut tips) = (vec![], vec![], vec![]);
    let mut tip = |title, text: &str| tips.push(Tip { title, text: text.into() });
    let best_san = |j: &Judged| j.best_san.clone().unwrap_or_default();

    let acc = summary.accuracy.unwrap_or(0.0);
    let headline = if acc >= 90.0 && outcome == Outcome::Loss {
        "Você jogou em alto nível, mas poucos detalhes decidiram a partida."
    } else if acc >= 90.0 {
        "Partida de altíssimo nível — você jogou muito próximo do motor."
    } else if acc >= 80.0 {
        "Partida sólida, com poucos deslizes relevantes."
    } else if acc >= 70.0 {
        "Partida razoável, mas alguns momentos-chave custaram caro."
    } else if acc >= 55.0 {
        "Partida irregular: os erros pesaram no resultado."
    } else {
        "Partida difícil — há bastante espaço para evoluir aqui."
    };

    // ----- lances bons -----
    let brilliant = of(Class::Brilliant);
    let great = of(Class::Great);
    if !brilliant.is_empty() {
        let n = if brilliant.len() > 1 { format!("{} lances brilhantes", brilliant.len()) } else { "um lance brilhante".into() };
        strengths.push(format!("Encontrou {n} ({}) — sacrifício correto que o motor aprova.", join(&brilliant, ", ", label)));
    }
    if !great.is_empty() {
        let n = if great.len() > 1 { format!("{} lances únicos", great.len()) } else { "o único lance bom".into() };
        strengths.push(format!("Achou {n} em posição crítica: {}.", join(&great, ", ", label)));
    }

    // ----- fases -----
    let mut phases: Vec<_> = summary.phases.iter().filter(|p| p.moves >= 4).filter_map(|p| Some((p.phase, p.accuracy?))).collect();
    phases.sort_by(|a, b| b.1.total_cmp(&a.1));
    if let [(best, best_acc), .., (worst, worst_acc)] = phases[..] {
        if best_acc >= 80.0 {
            strengths.push(format!("{} foi o ponto alto ({}% de precisão).", phase_your(best), fixed(best_acc, 0)));
        }
        if best_acc - worst_acc >= 8.0 {
            weaknesses.push(format!(
                "A precisão caiu {}: {}% contra {}% {}.",
                phase_in(worst),
                fixed(worst_acc, 0),
                fixed(best_acc, 0),
                phase_in(best)
            ));
            match worst {
                Phase::Opening => tip(
                    "Abertura",
                    &format!(
                        "Revise a teoria de {}: compare seus primeiros lances com o melhor lance indicado e foque nos princípios (desenvolver peças, controlar o centro, rocar cedo).",
                        if game.opening.is_empty() { "sua abertura" } else { &game.opening }
                    ),
                ),
                Phase::Middlegame => tip(
                    "Meio-jogo",
                    "No meio-jogo, antes de cada lance pergunte: qual é a ameaça do adversário? Qual é meu plano? Exercícios de tática diários ajudam a enxergar mais rápido essas oportunidades.",
                ),
                Phase::Endgame => tip(
                    "Finais",
                    "Estude finais fundamentais (rei e peão, finais de torre, oposição). Nos finais, ative o rei e calcule com calma — cada tempo conta.",
                ),
            }
        }
    }

    // ----- erros graves -----
    let blunders = of(Class::Blunder);
    let mistakes = of(Class::Mistake);
    let misses = of(Class::Miss);
    let grave = || blunders.iter().chain(&mistakes);
    let hung: Vec<Move> = grave().copied().filter(|(_, j)| j.hung_piece.is_some()).collect();
    let allowed_mate: Vec<Move> = grave().copied().filter(|(_, j)| j.allowed_mate.is_some()).collect();

    if !hung.is_empty() {
        let list = join(&hung, "; ", |m| {
            let piece = m.1.hung_piece.map(with_article).unwrap_or_default();
            format!("{} (permitiu {}, perdendo {piece})", label(m), m.1.refutation.as_deref().unwrap_or_default())
        });
        weaknesses.push(format!("Deixou material desprotegido: {list}."));
        tip(
            "Checagem de segurança",
            "Antes de soltar a peça, faça a checagem \"xeques, capturas e ameaças\" — do ponto de vista do adversário. A maioria das capivaradas some com esse hábito de 5 segundos.",
        );
    }
    if !allowed_mate.is_empty() {
        weaknesses.push(format!("Permitiu mate forçado em {}.", join(&allowed_mate, ", ", label)));
        tip(
            "Segurança do rei",
            "Observe as casas ao redor do seu rei e as diagonais/colunas abertas apontando para ele. Lances de peão na frente do rei roque costumam criar fraquezas permanentes.",
        );
    }
    let other: Vec<Move> = blunders.iter().copied().filter(|(_, j)| j.hung_piece.is_none() && j.allowed_mate.is_none()).collect();
    if !other.is_empty() {
        let list = join(&other, ", ", |m| format!("{} (melhor era {})", label(m), best_san(m.1)));
        weaknesses.push(format!("{} em {list}.", if other.len() > 1 { "Capivaradas" } else { "Capivarada" }));
    }
    if grave().next().is_none() && moves.len() >= 10 {
        strengths.push("Nenhum erro grave na partida — ótima consistência.".into());
    }

    // ----- chances perdidas -----
    if !misses.is_empty() {
        let n = if misses.len() > 1 { format!("{} erros", misses.len()) } else { "um erro".into() };
        let list = join(&misses, ", ", |m| format!("{} (o certo era {})", label(m), best_san(m.1)));
        weaknesses.push(format!("Não aproveitou {n} do adversário: {list}."));
        let forcing = misses.iter().any(|(_, j)| best_san(j).contains(['x', '+', '#']));
        tip(
            "Punir os erros do adversário",
            if forcing {
                "Nas chances perdidas, o melhor lance era um lance forçado (xeque ou captura). Sempre que o adversário fizer um lance estranho, liste primeiro todos os xeques e capturas disponíveis."
            } else {
                "Quando o adversário errar, pare e procure o porquê do lance dele estar ruim — há quase sempre algo concreto a ganhar. Resolver problemas de tática treina esse reflexo."
            },
        );
    }
    let missed_mates: Vec<Move> = moves.iter().copied().filter(|(_, j)| j.missed_mate.is_some() && j.loss >= 5.0).collect();
    if !missed_mates.is_empty() {
        let list = join(&missed_mates, ", ", |m| format!("{} (mate em {} com {})", label(m), m.1.missed_mate.unwrap_or(0), best_san(m.1)));
        weaknesses.push(format!("Perdeu sequências de mate: {list}."));
    }

    // ----- vantagem e resiliência -----
    if outcome != Outcome::Win
        && let Some(peak) = moves.iter().find(|(_, j)| j.w_after >= 85.0)
    {
        weaknesses.push(format!("Você teve posição vencedora (após {}) mas não converteu.", label(peak)));
        tip(
            "Converter vantagem",
            "Com vantagem, simplifique: troque peças (não peões), elimine o contra-jogo do adversário e evite complicações desnecessárias.",
        );
    }
    if outcome != Outcome::Loss && moves.iter().any(|(_, j)| j.w_after <= 15.0) {
        strengths.push("Ótima resiliência: virou ou salvou uma posição praticamente perdida.".into());
    }

    // ----- tempo -----
    // ignora os 3 primeiros lances: pré-lances de abertura distorcem o tempo
    let timed: Vec<(Move, f64, f64)> =
        moves.iter().filter(|(p, _)| p.move_number > 3).filter_map(|m| Some((*m, m.0.clock?, m.0.time_spent?))).collect();
    let is_bullet = game.time_class == "bullet";
    let mut time_trouble = false;
    if let Some(base) = game.base_time.filter(|b| *b > 0.0 && timed.len() >= 5 && game.time_class != "daily") {
        let low = if is_bullet { 10.0 } else { (base * 0.1).max(20.0) };
        let errs: Vec<_> = timed.iter().filter(|((_, j), ..)| j.cls.is_serious()).collect();
        let avg_good = mean(timed.iter().filter(|((_, j), ..)| !j.cls.is_error()).map(|t| t.2));
        let panic: Vec<Move> = errs.iter().filter(|(_, clock, _)| *clock < low).map(|t| t.0).collect();
        if !panic.is_empty() {
            time_trouble = true;
            weaknesses.push(format!("{} erro(s) grave(s) com o relógio baixo ({}).", panic.len(), join(&panic, ", ", label)));
            tip(
                "Gestão do tempo",
                "Você entrou em apuros de tempo. Jogue mais rápido em posições simples e na abertura conhecida, guardando o tempo para os momentos críticos.",
            );
        }
        let hasty = (avg_good.unwrap_or(0.0) * 0.5).max(2.0);
        let rushed: Vec<_> = errs.iter().filter(|(_, clock, spent)| !is_bullet && *clock >= low && *spent < hasty).collect();
        if !rushed.is_empty() {
            let list = rushed.iter().map(|(m, _, spent)| format!("{} em {}", label(m), fmt_time(*spent))).collect::<Vec<_>>().join(", ");
            weaknesses.push(format!("Lances impulsivos: {list} — erros feitos rápido demais, com tempo sobrando."));
            tip(
                "Momentos críticos",
                "Quando a posição fica tensa (trocas, ataques, peças penduradas), pare alguns segundos a mais. Você tinha tempo no relógio nesses erros.",
            );
        }
        let last_clock = timed[timed.len() - 1].1;
        if last_clock > base * 0.5 && grave().count() >= 2 {
            tip(
                "Use seu tempo",
                &format!(
                    "Você terminou com {} no relógio e cometeu erros evitáveis. Investir esse tempo em calcular teria mudado a partida.",
                    fmt_time(last_clock)
                ),
            );
        }
        if let (Some(err), Some(good)) = (mean(errs.iter().map(|t| t.2)), avg_good)
            && !is_bullet
            && errs.len() >= 2
            && err < good * 0.6
        {
            weaknesses.push(format!(
                "Em média, você pensou {} nos erros contra {} nos lances bons — os erros vieram da pressa.",
                fmt_time(err),
                fmt_time(good)
            ));
        }
    }

    // ----- como a partida terminou -----
    let term = game.headers.get("Termination").map_or("", String::as_str);
    let lower = term.to_lowercase();
    let final_win = game.evals.last().map_or(50.0, |e| persp(color, e.win));
    if outcome == Outcome::Loss && lower.contains("time") {
        weaknesses.push(if final_win >= 50.0 {
            format!("Você perdeu por tempo estando melhor na posição ({}% de chance de vitória).", fixed(final_win, 0))
        } else {
            "Você perdeu por tempo.".into()
        });
        if !time_trouble {
            tip(
                "Gestão do tempo",
                "Divida o tempo: abertura rápida, mais tempo no meio-jogo. Com pouco tempo, prefira lances simples e seguros a cálculos longos.",
            );
        }
    } else if outcome == Outcome::Loss && lower.contains("resignation") && final_win >= 30.0 {
        weaknesses
            .push(format!("Você abandonou com a posição ainda jogável ({}% de chance de vitória segundo o motor).", fixed(final_win, 0)));
        tip(
            "Não desista cedo",
            "O motor ainda via chances. Em partidas online, adversários erram com frequência — continue jogando enquanto houver recursos.",
        );
    } else if outcome == Outcome::Loss && lower.contains("abandon") {
        weaknesses.push("A partida terminou por abandono (você saiu ou ficou sem jogar).".into());
    }

    // ----- peça mais problemática; no empate, a que errou primeiro -----
    let errors: Vec<Role> = moves.iter().filter(|(_, j)| j.cls.is_error()).map(|(p, _)| p.piece).collect();
    let count = |r: &Role| errors.iter().filter(|e| *e == r).count();
    if let Some(worst) = errors.iter().rev().max_by_key(|r| count(r)) {
        let n = count(worst);
        if n >= 3 && n * 2 >= errors.len() {
            weaknesses.push(format!("{n} dos seus {} lances imprecisos foram com {}.", errors.len(), with_article(*worst)));
        }
    }

    if tips.is_empty() {
        tips.push(Tip { title: "Continue assim", text: "Não houve um padrão claro de erro nesta partida. Revise as imprecisões e compare com o melhor lance para refinar ainda mais.".into() });
    }

    Some(Insights {
        headline,
        strengths,
        weaknesses,
        tips,
        key_moments: moves
            .iter()
            .filter(|(_, j)| j.cls.is_serious() || matches!(j.cls, Class::Brilliant | Class::Great))
            .map(|(p, _)| p.index)
            .collect(),
        turning_point: moves.iter().rev().max_by(|a, b| a.1.loss.total_cmp(&b.1.loss)).filter(|m| m.1.loss >= 10.0).map(|m| m.0.index),
        termination: translate_termination(term),
    })
}

fn translate_termination(t: &str) -> String {
    const MAP: [(&str, &str); 10] = [
        ("checkmate", "por xeque-mate"),
        ("resignation", "por abandono"),
        ("on time", "por tempo"),
        ("abandon", "por abandono da partida"),
        ("repetition", "empate por repetição"),
        ("agreement", "empate por acordo"),
        ("stalemate", "empate por afogamento"),
        ("insufficient", "empate por material insuficiente"),
        ("50", "empate pela regra dos 50 lances"),
        ("drawn", "empate"),
    ];
    let lower = t.to_lowercase();
    let Some((_, how)) = MAP.iter().find(|(word, _)| lower.contains(word)) else { return t.into() };
    match t.split_once(' ') {
        Some((winner, rest)) if rest.starts_with("won") => format!("{winner} venceu {how}"),
        _ => how[..1].to_uppercase() + &how[1..],
    }
}

/// Vazio se o lance ainda não foi avaliado.
pub fn describe_move(p: &Ply) -> String {
    let Some(j) = &p.judged else { return String::new() };
    let what = match j.cls {
        Class::Brilliant => {
            let idea = j.brilliant.as_ref().map(|b| b.idea.clone());
            return format!(
                "Brilhante! {}",
                idea.unwrap_or_else(|| format!("{} é um sacrifício que o motor confirma como o melhor.", p.san))
            );
        }
        Class::Great => return format!("{} é o único lance que mantém a posição — ótimo achado.", p.san),
        Class::Forced => return format!("{} era o único lance legal.", p.san),
        Class::Best => return format!("{} é o melhor lance.", p.san),
        Class::Excellent => "excelente",
        Class::Good => "bom",
        Class::Inaccuracy => "uma imprecisão",
        Class::Mistake => "um erro",
        Class::Miss => "uma chance perdida",
        Class::Blunder => "uma capivarada",
    };
    let mut t = format!("{} é {what}.", p.san);
    if let Some(best) = &j.best_san {
        t += &format!(" O melhor era {best}.");
    }
    if let Some(n) = j.allowed_mate {
        t += &format!(" Permite mate em {n}.");
    } else if let (Some(piece), Some(reply)) = (j.hung_piece, &j.refutation) {
        t += &format!(" Após {reply} você perde {}.", with_article(piece));
    }
    if let Some(n) = j.missed_mate {
        t += &format!(" Havia mate em {n}.");
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traduz_o_fim_da_partida() {
        assert_eq!(translate_termination("Ana won by checkmate"), "Ana venceu por xeque-mate");
        assert_eq!(translate_termination("Game drawn by repetition"), "Empate por repetição");
        assert_eq!(translate_termination("Normal"), "Normal");
    }
}
