//! Dados salvos: uma tabela SQLite (loja, chave, valor em JSON), em pasta separada da do app atual.
use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    env,
    path::{Path, PathBuf},
};

/// As lojas do app em JavaScript
#[derive(Clone, Copy)]
pub enum Shop {
    Analyses,
    Digests,
    Reports,
    Prefs,
}

impl Shop {
    const fn name(self) -> &'static str {
        match self {
            Self::Analyses => "analyses",
            Self::Digests => "digests",
            Self::Reports => "reports",
            Self::Prefs => "prefs",
        }
    }
}

pub struct Store(Connection);

/// `%APPDATA%\analise-de-partidas-rust` no Windows; `~/.local/share/analise-de-partidas-rust` no Linux
pub fn data_dir() -> PathBuf {
    let base = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(env::home_dir()?.join(".local/share")))
    };
    base.unwrap_or_else(env::temp_dir).join("analise-de-partidas-rust")
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir); // se falhar, a abertura abaixo diz o motivo
        }
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS kv (loja TEXT, chave TEXT, valor TEXT NOT NULL, PRIMARY KEY (loja, chave)) WITHOUT ROWID",
        )?;
        // bancos criados antes de haver limite de análises não têm a data
        if db.prepare("SELECT quando FROM kv LIMIT 0").is_err() {
            db.execute_batch("ALTER TABLE kv ADD COLUMN quando INTEGER NOT NULL DEFAULT 0")?;
        }
        Ok(Self(db))
    }

    /// `None` se não existe ou se foi salvo num formato que esta versão não lê
    pub fn get<T: DeserializeOwned>(&self, shop: Shop, key: &str) -> Result<Option<T>> {
        let json: Option<String> =
            self.0.query_row("SELECT valor FROM kv WHERE loja = ?1 AND chave = ?2", [shop.name(), key], |r| r.get(0)).optional()?;
        Ok(json.and_then(|j| serde_json::from_str(&j).ok()))
    }

    pub fn put(&self, shop: Shop, key: &str, value: &impl Serialize) -> Result<()> {
        let json = serde_json::to_string(value).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
        self.0.execute(
            "INSERT OR REPLACE INTO kv (loja, chave, valor, quando) VALUES (?1, ?2, ?3, unixepoch())",
            params![shop.name(), key, json],
        )?;
        Ok(())
    }

    pub fn delete(&self, shop: Shop, key: &str) -> Result<()> {
        self.0.execute("DELETE FROM kv WHERE loja = ?1 AND chave = ?2", [shop.name(), key])?;
        Ok(())
    }

    pub fn keys(&self, shop: Shop) -> Result<Vec<String>> {
        self.0.prepare("SELECT chave FROM kv WHERE loja = ?1 ORDER BY chave")?.query_map([shop.name()], |r| r.get(0))?.collect()
    }

    /// Quantos itens a loja tem e quantos bytes eles ocupam
    pub fn usage(&self, shop: Shop) -> Result<(usize, u64)> {
        self.0.query_row("SELECT COUNT(*), COALESCE(SUM(octet_length(valor)), 0) FROM kv WHERE loja = ?1", [shop.name()], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
    }

    /// Fica só com os `keep` mais novos e devolve as chaves apagadas
    pub fn trim(&self, shop: Shop, keep: u32) -> Result<Vec<String>> {
        self.0
            .prepare(
                "DELETE FROM kv WHERE loja = ?1 AND chave IN (
                    SELECT chave FROM kv WHERE loja = ?1 ORDER BY quando DESC LIMIT -1 OFFSET ?2) RETURNING chave",
            )?
            .query_map(params![shop.name(), keep], |r| r.get(0))?
            .collect()
    }

    /// Esvazia a loja e devolve o espaço ao disco
    pub fn clear(&self, shop: Shop) -> Result<()> {
        self.0.execute("DELETE FROM kv WHERE loja = ?1", [shop.name()])?;
        self.0.execute_batch("VACUUM")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_le_troca_e_apaga_por_loja() {
        let s = Store::open(Path::new(":memory:")).unwrap();
        s.put(Shop::Analyses, "a", &[1, 2]).unwrap();
        s.put(Shop::Analyses, "a", &[3]).unwrap();
        s.put(Shop::Prefs, "a", &"x").unwrap();
        assert_eq!(s.get::<Vec<i32>>(Shop::Analyses, "a").unwrap(), Some(vec![3]));
        assert_eq!(s.get::<Vec<i32>>(Shop::Prefs, "a").unwrap(), None);
        s.delete(Shop::Analyses, "a").unwrap();
        assert!(s.keys(Shop::Analyses).unwrap().is_empty());
        assert_eq!(s.keys(Shop::Prefs).unwrap(), ["a"]);
    }

    #[test]
    fn limite_apaga_as_mais_antigas() {
        let s = Store::open(Path::new(":memory:")).unwrap();
        for (i, key) in ["velha", "nova", "media"].into_iter().enumerate() {
            s.put(Shop::Analyses, key, &"1234").unwrap();
            s.0.execute("UPDATE kv SET quando = ?1 WHERE chave = ?2", params![[1, 3, 2][i], key]).unwrap();
        }
        s.put(Shop::Digests, "perfil", &1).unwrap();
        assert_eq!(s.usage(Shop::Analyses).unwrap(), (3, 18));
        assert!(s.trim(Shop::Analyses, 3).unwrap().is_empty());
        assert_eq!(s.trim(Shop::Analyses, 1).unwrap().len(), 2);
        assert_eq!(s.keys(Shop::Analyses).unwrap(), ["nova"]);
        s.clear(Shop::Analyses).unwrap();
        assert_eq!((s.usage(Shop::Analyses).unwrap(), s.keys(Shop::Digests).unwrap().len()), ((0, 0), 1));
    }
}
