//! O cálculo em Rust precisa dar o mesmo que o app em JavaScript, com as mesmas respostas do motor.
//! As saídas esperadas vêm de tests/paridade/gerar.mjs.
use analise_de_partidas::{
    analysis::{Class, Saved, analyze_game, estimate_rating, pack_analysis, restore_analysis},
    engine::Search,
    game::{Game, Phase, fen, parse_game},
    insights::{build_insights, describe_move},
    profile::{Cache, Theme, build_plan, build_puzzles, build_report, digest_game, new_games},
    sources::{RawGame, opening_name, outcome_for},
};
use serde_json::{Map, Value, json};
use shakmaty::Color;
use std::{collections::HashMap, io};

const PARTIDAS: &str = include_str!("paridade/partidas.json");
const ESPERADO: &str = include_str!("paridade/esperado.json");
const PHASES: [(Phase, &str); 3] = [(Phase::Opening, "opening"), (Phase::Middlegame, "middlegame"), (Phase::Endgame, "endgame")];

/// Igual, com folga só para o último algarismo dos números quebrados. `undefined` no JavaScript some do JSON e vale nulo.
fn assert_same(got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            assert!((a - b).abs() < 1e-9, "{path}: {a} em Rust, {b} em JavaScript");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: {got} em Rust, {want} em JavaScript");
            a.iter().zip(b).enumerate().for_each(|(i, (a, b))| assert_same(a, b, &format!("{path}[{i}]")));
        }
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys()) {
                let get = |m: &Map<String, Value>| m.get(key).cloned().unwrap_or(Value::Null);
                assert_same(&get(a), &get(b), &format!("{path}.{key}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn phase_name(phase: Phase) -> &'static str {
    PHASES.iter().find(|p| p.0 == phase).unwrap().1
}

fn plies(g: &Game) -> Value {
    let role = |r: Option<shakmaty::Role>| r.map(|r| r.char().to_string());
    g.plies
        .iter()
        .map(|p| {
            let j = p.judged.as_ref().unwrap();
            let is_error = j.cls.is_error();
            let best = j.best_san.clone().unwrap_or_default();
            json!({
                "san": p.san, "uci": p.uci, "from": p.from.to_string(), "to": p.to.to_string(), "piece": role(Some(p.piece)), "color": p.color.char().to_string(),
                "captured": role(p.captured), "promotion": role(p.promotion), "fenAfter": fen(&p.after), "moveNumber": p.move_number,
                "phase": phase_name(p.phase), "legalCount": p.legal_count, "clock": p.clock, "timeSpent": p.time_spent,
                "cls": j.cls, "wBefore": j.w_before, "wAfter": j.w_after, "loss": j.loss, "accuracy": j.accuracy, "isBest": j.is_best,
                "bestUci": g.evals[p.index].best, "bestSan": j.best_san, "bestLine": j.best_line,
                "refutation": j.refutation, "hungPiece": role(j.hung_piece), "allowedMate": j.allowed_mate, "missedMate": j.missed_mate,
                "bestWasCapture": is_error.then(|| best.contains('x')), "bestWasCheck": is_error.then(|| best.contains(['+', '#'])),
                "brilliantIdea": j.brilliant.as_ref().map(|b| &b.idea), "brilliantLine": j.brilliant.as_ref().map(|b| &b.line),
                "texto": describe_move(p),
            })
        })
        .collect()
}

fn side(g: &Game, raw: &RawGame, color: Color) -> Value {
    let player = color.fold_wb(&raw.white, &raw.black);
    let outcome = outcome_for(raw, &player.username.to_lowercase());
    let s = g.summary.as_ref().unwrap().get(color);
    let i = build_insights(g, color, outcome).unwrap();
    let counts: Map<String, Value> = Class::ALL.iter().zip(s.counts).map(|(c, n)| (json!(c).as_str().unwrap().into(), json!(n))).collect();
    let phases: Map<String, Value> =
        s.phases.iter().map(|p| (phase_name(p.phase).into(), json!({ "moves": p.moves, "accuracy": p.accuracy }))).collect();
    json!({
        "accuracy": s.accuracy, "counts": counts, "phases": phases, "rating": estimate_rating(s, player.rating), "outcome": outcome,
        "insights": {
            "headline": i.headline, "strengths": i.strengths, "weaknesses": i.weaknesses,
            "tips": i.tips.iter().map(|t| json!({ "title": t.title, "text": t.text })).collect::<Vec<_>>(),
            "termination": i.termination, "keyMoments": i.key_moments, "turningPoint": i.turning_point,
        }
    })
}

/// Responde como o motor respondeu ao app em JavaScript
async fn replay(motor: &HashMap<String, Search>, fen: String) -> io::Result<Search> {
    motor.get(&fen).cloned().ok_or_else(|| io::Error::other(format!("o JavaScript não pediu {fen}")))
}

#[tokio::test]
async fn calculo_igual_ao_do_javascript() {
    let raws: Vec<RawGame> = serde_json::from_str(PARTIDAS).unwrap();
    let mut want: Value = serde_json::from_str(ESPERADO).unwrap();
    let depth = want["depth"].as_u64().unwrap() as u32;
    let motor: HashMap<String, Search> = serde_json::from_value(want["motor"].take()).unwrap();
    let want = want["partidas"].as_array().unwrap();
    assert_eq!(raws.len(), want.len());

    for (raw, want) in raws.iter().zip(want) {
        let mut g = parse_game(raw.pgn.as_ref().unwrap()).unwrap();
        g.time_class = raw.time_class.clone();
        g.opening = opening_name(raw);
        if let Some(t) = &raw.termination {
            g.headers.insert("Termination".into(), t.clone());
        }
        analyze_game(&mut g, depth, 4, async |fen, _| replay(&motor, fen).await, |_, _| {}).await.unwrap();
        let got = json!({
            "url": raw.url, "opening": g.opening, "baseTime": g.base_time,
            "evals": g.evals.iter().map(|e| {
                // o JavaScript só grava o que se aplica
                let mut v = json!(e);
                if !e.terminal { v.as_object_mut().unwrap().remove("terminal"); }
                v
            }).collect::<Vec<_>>(),
            "plies": plies(&g), "w": side(&g, raw, Color::White), "b": side(&g, raw, Color::Black),
        });
        assert_same(&got, want, &raw.url);

        // uma análise guardada volta igual, sem o motor
        let saved = json!(pack_analysis(&g, "motor", depth, String::new()).unwrap()).to_string();
        let saved: Saved = serde_json::from_str(&saved).unwrap();
        let mut again = Game { evals: vec![], summary: None, ..g.clone() };
        again.plies.iter_mut().for_each(|p| p.judged = None);
        restore_analysis(&mut again, saved.evals, saved.brilliants).unwrap();
        assert_same(&plies(&again), &plies(&g), &raw.url);
        for c in Color::ALL {
            assert_same(&side(&again, raw, c), &side(&g, raw, c), &raw.url);
        }
    }
}

#[tokio::test]
async fn perfil_igual_ao_do_javascript() {
    let mut raws: Vec<RawGame> = serde_json::from_str(PARTIDAS).unwrap();
    let mut want: Value = serde_json::from_str(ESPERADO).unwrap();
    let depth = want["depth"].as_u64().unwrap() as u32;
    let motor: HashMap<String, Search> = serde_json::from_value(want["motor"].take()).unwrap();
    let deep: HashMap<String, Search> = serde_json::from_value(want["motorPuzzles"].take()).unwrap();
    let want = &want["perfil"];
    // a mesma montagem de gerar.mjs
    let copies: Vec<RawGame> =
        raws[..4].iter().flat_map(|raw| [2, 3].map(|n| RawGame { url: format!("{}-{n}", raw.url), ..raw.clone() })).collect();
    raws.extend(copies);
    let cache = Cache::default();
    let mut digests = vec![];
    for raw in &raws {
        for side in [&raw.white, &raw.black] {
            let nick = side.username.to_lowercase();
            let digest = digest_game(raw, &nick, depth, &cache, &async |fen, _| replay(&motor, fen).await).await.unwrap().unwrap();
            digests.push(digest);
        }
    }
    let mut resumos = json!(digests);
    for d in resumos.as_array_mut().unwrap() {
        ["raw", "evals"].iter().for_each(|k| drop(d.as_object_mut().unwrap().remove(*k)));
    }
    assert_same(&resumos, &want["resumos"], "resumos");

    let report = build_report(&digests);
    let mut got = json!(report);
    for t in got["themes"].as_array_mut().unwrap() {
        t["texto"] = json!(serde_json::from_value::<Theme>(t["theme"].clone()).unwrap().text());
    }
    assert_same(&got, &want["relatorio"], "relatorio");

    let puzzles = build_puzzles(&digests, 8, 4, async |fen, _| replay(&deep, fen).await, |_| {}).await.unwrap();
    assert_same(&json!(puzzles), &want["puzzles"], "puzzles");
    // a semana é a primeira do plano de 30 dias, com outro fechamento
    let (mut plan, mut first) = (json!(build_plan(&report, &puzzles.iter().collect::<Vec<_>>())), want["plano"][0].clone());
    first["title"] = json!(first["title"].as_str().unwrap().strip_prefix("Semana 1: ").unwrap());
    first = serde_json::from_str(&first.to_string().replace("hábito da semana", "hábito do plano")).unwrap();
    for week in [&mut plan, &mut first] {
        assert!(week["days"].as_array_mut().unwrap().pop().is_some());
    }
    assert_same(&plan, &first, "plano");

    // a evolução separa as partidas novas das que a análise anterior já tinha
    digests.sort_by_key(|g| g.raw.end_time);
    let base = &digests[..digests.len() - 3];
    let last = base.last().unwrap().raw.end_time;
    assert_eq!(new_games(base, &digests).len(), digests.iter().filter(|g| g.raw.end_time > last).count());
    assert!(new_games(&digests, &digests).is_empty());
}
