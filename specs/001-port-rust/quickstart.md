# Quickstart: como validar

## Preparo
- Rust estável. No Linux, também `libwebkit2gtk-4.1-dev` e `libxdo-dev`.
- Stockfish 19 ao lado do executável ou indicado em `STOCKFISH`.

## Verificações
| O que | Como | Esperado |
|---|---|---|
| Cálculo igual ao atual | `cd rust && cargo test` | Todos passam, sem diferença nos arquivos de comparação |
| Qualidade | `cargo clippy -- -D warnings` | Sem avisos |
| App | `cargo run` | Janela abre na tela de busca |
| Tempo do perfil (SC-002) | 50 partidas, profundidade 12, nas duas versões, no mesmo computador | Nova igual ou mais rápida. Medido em 31/12/2026 no Linux, 4 núcleos, mesmo jogador: cerca de 35 s em Rust (18 s nas partidas), 53 s na atual (32 s nas partidas) |
| Abertura (SC-003) | Segunda abertura do portátil | Janela em até 5 segundos |
| Importação (SC-005) | Cópia dos dados do Rafael, nunca os originais | Relatórios e progresso iguais |

## Roteiro no portátil (Windows)
1. Buscar um nick em cada site e abrir uma partida.
2. Trocar de aba durante a análise e voltar pela aba da partida.
3. Criar variante, subvariante, setas e círculos.
4. Analisar 50 partidas no perfil, parar, continuar e resolver um puzzle.
5. Fechar, reabrir e conferir o que ficou salvo.
