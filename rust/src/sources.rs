//! Partidas do chess.com e do Lichess, no mesmo formato para o resto do app.
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{sync::LazyLock, time::Duration};

/// Uma partida como a API do chess.com manda; as do Lichess são convertidas para isto.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RawGame {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    pub url: String,
    pub pgn: Option<String>,
    pub time_class: String,
    pub time_control: String,
    pub end_time: i64,
    pub white: Side,
    pub black: Side,
    pub eco: Option<String>,
    #[serde(rename = "openingName", skip_serializing_if = "Option::is_none")]
    pub opening_name: Option<String>,
    pub termination: Option<String>,
    pub status: Option<String>,
    /// Precisão calculada pelo próprio site, quando a partida já foi revisada lá
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accuracies: Option<Accuracies>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Accuracies {
    pub white: Option<f64>,
    pub black: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Side {
    pub username: String,
    #[serde(deserialize_with = "number_or_none")]
    pub rating: Option<f64>,
    pub result: String,
}

/// Jogador sem rating vem como "?"
fn number_or_none<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_f64())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

/// Resultado para `username`, já em minúsculas
pub fn outcome_for(g: &RawGame, username: &str) -> Outcome {
    let me = if g.white.username.to_lowercase() == username { &g.white } else { &g.black };
    match me.result.as_str() {
        "win" => Outcome::Win,
        "agreed" | "repetition" | "stalemate" | "insufficient" | "50move" | "timevsinsufficient" => Outcome::Draw,
        _ => Outcome::Loss,
    }
}

/// Como a derrota terminou
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LossReason {
    Time,
    Mate,
    Resign,
    Abandon,
    Other,
}

/// `username`: quem perdeu, em minúsculas
pub fn loss_reason(g: &RawGame, username: &str) -> LossReason {
    let me = if g.white.username.to_lowercase() == username { &g.white } else { &g.black };
    let lichess = g.platform.as_deref() == Some(Site::Lichess.key());
    match (lichess, if lichess { g.status.as_deref().unwrap_or_default() } else { &me.result }) {
        (true, "outoftime") | (false, "timeout") => LossReason::Time,
        (true, "mate") | (false, "checkmated") => LossReason::Mate,
        (true, "resign") | (false, "resigned") => LossReason::Resign,
        (true, "timeout") | (false, "abandoned") => LossReason::Abandon,
        _ => LossReason::Other,
    }
}

/// Nome da abertura; no chess.com ele sai do endereço (".../openings/Italian-Game-3.Nf3" vira "Italian Game")
pub fn opening_name(g: &RawGame) -> String {
    if let Some(name) = &g.opening_name {
        return name.clone();
    }
    let slug = g.eco.as_deref().and_then(|e| e.split("/openings/").nth(1)).unwrap_or("");
    let slug = slug.split("...").next().unwrap_or("");
    let is_move = |w: &&str| w.trim_start_matches('.').starts_with(|c: char| c.is_ascii_digit());
    let name = slug.split('-').take_while(|w| !is_move(w)).collect::<Vec<_>>().join(" ");
    percent_decode_str(&name).decode_utf8_lossy().into()
}

// ---------- consultas aos sites ----------

/// Partidas por vez na lista
const PAGE: usize = 30;

/// Ritmos, do mais rápido ao mais lento
pub const SPEEDS: [&str; 5] = ["bullet", "blitz", "rapid", "classical", "daily"];
/// Os mesmos ritmos na consulta de partidas do Lichess
const PERFS: [&str; 5] = ["ultraBullet,bullet", "blitz", "rapid", "classical", "correspondence"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Site {
    #[default]
    ChessCom,
    Lichess,
}

impl Site {
    pub const ALL: [Self; 2] = [Self::ChessCom, Self::Lichess];

    /// Como o site aparece nos dados salvos
    pub const fn key(self) -> &'static str {
        match self {
            Self::ChessCom => "chesscom",
            Self::Lichess => "lichess",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::ChessCom => "chess.com",
            Self::Lichess => "Lichess",
        }
    }
}

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder().user_agent("ChessAnalysis-local/1.0").timeout(Duration::from_secs(60)).build().expect("cliente HTTP")
});

async fn get(site: Site, path: &str) -> Result<String, String> {
    let (base, accept) = match site {
        Site::ChessCom => ("https://api.chess.com/pub/", "application/json"),
        Site::Lichess if path.starts_with("games/") => ("https://lichess.org/api/", "application/x-ndjson"),
        Site::Lichess => ("https://lichess.org/api/", "application/json"),
    };
    let offline = |_| format!("Não consegui falar com o {}. Confira a internet e tente de novo.", site.name());
    let r = HTTP.get(format!("{base}{path}")).header("Accept", accept).send().await.map_err(offline)?;
    match r.status() {
        s if s.is_success() => r.text().await.map_err(offline),
        StatusCode::NOT_FOUND => Err(format!("Usuário não encontrado no {}.", site.name())),
        StatusCode::TOO_MANY_REQUESTS if site == Site::Lichess => {
            Err("O Lichess limitou as consultas por um minuto. Tente de novo em instantes.".into())
        }
        s => Err(format!("Erro {} ao consultar o {}.", s.as_u16(), site.name())),
    }
}

async fn get_json<T: DeserializeOwned>(site: Site, path: &str) -> Result<T, String> {
    serde_json::from_str(&get(site, path).await?).map_err(|_| format!("O {} mandou uma resposta que não entendi.", site.name()))
}

/// Um jogador e as partidas dele já carregadas, das mais novas para as mais antigas
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub site: Site,
    /// Em minúsculas, como foi buscado
    pub nick: String,
    pub name: String,
    pub avatar: Option<String>,
    pub ratings: Vec<(&'static str, String)>,
    pub games: Vec<RawGame>,
    /// Ainda há partidas mais antigas para carregar
    pub more: bool,
    /// chess.com: um endereço por mês, do mais antigo ao mais novo; os `unread` primeiros não foram lidos
    archives: Vec<String>,
    unread: usize,
    /// Lichess: a próxima página traz as partidas criadas até este instante (ms)
    until: Option<i64>,
}

#[derive(Deserialize)]
struct Archives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct Month {
    games: Vec<ChessComGame>,
}

#[derive(Deserialize)]
struct ChessComGame {
    #[serde(default)]
    rules: String,
    #[serde(flatten)]
    game: RawGame,
}

impl Account {
    /// Busca o jogador e a primeira leva de partidas
    pub async fn find(site: Site, nick: &str) -> Result<Self, String> {
        let nick = nick.trim().to_lowercase();
        let mut account = Self { site, name: nick.clone(), nick, ..Self::default() };
        match site {
            Site::ChessCom => {
                let nick = account.nick.clone();
                let ((), archives) = tokio::join!(account.read_chesscom_profile(), chesscom_archives(&nick));
                account.archives = archives?;
                account.unread = account.archives.len();
            }
            Site::Lichess => account.read_lichess_profile().await?,
        }
        account.load_more().await?;
        if account.games.is_empty() { Err("Esse usuário não tem partidas públicas.".into()) } else { Ok(account) }
    }

    pub async fn load_more(&mut self) -> Result<(), String> {
        match self.site {
            Site::ChessCom => {
                let target = self.games.len() + PAGE;
                while self.games.len() < target && self.unread > 0 {
                    self.games.extend(chesscom_month(&self.archives[self.unread - 1]).await?);
                    self.unread -= 1;
                }
                self.more = self.unread > 0;
            }
            Site::Lichess => {
                let page = lichess_page(&self.nick, &SPEEDS, PAGE, self.until).await?;
                self.games.extend(page.iter().filter_map(normalize_lichess));
                self.until = oldest(&page).or(self.until);
                self.more = page.len() == PAGE;
            }
        }
        Ok(())
    }

    /// Acrescenta as partidas novas e diz quantas são; as antigas já carregadas continuam na lista
    pub async fn refresh(&mut self) -> Result<usize, String> {
        let mut recent = vec![];
        match self.site {
            Site::ChessCom => {
                // relê o último mês que já estava na lista e os que surgiram depois dele, um pedido por vez
                let newer = newer_months(&self.archives, chesscom_archives(&self.nick).await?);
                for month in self.archives.last().into_iter().chain(&newer) {
                    recent.extend(chesscom_month(month).await?);
                }
                if self.unread == self.archives.len() {
                    self.unread += newer.len(); // nada foi lido ainda
                }
                self.archives.extend(newer);
                self.read_chesscom_profile().await;
            }
            Site::Lichess => {
                let mut until = None;
                loop {
                    let page = lichess_page(&self.nick, &SPEEDS, PAGE, until).await?;
                    recent.extend(page.iter().filter_map(normalize_lichess));
                    if page.len() < PAGE || recent.iter().any(|g| self.games.iter().any(|k| k.url == g.url)) {
                        break;
                    }
                    until = oldest(&page);
                }
                let _ = self.read_lichess_profile().await; // só atualiza o rating
            }
        }
        recent.retain(|g| self.games.iter().all(|k| k.url != g.url));
        let added = recent.len();
        self.games.extend(recent);
        self.games.sort_by_key(|g| std::cmp::Reverse(g.end_time));
        Ok(added)
    }

    /// Foto e ratings. Sem eles a lista funciona do mesmo jeito, então falhas são ignoradas.
    async fn read_chesscom_profile(&mut self) {
        let path = format!("player/{}", encode(&self.nick));
        let stats_path = format!("{path}/stats");
        let (player, stats) = tokio::join!(get_json::<Value>(Site::ChessCom, &path), get_json::<Value>(Site::ChessCom, &stats_path));
        if let Ok(p) = player {
            self.avatar = p["avatar"].as_str().map(String::from);
            self.name = p["username"].as_str().unwrap_or(&self.nick).into();
        }
        if let Ok(s) = stats {
            self.ratings = ["bullet", "blitz", "rapid", "daily"]
                .into_iter()
                .filter_map(|k| Some((k, s[format!("chess_{k}")]["last"]["rating"].as_i64()?.to_string())))
                .collect();
        }
    }

    async fn read_lichess_profile(&mut self) -> Result<(), String> {
        let user: Value = get_json(Site::Lichess, &format!("user/{}", encode(&self.nick))).await?;
        if user["disabled"] == true {
            return Err("Essa conta do Lichess foi encerrada.".into());
        }
        self.name = user["username"].as_str().unwrap_or(&self.nick).into();
        self.ratings = ["bullet", "blitz", "rapid", "classical", "correspondence"]
            .into_iter()
            .filter_map(|k| {
                let perf = &user["perfs"][k];
                perf["games"].as_i64().filter(|n| *n > 0)?;
                let provisional = if perf["prov"] == true { "?" } else { "" };
                Some((lichess_speed(k), format!("{}{provisional}", perf["rating"].as_i64()?)))
            })
            .collect();
        Ok(())
    }
}

// ---------- partidas para o perfil ----------

/// Quantas partidas o jogador tem em cada ritmo que já jogou
pub async fn player_counts(site: Site, nick: &str) -> Result<Vec<(&'static str, u64)>, String> {
    let nick = encode(nick);
    let count: Box<dyn Fn(&str) -> u64> = match site {
        Site::ChessCom => {
            let stats: Value = get_json(site, &format!("player/{nick}/stats")).await?;
            Box::new(move |speed| {
                let record = &stats[format!("chess_{speed}")]["record"];
                ["win", "loss", "draw"].iter().filter_map(|k| record[k].as_u64()).sum()
            })
        }
        Site::Lichess => {
            let user: Value = get_json(site, &format!("user/{nick}")).await?;
            if user["disabled"] == true {
                return Err("Essa conta do Lichess foi encerrada.".into());
            }
            Box::new(move |speed| {
                let perfs = SPEEDS.iter().zip(PERFS).find(|(s, _)| **s == speed).map_or("", |(_, perfs)| perfs);
                perfs.split(',').filter_map(|perf| user["perfs"][perf]["games"].as_u64()).sum()
            })
        }
    };
    Ok(SPEEDS.into_iter().map(|s| (s, count(s))).filter(|(_, n)| *n > 0).collect())
}

/// As últimas `max` partidas nos ritmos escolhidos, da mais nova para a mais antiga. `progress` recebe quantas já vieram.
pub async fn last_games(site: Site, nick: &str, speeds: &[&str], max: usize, progress: impl Fn(usize)) -> Result<Vec<RawGame>, String> {
    let mut games: Vec<RawGame> = vec![];
    match site {
        Site::ChessCom => {
            for month in chesscom_archives(nick).await?.iter().rev() {
                games.extend(chesscom_month(month).await?.into_iter().filter(|g| speeds.contains(&g.time_class.as_str())));
                progress(games.len().min(max));
                if games.len() >= max {
                    break;
                }
            }
        }
        Site::Lichess => {
            let mut until = None;
            while games.len() < max {
                let page = lichess_page(nick, speeds, 100, until).await?;
                games.extend(page.iter().filter_map(normalize_lichess));
                progress(games.len().min(max));
                if page.len() < 100 {
                    break;
                }
                until = oldest(&page);
            }
        }
    }
    games.sort_by_key(|g| std::cmp::Reverse(g.end_time));
    games.truncate(max);
    Ok(games)
}

fn encode(nick: &str) -> String {
    utf8_percent_encode(nick, NON_ALPHANUMERIC).to_string()
}

async fn chesscom_archives(nick: &str) -> Result<Vec<String>, String> {
    let urls = get_json::<Archives>(Site::ChessCom, &format!("player/{}/games/archives", encode(nick))).await?.archives;
    Ok(urls.iter().filter_map(|u| Some(u.split_once("/pub/")?.1.to_string())).collect())
}

async fn chesscom_month(path: &str) -> Result<Vec<RawGame>, String> {
    let month: Month = get_json(Site::ChessCom, path).await?;
    let mut games: Vec<RawGame> = month.games.into_iter().filter(|g| g.rules == "chess" && g.game.pgn.is_some()).map(|g| g.game).collect();
    games.sort_by_key(|g| std::cmp::Reverse(g.end_time));
    Ok(games)
}

/// Os endereços terminam em AAAA/MM, então a ordem do texto é a do calendário
fn newer_months(known: &[String], all: Vec<String>) -> Vec<String> {
    all.into_iter().filter(|m| known.last().is_none_or(|last| m > last)).collect()
}

/// Uma página de partidas do Lichess, das mais novas para as mais antigas
async fn lichess_page(nick: &str, speeds: &[&str], max: usize, until: Option<i64>) -> Result<Vec<Value>, String> {
    let perfs: Vec<&str> = SPEEDS.iter().zip(PERFS).filter(|(s, _)| speeds.contains(s)).map(|(_, perf)| perf).collect();
    let mut path = format!(
        "games/user/{}?max={max}&pgnInJson=true&clocks=true&opening=true&accuracy=true&evals=false&perfType={}",
        encode(nick),
        perfs.join(",")
    );
    if let Some(until) = until {
        path += &format!("&until={until}");
    }
    let text = get(Site::Lichess, &path).await?;
    Ok(text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
}

fn oldest(page: &[Value]) -> Option<i64> {
    Some(page.last()?["createdAt"].as_i64()? - 1)
}

fn lichess_speed(speed: &str) -> &'static str {
    match speed {
        "ultraBullet" | "bullet" => "bullet",
        "blitz" => "blitz",
        "rapid" => "rapid",
        "classical" => "classical",
        _ => "daily",
    }
}

/// Converte uma partida do Lichess. `None` para variantes do xadrez e partidas que não foram jogadas.
fn normalize_lichess(g: &Value) -> Option<RawGame> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let status = text(&g["status"]);
    if g["variant"] != "standard"
        || text(&g["moves"]).is_empty()
        || matches!(status.as_str(), "aborted" | "noStart" | "created" | "started")
    {
        return None;
    }
    let winner = g["winner"].as_str();
    let is_draw = winner.is_none() && matches!(status.as_str(), "draw" | "stalemate" | "outoftime" | "insufficientMaterialClaim");
    let side = |color: &str| {
        let p = &g["players"][color];
        let username = match (p["user"]["name"].as_str(), p["aiLevel"].as_i64()) {
            (Some(name), _) => name.into(),
            (None, Some(level)) => format!("Stockfish nível {level}"),
            (None, None) => "Anônimo".into(),
        };
        let result = if winner == Some(color) {
            "win"
        } else if is_draw {
            "agreed"
        } else {
            "lose"
        };
        Side { username, rating: p["rating"].as_f64(), result: result.into() }
    };
    let (white, black) = (side("white"), side("black"));
    let how = match status.as_str() {
        "mate" => " by checkmate",
        "resign" => " by resignation",
        "outoftime" => " by on time",
        "timeout" => " by abandonment",
        "stalemate" => " by stalemate",
        "draw" => " by agreement",
        "insufficientMaterialClaim" => " by insufficient material",
        _ => "",
    };
    let termination = match winner {
        Some(w) => format!("{} won{how}", if w == "white" { &white.username } else { &black.username }),
        None if matches!(status.as_str(), "stalemate" | "insufficientMaterialClaim") => format!("Game drawn{how}"),
        None => "Game drawn".into(),
    };
    let clock = &g["clock"];
    let accuracy = |color: &str| g["players"][color]["analysis"]["accuracy"].as_f64();
    let accuracies = Accuracies { white: accuracy("white"), black: accuracy("black") };
    Some(RawGame {
        platform: Some("lichess".into()),
        url: format!("https://lichess.org/{}", g["id"].as_str()?),
        pgn: Some(g["pgn"].as_str()?.into()),
        time_class: lichess_speed(&text(&g["speed"])).into(),
        time_control: match clock["initial"].as_i64() {
            Some(base) => format!("{base}+{}", clock["increment"].as_i64().unwrap_or(0)),
            None => format!("1/{}", g["daysPerTurn"].as_i64().unwrap_or(1) * 86400),
        },
        end_time: g["lastMoveAt"].as_i64().or(g["createdAt"].as_i64())? / 1000,
        white,
        black,
        eco: None,
        opening_name: Some(text(&g["opening"]["name"])),
        termination: Some(termination),
        status: Some(status),
        accuracies: accuracies.white.or(accuracies.black).is_some().then_some(accuracies),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn converte_partida_do_lichess() {
        let mut g = json!({
            "id": "abc", "variant": "standard", "speed": "ultraBullet", "status": "outoftime", "winner": "black",
            "createdAt": 1000, "lastMoveAt": 61999, "moves": "e4 e5", "pgn": "1. e4 e5", "clock": {"initial": 15, "increment": 0},
            "players": {"white": {"aiLevel": 3}, "black": {"user": {"name": "Ana"}, "rating": 1500}}
        });
        let r = normalize_lichess(&g).unwrap();
        assert_eq!((r.white.username.as_str(), r.white.rating, r.white.result.as_str()), ("Stockfish nível 3", None, "lose"));
        assert_eq!((r.black.rating, outcome_for(&r, "ana")), (Some(1500.0), Outcome::Win));
        assert_eq!((r.time_class.as_str(), r.time_control.as_str(), r.end_time), ("bullet", "15+0", 61));
        assert_eq!(r.termination.unwrap(), "Ana won by on time");

        g["winner"] = Value::Null; // tempo acabou sem material para dar mate: empate
        g["clock"] = Value::Null;
        let r = normalize_lichess(&g).unwrap();
        assert_eq!((outcome_for(&r, "ana"), r.time_control.as_str()), (Outcome::Draw, "1/86400"));

        g["variant"] = "atomic".into();
        assert!(normalize_lichess(&g).is_none());
    }

    #[test]
    fn meses_novos_do_chess_com() {
        let v = |l: &[&str]| l.iter().map(ToString::to_string).collect::<Vec<_>>();
        let all = v(&["player/a/games/2025/12", "player/a/games/2026/01", "player/a/games/2026/02"]);
        assert_eq!(newer_months(&all[..1], all.clone()), all[1..]);
        assert!(newer_months(&all, all.clone()).is_empty());
    }
}
