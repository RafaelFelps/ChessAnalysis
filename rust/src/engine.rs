//! Stockfish nativo como processo separado, conversando por UCI.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{LazyLock, Mutex},
    thread,
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::OnceCell;
use tokio::time::timeout;

use crate::jobs::{Queue, Turn};

const START_TIMEOUT: Duration = Duration::from_secs(30);
/// Buscando, o Stockfish escreve o tempo todo; calado por tanto tempo, ele travou
const SILENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 60 });

/// O executável do motor, embutido no portátil. `STOCKFISH_BIN` aponta para ele ao compilar.
#[cfg(feature = "portatil")]
const EMBEDDED: Option<&[u8]> = Some(include_bytes!(env!("STOCKFISH_BIN")));
#[cfg(not(feature = "portatil"))]
const EMBEDDED: Option<&[u8]> = None;

/// Onde está o Stockfish: na variável `STOCKFISH`, embutido no portátil ou ao lado do app
fn engine_path() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("STOCKFISH") {
        return Ok(path.into());
    }
    let name = format!("stockfish-19{}", env::consts::EXE_SUFFIX);
    if let Some(bytes) = EMBEDDED {
        let path = crate::store::data_dir().join(name);
        extract(bytes, &path)?;
        return Ok(path);
    }
    let path = env::current_exe()?.with_file_name(name);
    if path.exists() { Ok(path) } else { Err(io::Error::other(format!("não encontrei o Stockfish em {}", path.display()))) }
}

/// Grava o motor na primeira vez, ou de novo se o arquivo não for idêntico ao embutido
fn extract(bytes: &[u8], path: &Path) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    fs::create_dir_all(path.parent().expect("caminho com pasta"))?;
    let partial = path.with_extension("parcial");
    fs::write(&partial, bytes)?;
    #[cfg(unix)]
    fs::set_permissions(&partial, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    fs::rename(&partial, path)
}

// ---------- motores ----------
// Vários motores de uma thread, cada um numa posição. Em buscas de profundidade fixa, um motor com várias threads
// leva quase o mesmo tempo que um com uma só; dividir as posições é que usa o processador inteiro.

static QUEUE: LazyLock<Queue> = LazyLock::new(|| Queue::new(parallel()));
static IDLE: Mutex<Vec<Engine>> = Mutex::new(Vec::new());
static PATH: OnceCell<PathBuf> = OnceCell::const_new();

/// Quantos motores trabalham ao mesmo tempo. Deixa um núcleo livre para a tela.
pub fn parallel() -> usize {
    thread::available_parallelism().map_or(1, |n| (n.get() - 1).clamp(1, 8))
}

/// Avalia uma posição no próximo motor livre, com as `lines` melhores linhas. `turn` diz quem passa à frente.
/// Para interromper, basta soltar o futuro: o motor que estava na busca é encerrado, e outro abre quando fizer falta.
pub async fn search(fen: &str, depth: u32, lines: u32, turn: &Turn) -> io::Result<Search> {
    // fora da linha da tela: na primeira vez, o portátil grava o motor no disco
    let path = PATH.get_or_try_init(async || tokio::task::spawn_blocking(engine_path).await.map_err(io::Error::other)?).await?;
    search_with(path, fen, depth, lines, turn).await
}

async fn search_with(path: &Path, fen: &str, depth: u32, lines: u32, turn: &Turn) -> io::Result<Search> {
    let _slot = QUEUE.wait(turn).await;
    let idle = IDLE.lock().expect("lista de motores").pop();
    let mut engine = match idle {
        Some(engine) => engine,
        None => Engine::start(path).await?,
    };
    let result = match engine.analyse(fen, depth, lines).await {
        Ok(result) => result,
        Err(_) => {
            // caiu ou travou: mais uma tentativa, com um motor novo
            engine = Engine::start(path).await?;
            engine.analyse(fen, depth, lines).await?
        }
    };
    IDLE.lock().expect("lista de motores").push(engine);
    Ok(result)
}

/// Uma linha do MultiPV, do ponto de vista de quem joga.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
pub struct Line {
    pub cp: Option<i32>,
    pub mate: Option<i32>,
    pub pv: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
pub struct Search {
    pub lines: Vec<Line>,
    pub bestmove: String,
}

struct Engine {
    _child: Child, // kill_on_drop: o processo morre junto com o motor
    stdin: ChildStdin,
    out: Lines<BufReader<ChildStdout>>,
    /// Quantas linhas ele está calculando
    multipv: u32,
}

impl Engine {
    async fn start(path: &Path) -> io::Result<Self> {
        let mut cmd = Command::new(path);
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
        #[cfg(windows)]
        // CREATE_NO_WINDOW: sem janela de terminal. BELOW_NORMAL_PRIORITY_CLASS: a tela vem antes, senão as animações travam
        cmd.creation_flags(0x0800_0000 | 0x4000);
        let mut child = cmd.spawn()?;
        let stdin = child.stdin.take().expect("stdin em pipe");
        let out = BufReader::new(child.stdout.take().expect("stdout em pipe")).lines();
        let mut engine = Self { _child: child, stdin, out, multipv: 1 };
        let options = "setoption name Threads value 1
setoption name Hash value 16
isready";
        timeout(START_TIMEOUT, async {
            engine.send("uci").await?;
            engine.until("uciok").await?;
            engine.send(options).await?;
            engine.until("readyok").await
        })
        .await
        .map_err(|_| io::Error::other("o motor não respondeu"))??;
        Ok(engine)
    }

    async fn analyse(&mut self, fen: &str, depth: u32, multipv: u32) -> io::Result<Search> {
        if multipv != self.multipv {
            self.send(&format!("setoption name MultiPV value {multipv}")).await?;
            self.multipv = multipv;
        }
        self.send(&format!("position fen {fen}\ngo depth {depth}")).await?;
        let mut lines: Vec<Line> = Vec::new();
        loop {
            let text = timeout(SILENCE, self.next()).await.map_err(|_| io::Error::other("o motor travou"))??;
            if let Some(rest) = text.strip_prefix("bestmove ") {
                return Ok(Search { lines, bestmove: rest.split(' ').next().unwrap_or_default().into() });
            }
            if let Some((n, line)) = parse_info(&text) {
                if lines.len() < n {
                    lines.resize(n, Line::default());
                }
                lines[n - 1] = line;
            }
        }
    }

    async fn send(&mut self, cmd: &str) -> io::Result<()> {
        self.stdin.write_all(format!("{cmd}\n").as_bytes()).await
    }

    async fn next(&mut self) -> io::Result<String> {
        self.out.next_line().await?.ok_or_else(|| io::Error::other("o motor parou de responder"))
    }

    async fn until(&mut self, word: &str) -> io::Result<()> {
        while !self.next().await?.starts_with(word) {}
        Ok(())
    }
}

/// Lê "info ... multipv N score cp|mate X ... pv ...". Ignora limites (lowerbound/upperbound).
fn parse_info(text: &str) -> Option<(usize, Line)> {
    let (head, pv) = text.strip_prefix("info ")?.split_once(" pv ")?;
    if head.contains("bound") {
        return None;
    }
    let field = |name: &str| head.split_whitespace().skip_while(|w| *w != name).nth(1)?.parse::<i32>().ok();
    let line = Line { cp: field("cp"), mate: field("mate"), pv: pv.split_whitespace().map(String::from).collect() };
    (line.cp.is_some() || line.mate.is_some()).then_some((field("multipv").unwrap_or(1).max(1) as usize, line))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_placar_e_ignora_limites() {
        let (n, l) = parse_info("info depth 12 seldepth 20 multipv 2 score cp -31 nodes 9 pv e7e5 g1f3").unwrap();
        assert_eq!((n, l.cp, l.mate, l.pv.len()), (2, Some(-31), None, 2));
        assert_eq!(parse_info("info depth 9 score mate -3 pv h7h8").unwrap().1.mate, Some(-3));
        assert!(parse_info("info depth 9 score cp 5 lowerbound pv e2e4").is_none());
        assert!(parse_info("info string NNUE evaluation").is_none());
    }

    #[test]
    fn extrai_o_motor_e_troca_o_corrompido() {
        let path = env::temp_dir().join(format!("motor-extraido-{}", std::process::id())).join("motor");
        extract(b"abc", &path).unwrap();
        fs::write(&path, b"ab").unwrap();
        extract(b"abc", &path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"abc");
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    /// Motor de mentira: na profundidade 99 ele nunca responde; na 1, ele cai.
    #[cfg(unix)]
    #[tokio::test]
    async fn segue_funcionando_depois_de_interromper_e_de_cair() {
        let path = env::temp_dir().join(format!("motor-falso-{}", std::process::id()));
        let script = "#!/bin/sh\nwhile read -r l; do case \"$l\" in uci) echo uciok;; isready) echo readyok;; 'go depth 99') ;; 'go depth 1') exit;;\ngo*) echo 'info multipv 1 score cp 7 pv e2e4'; echo 'bestmove e2e4 ponder e7e5';; esac; done\n";
        extract(script.as_bytes(), &path).unwrap();

        let turn = &Turn::new();
        // mais interrupções que motores: nenhuma pode prender uma vaga
        for _ in 0..=parallel() {
            assert!(timeout(Duration::from_millis(50), search_with(&path, "x", 99, 2, turn)).await.is_err());
            assert!(search_with(&path, "x", 1, 2, turn).await.is_err());
        }
        // calado além do limite: desiste depois da segunda tentativa
        assert_eq!(search_with(&path, "x", 99, 2, turn).await.unwrap_err().to_string(), "o motor travou");
        let r = search_with(&path, "x", 5, 2, turn).await.unwrap();
        assert_eq!((r.bestmove.as_str(), r.lines[0].cp), ("e2e4", Some(7)));
        assert_eq!((QUEUE.free(), IDLE.lock().unwrap().len()), (parallel(), 1));
        fs::remove_file(&path).unwrap();
    }
}
