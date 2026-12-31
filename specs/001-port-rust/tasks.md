---
description: "Tarefas do port para Rust"
---

# Tasks: Port do app para Rust

**Input**: documentos em `specs/001-port-rust/`

**Prerequisites**: aprovação do Rafael em `plan.md` e neste arquivo. **Nenhuma tarefa começa antes disso.**

**Tests**: incluídos, por exigência do princípio IV da constituição.

**Regra de escrita**: `ponytail` ativo em toda tarefa; `ponytail-review` ao fim de cada fase.

## Phase 1: Setup

- [X] T001 Criar o pacote em `rust/Cargo.toml`, `rust/src/lib.rs` e `rust/src/main.rs`, com licença GPL-3.0 em `rust/LICENSE`
- [X] T002 [P] Criar `rust/tailwind.css` com as cores atuais nos tokens do RustUI e gerar `rust/assets/app.css`
- [X] T003 [P] Copiar do RustUI para `rust/src/ui/components/` só os componentes usados, com a licença MIT
- [X] T004 [P] Criar `.github/workflows/rust.yml` com testes e clippy em Windows e Linux, só para a branch, sem publicar Release

---

## Phase 2: Foundational

**Purpose**: o cálculo, provado igual ao atual antes de qualquer tela

- [X] T005 Criar `rust/tests/paridade/gerar.mjs`, que roda o JavaScript atual sobre partidas da base CC0 do Lichess, com nicks trocados, e grava respostas do motor e saídas
- [X] T006 Implementar `rust/src/engine.rs`: início, busca, parada, tempo limite e queda do motor, conforme `contracts/externos.md`
- [X] T007 Implementar `rust/src/game.rs`: leitura do PGN, fases, relógio e tempo por lance, conforme `data-model.md` `Ply.phase`, `Ply.clock` e `Ply.timeSpent`
- [X] T008 Implementar `rust/src/analysis.rs`: avaliação, dez classes, precisão, fases e rating estimado, conforme `data-model.md` `Ply.cls`, `Eval.win` e `Eval.terminal`
- [X] T009 [P] Implementar `rust/src/brilliant.rs`
- [X] T010 [P] Implementar `rust/src/insights.rs` com os textos atuais
- [X] T011 Criar `rust/tests/paridade.rs` comparando T007 a T010 com as saídas do JavaScript
- [X] T012 [P] Implementar `rust/src/store.rs` com a tabela e as lojas de `data-model.md`, em pasta própria

**Checkpoint**: `cargo test` prova a igualdade do cálculo

---

## Phase 3: Telas para aprovação

**Purpose**: princípio V. Telas montadas com dados de exemplo, sem lógica

- [X] T013 Montar topo, abas de partidas e tela de busca em `rust/src/ui/search.rs` e `rust/src/ui/game_tabs.rs`
- [X] T014 [P] Montar a lista de partidas em `rust/src/ui/games.rs`
- [X] T015 [P] Montar a tela da partida, abas Resumo e Lances, em `rust/src/ui/review.rs` e `rust/src/ui/moves.rs`
- [X] T016 [P] Montar a aba Perfil e as cinco abas do relatório em `rust/src/ui/profile.rs`
- [X] T017 Enviar ao Rafael as imagens das telas ao lado das atuais
- [X] T051 Deixar mais visível a mudança de cor dos botões ao passar o mouse, em `rust/src/ui/components/button.rs`, e pôr o mesmo fade nas barras do perfil, nas semanas do plano (`rust/src/ui/profile.rs`) e nos lances das variantes (`rust/src/ui/moves.rs`)

**PARADA**: as fases seguintes esperam a aprovação do visual

---

## Phase 4: User Story 1 - Analisar uma partida (P1), primeira versão utilizável

**Goal**: buscar, abrir e receber a análise completa

**Independent Test**: roteiro 1 de `quickstart.md`

- [X] T018 [US1] Implementar `rust/src/sources.rs`: os dois sites, paginação, Atualizar, mensagens de erro, conforme `data-model.md` `Game.platform`, `Game.pgn` e `Game.time_class`
- [X] T019 [US1] Ligar busca, preferências e lista em `rust/src/ui/search.rs` e `rust/src/ui/games.rs`
- [X] T020 [US1] Implementar o tabuleiro em `rust/src/ui/board.rs`: posição, destaque, selo, seta do melhor lance, girar e animação
- [X] T021 [US1] Ligar a análise com andamento, barra de avaliação, Resumo, gráfico e Lances em `rust/src/ui/review.rs` e `rust/src/ui/moves.rs`
- [X] T022 [US1] Navegação por botões e teclado, link da partida e Analisar novamente em `rust/src/ui/review.rs`
- [X] T023 [US1] Instância única e aviso de WebView2 ausente em `rust/src/main.rs`
- [X] T024 [US1] Gerar o portátil de teste com motor embutido em `rust/src/engine.rs` e `.github/workflows/rust.yml`

**Checkpoint**: Rafael testa o portátil no Windows

---

## Phase 5: User Story 2 - Testar outras linhas (P2)

**Goal**: variantes e marcações

**Independent Test**: roteiro 3 de `quickstart.md`

- [X] T025 [US2] Clique, arraste, destinos legais e promoção em `rust/src/ui/board.rs`, com a fluidez conferida pelo Rafael no portátil
- [X] T026 [US2] Árvore de variantes com testes em `rust/src/lines.rs`, conforme `data-model.md` `Line.origin`
- [X] T027 [US2] Avaliar e classificar os lances da variante sem interromper a análise principal em `rust/src/lines.rs`
- [X] T028 [US2] Mostrar, navegar e apagar variantes em `rust/src/ui/moves.rs` e `rust/src/ui/review.rs`
- [X] T029 [US2] Setas e círculos por lance, nas quatro cores, em `rust/src/ui/board.rs`

---

## Phase 6: User Story 3 - Segundo plano e reabertura (P2)

**Goal**: fila de análises e resultados guardados

**Independent Test**: roteiros 2 e 5 de `quickstart.md`

- [X] T030 [US3] Implementar a fila com testes de prioridade e cancelamento em `rust/src/jobs.rs`, conforme `data-model.md` `Job.status`
- [X] T031 [US3] Ligar as abas e as etiquetas da lista em `rust/src/ui/game_tabs.rs` e `rust/src/ui/games.rs`
- [X] T032 [US3] Guardar e reabrir análises completas em `rust/src/store.rs` e `rust/src/ui/review.rs`
- [X] T033 [US3] Voltar do Perfil para a partida que estava aberta em `rust/src/ui/state.rs`

**Checkpoint**: Rafael testa o portátil no Windows

---

## Phase 7: User Story 4 - Perfil (P3)

**Goal**: relatório, plano e puzzles

**Independent Test**: roteiro 4 de `quickstart.md`

- [X] T034 [US4] Vários motores em paralelo e resumo de partida em `rust/src/profile/digest.rs`
- [X] T035 [P] [US4] Portar estilo e médias de referência em `rust/src/profile/style.rs`
- [X] T036 [P] [US4] Portar derrotas, erros repetidos e fases em `rust/src/profile/report.rs`
- [X] T037 [P] [US4] Portar o plano de 30 dias em `rust/src/profile/plan.rs`
- [X] T038 [US4] Portar a criação de puzzles em `rust/src/profile/puzzles.rs`
- [X] T039 [US4] Estender `rust/tests/paridade.rs` a T034 a T038
- [X] T040 [US4] Ligar escolha, andamento, parar, continuar, salvar e apagar em `rust/src/ui/profile.rs`
- [X] T041 [US4] Ligar as cinco abas, abrir partida no lance e resolver puzzles em `rust/src/ui/profile.rs`
- [X] T042 [US4] Medir SC-002 no mesmo computador e registrar em `specs/001-port-rust/quickstart.md`

**Checkpoint**: Rafael testa o portátil no Windows

---

## Ajustes pedidos nos testes das fases 6 e 7

- [X] T052 Trocar a barra superior pelo menu lateral compacto escolhido pelo Rafael, em `rust/src/ui/mod.rs`
- [X] T053 Mostrar a porcentagem nas abas em espera e "Analisada" na lista; análise guardada abre em qualquer profundidade
- [X] T054 Criar Configurações (`rust/src/ui/settings.rs`): profundidade, animação, tamanho, limite e exclusão das análises; as do Perfil não contam
- [X] T055 Perfil: manter a escolha ao parar, mostrar o número da profundidade, trocar "Pontos" por "Aproveitamento", botão para sair e marcas nos puzzles
- [X] T056 Tela Puzzles com a base do Lichess (`rust/src/training.rs`, `rust/ferramentas/puzzles.py`), e tarefas do plano que levam ao tema e se completam sozinhas
- [X] T057 Separar os puzzles do plano da tela Puzzles: cada um guarda o seu puzzle, e os do plano abrem na análise de perfil, com a dificuldade do rating
- [X] T058 Tela Puzzles com seleção antes de começar, dificuldade pelo rating, dica e lista de lances (`rust/src/ui/training.rs`)
- [X] T059 Tema claro e escuro (`rust/tailwind.css`, Configurações) e "Análise de perfil" no menu
- [X] T060 Profundidades 12, 16 e 20 na análise de perfil e aba de partida que fecha com o botão do meio
- [X] T061 Visão geral do perfil, aprovada na prévia: nota de 0 a 100 com níveis, de onde ela vem, rating, precisão, lance mais caro e por onde começar (`rust/src/profile/score.rs`, `rust/src/ui/overview.rs`)
- [X] T062 Ajustes da Visão geral pedidos no teste: badges sem peça, sem pesos nem rodapé, e gráfico de rating que não abre a partida e com o rótulo corrigido
- [X] T063 Trocar o plano de 30 dias por um de 7, com um foco, e medir a evolução só nas partidas novas desde a última análise, em `rust/src/profile/{plan,evolution}.rs` e `rust/src/ui/profile.rs` (pedido do Rafael)

## Phase 8: User Story 5 - Instalar, atualizar e trazer os dados (P3)

**Goal**: troca sem perda

**Independent Test**: instalar sobre a versão atual com uma cópia dos dados

- [X] T043 [US5] Configurar NSIS, .deb e AppImage em `rust/pacotes/`, com os parâmetros de `contracts/externos.md`
- [X] T044 [US5] Implementar Verificar atualizações em `rust/src/update.rs` e na tela Início
- [ ] T045 [US5] Importar `dados.json` numa transação, com teste de falha no meio, em `rust/src/store.rs`
- [ ] T046 [US5] Preparar, em branch própria a partir da `main`, a gravação de `dados.json` na versão atual (`electron/main.js` e `public/js/profile-data.js`)
- [ ] T047 [US5] Testar a troca completa no Windows com cópia dos dados do Rafael

**PARADA**: a troca só acontece com o pedido do Rafael

---

## Phase 9: Polish

- [ ] T048 Conferir SC-001 a SC-006 e o roteiro inteiro de `quickstart.md`
- [X] T049 [P] Atualizar `README.md` para a versão em Rust
- [X] T050 Adaptar `.github/workflows/release.yml` à versão 2.0.0 e remover `electron/`, `public/js/`, `server.js`, `iniciar.bat` e `package.json`, na troca (pedida pelo Rafael em 31/12/2026, sem a importação de T045 e T046)

---

## Dependencies & Execution Order

- Fase 1, depois 2, depois 3. A aprovação do visual libera a 4.
- US2 e US3 dependem de US1 e são independentes entre si. US4 depende de US1 e do armazenamento (T012). US5 depende de todas.
- T007 antes de T008; T008 antes de T009 e T010; T011 fecha a fase 2.

## Parallel Opportunities

- Fase 1: T002, T003 e T004. Fase 2: T009, T010 e T012. Fase 3: T014, T015 e T016. Fase 7: T035, T036 e T037.

## Implementation Strategy

A primeira versão utilizável é a fase 4. Cada história depois dela vira um portátil novo para teste, e o
app atual continua sendo o oficial até a T050.
