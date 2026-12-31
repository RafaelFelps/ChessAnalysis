//! Stockfish nativo como processo separado, conversando por UCI.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

const START_TIMEOUT: Duration = Duration::from_secs(30);

/// O executável do motor, embutido no portátil. `STOCKFISH_BIN` aponta para ele ao compilar.
#[cfg(feature = "portatil")]
const EMBEDDED: Option<&[u8]> = Some(include_bytes!(env!("STOCKFISH_BIN")));
#[cfg(not(feature = "portatil"))]
const EMBEDDED: Option<&[u8]> = None;

/// Onde está o Stockfish: na variável `STOCKFISH`, embutido no portátil ou ao lado do app
pub fn engine_path() -> io::Result<PathBuf> {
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

pub struct Engine {
    _child: Child, // kill_on_drop: o processo morre junto com o motor
    stdin: ChildStdin,
    out: Lines<BufReader<ChildStdout>>,
    searching: bool,
}

impl Engine {
    pub async fn start(path: &Path, threads: usize, multi_pv: usize, hash_mb: usize) -> io::Result<Self> {
        let mut cmd = Command::new(path);
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: sem janela de terminal
        let mut child = cmd.spawn()?;
        let stdin = child.stdin.take().expect("stdin em pipe");
        let out = BufReader::new(child.stdout.take().expect("stdout em pipe")).lines();
        let mut engine = Self { _child: child, stdin, out, searching: false };
        let options = format!(
            "setoption name Threads value {threads}\nsetoption name Hash value {hash_mb}\nsetoption name MultiPV value {multi_pv}\nisready"
        );
        tokio::time::timeout(START_TIMEOUT, async {
            engine.send("uci").await?;
            engine.until("uciok").await?;
            engine.send(&options).await?;
            engine.until("readyok").await
        })
        .await
        .map_err(|_| io::Error::other("o motor não respondeu"))??;
        Ok(engine)
    }

    /// Para interromper, basta soltar o futuro: a próxima busca manda parar a que ficou no meio.
    pub async fn analyse(&mut self, fen: &str, depth: u32) -> io::Result<Search> {
        if self.searching {
            self.send("stop").await?;
            self.until("bestmove").await?;
        }
        self.searching = true;
        self.send(&format!("position fen {fen}\ngo depth {depth}")).await?;
        let mut lines: Vec<Line> = Vec::new();
        loop {
            let text = self.next().await?;
            if let Some(rest) = text.strip_prefix("bestmove ") {
                self.searching = false;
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

    /// Motor de mentira: profundidade 99 só responde ao "stop"; profundidade 1 encerra o processo.
    #[cfg(unix)]
    #[tokio::test]
    async fn interrompe_a_busca_e_percebe_a_queda() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("motor-falso-{}", std::process::id()));
        let script = "#!/bin/sh\nwhile read -r l; do case \"$l\" in uci) echo uciok;; isready) echo readyok;; stop) echo 'bestmove a1a1';;\n'go depth 99') ;; 'go depth 1') exit;; go*) echo 'info multipv 1 score cp 7 pv e2e4'; echo 'bestmove e2e4 ponder e7e5';; esac; done\n";
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut engine = Engine::start(&path, 1, 2, 16).await.unwrap();
        std::fs::remove_file(&path).unwrap();

        assert!(tokio::time::timeout(Duration::from_millis(50), engine.analyse("x", 99)).await.is_err());
        let r = engine.analyse("x", 5).await.unwrap();
        assert_eq!((r.bestmove.as_str(), r.lines[0].cp), ("e2e4", Some(7)));
        assert!(engine.analyse("x", 1).await.is_err());
    }
}
