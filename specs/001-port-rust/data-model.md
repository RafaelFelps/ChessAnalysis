# Data Model

Valores em JSON, com os nomes de campo do app atual, para a importação ser direta.

## Partida (`Game`)
- `platform`: `chesscom` ou `lichess`
- `url`: identifica a partida
- `pgn`: obrigatório; partidas sem ele são ignoradas
- `time_class`: `bullet`, `blitz`, `rapid`, `classical` ou `daily`
- `time_control`, `end_time` (segundos), `white` e `black` (`username`, `rating`, `result`)
- `accuracies`, `openingName`, `termination`: opcionais

## Lance (`Ply`)
- `index`, `san`, `uci`, `color`, `piece`, `captured`, `promotion`, `fenBefore`, `fenAfter`, `moveNumber`
- `phase`: `opening`, `middlegame` ou `endgame`
- `clock`, `timeSpent`: vazios se o PGN não tiver um relógio por lance
- `cls`: uma das dez classes; vazio até a avaliação

## Avaliação (`Eval`)
- `cp` ou `mate`, do ponto de vista das brancas; `win` de 0 a 100; `best`; `lines` com até 8 lances ao salvar
- `terminal`: verdadeiro em mate ou empate, sem linhas

## Variante (`Line`)
- `id`, `origin` (a posição de onde sai: na partida ou em outra variante), `moves`, `evals`, `idx`
- Apagar uma variante apaga as que saem dela. Vive só enquanto a partida está aberta.

## Análise em fila (`Job`)
- `key` (`url` e nick), `depth`, `done`, `total`, `status`
- `running` passa a `done`, `error` ou `cancelled`. Vários motores ao mesmo tempo; a última partida aberta tem a frente, e as outras usam os motores que sobrarem.

## Armazenamento
Tabela `kv(loja, chave, valor)`, chave primária `(loja, chave)`.

| Loja | Chave | Valor |
|---|---|---|
| `analyses` | `url` | avaliações, brilhantes, motor, profundidade |
| `digests` | versão, profundidade, nick e `url` | resumo de uma partida do perfil |
| `reports` | site, nick e ritmos | relatório, puzzles, plano, progresso |
| `prefs` | nome | profundidade, animação, último site e nicks |

Regras: apagar um relatório remove só os `digests` que nenhum outro usa. Uma análise nova mantém os puzzles resolvidos e recomeça o plano.
