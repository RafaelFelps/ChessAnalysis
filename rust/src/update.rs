//! Atualização: compara com a última Release do GitHub. No app instalado no Windows, baixa o instalador e o executa.
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use std::{env, fs, io::Write, process::Command, time::Duration};

pub const RELEASES: &str = "https://github.com/RafaelFelps/ChessAnalysis/releases/latest";
const LATEST: &str = "https://api.github.com/repos/RafaelFelps/ChessAnalysis/releases/latest";

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

impl Release {
    pub fn version(&self) -> &str {
        self.tag_name.trim_start_matches('v')
    }

    fn setup(&self) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name.contains("-Setup-") && a.name.ends_with(".exe"))
    }

    /// O portátil e o Linux não têm instalação para substituir: abrem a página da Release
    pub fn can_install(&self) -> bool {
        cfg!(windows) && self.setup().is_some() && env::current_exe().is_ok_and(|exe| exe.with_file_name("Desinstalar.exe").exists())
    }
}

/// "1.2.10" vem depois de "1.2.9"
fn parts(version: &str) -> Vec<u32> {
    version.split('-').next().unwrap_or_default().split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

fn client() -> Result<Client, String> {
    // sem limite para o download inteiro, só para a falta de resposta
    let client = Client::builder()
        .user_agent("ChessAnalysis-updater")
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60));
    client.build().map_err(|e| e.to_string())
}

/// A versão mais nova, ou `None` se esta já for a última
pub async fn check() -> Result<Option<Release>, String> {
    let offline = |_| "Não foi possível falar com o GitHub. Confira a internet e tente de novo.".to_string();
    let r = client()?.get(LATEST).header("Accept", "application/vnd.github+json").send().await.map_err(offline)?;
    match r.status() {
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            return Err("O GitHub limitou as consultas. Tente de novo em alguns minutos.".into());
        }
        s if !s.is_success() => return Err(format!("Erro {} ao consultar o GitHub.", s.as_u16())),
        _ => {}
    }
    let body = r.text().await.map_err(offline)?;
    let release: Release = serde_json::from_str(&body).map_err(|_| "O GitHub mandou uma resposta inesperada.".to_string())?;
    Ok((parts(release.version()) > parts(env!("CARGO_PKG_VERSION"))).then_some(release))
}

/// Baixa o instalador, abre em modo silencioso e fecha o app, que reabre atualizado. Só volta se algo falhar.
pub async fn install(release: &Release, mut progress: impl FnMut(u64)) -> Result<(), String> {
    let setup = release.setup().ok_or("Esta versão não tem instalador.")?;
    let failed = |e: &dyn std::fmt::Display| format!("Não foi possível baixar a atualização: {e}");
    let mut r = client()?.get(&setup.browser_download_url).send().await.and_then(|r| r.error_for_status()).map_err(|e| failed(&e))?;
    let dir = env::temp_dir().join(format!("analise-de-partidas-{}", release.version()));
    fs::create_dir_all(&dir).map_err(|e| failed(&e))?;
    let path = dir.join("AnaliseDePartidas-Setup.exe");
    let mut file = fs::File::create(&path).map_err(|e| failed(&e))?;
    let mut received = 0;
    while let Some(chunk) = r.chunk().await.map_err(|e| failed(&e))? {
        file.write_all(&chunk).map_err(|e| failed(&e))?;
        received += chunk.len() as u64;
        progress(received * 100 / setup.size.max(1));
    }
    drop(file);
    if received != setup.size {
        return Err("O download foi interrompido. Tente de novo.".into());
    }
    Command::new(&path).args(["/S", "--force-run"]).spawn().map_err(|e| failed(&e))?;
    // fecha para o instalador poder trocar os arquivos
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::parts;

    #[test]
    fn compara_versoes_numero_a_numero() {
        assert!(parts("1.2.10") > parts("1.2.9"));
        assert!(parts("2.0.1") > parts("2.0.0"));
        assert!(parts("2.0.0") > parts("1.7.0"));
        assert_eq!(parts("2.0.0-alpha.2"), parts("2.0.0"));
    }
}
