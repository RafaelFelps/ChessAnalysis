# Contratos externos

## Motor (UCI)
- Entrada: `uci`, `setoption` (`Threads`, `Hash`, `MultiPV`), `isready`, `position fen`, `go depth`, `stop`.
- Saída usada: `info ... multipv N score cp|mate X ... pv ...` e `bestmove`. Linhas `lowerbound` e `upperbound` são ignoradas.
- Fechar o app encerra o motor. Motor que não responde em 30 segundos gera erro.

## chess.com (`https://api.chess.com/pub/`)
- `player/{nick}`, `player/{nick}/stats`, `player/{nick}/games/archives`, `player/{nick}/games/{AAAA}/{MM}`
- Um pedido de mês por vez. 404 significa usuário não encontrado.

## Lichess (`https://lichess.org/api/`)
- `user/{nick}`, `games/user/{nick}` em NDJSON, com os parâmetros atuais. 429 pede espera de um minuto.

## GitHub
- `repos/RafaelFelps/ChessAnalysis/releases/latest`.
- O app atual procura um arquivo com nome `*Setup*.exe` e o executa com `/S --updated --force-run`. O instalador novo MUST manter esse nome, aceitar esses parâmetros, remover a instalação antiga e abrir o app ao terminar.

## `dados.json` (versão atual para a nova)
- `{ "versao": 1, "analyses": {}, "digests": {}, "reports": {}, "prefs": {} }`, com chaves e valores iguais aos do IndexedDB.
- Importação numa única transação: ou entra tudo, ou nada. O arquivo original não é alterado.
