# Feature Specification: Port do app para Rust

**Feature Branch**: `feat/port-rust`

**Created**: 2026-12-30

**Status**: Aguardando aprovação

**Input**: "vamos fazer o port dessa aplicação pra RUST, usando o rustui para os componentes visuais [...] faça tudo isso numa branch separada, vamos testar tudo nela, antes de descontinuar a versao atual"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Analisar uma partida (Priority: P1)

O jogador escolhe o site, digita o nick, vê a lista de partidas, abre uma e recebe a análise lance a
lance com resumo, gráfico, precisão e momentos-chave.

**Why this priority**: é a função principal; sozinha já substitui o uso básico do app.

**Independent Test**: buscar um nick de cada site, abrir uma partida e comparar as telas Resumo e Lances
com as da versão 1.7.0.

**Acceptance Scenarios**:

1. **Given** um nick válido, **When** o jogador busca, **Then** vê perfil, ratings e as partidas mais recentes, com filtro por ritmo, Atualizar e Carregar partidas mais antigas.
2. **Given** uma partida da lista, **When** ela é aberta, **Then** a análise mostra andamento, tempo restante e, ao fim, resumo e classificação de todos os lances.
3. **Given** as mesmas respostas do motor, **When** as duas versões classificam a partida, **Then** classes, precisão, rating estimado e textos são iguais.
4. **Given** um nick inexistente ou falta de internet, **When** o jogador busca, **Then** aparece uma mensagem clara e o app continua utilizável.

---

### User Story 2 - Testar outras linhas no tabuleiro (Priority: P2)

O jogador move peças a partir de qualquer lance, cria variantes avaliadas pelo motor e desenha setas e
marcações.

**Why this priority**: é o que torna a revisão interativa, mas depende da história 1.

**Independent Test**: criar uma variante e uma subvariante, navegar, apagar e voltar à partida.

**Acceptance Scenarios**:

1. **Given** uma posição da partida, **When** o jogador arrasta ou clica numa peça, **Then** só lances legais são aceitos e a promoção pede a peça.
2. **Given** um lance diferente do da partida, **When** ele é jogado, **Then** nasce uma variante logo abaixo do lance que ela substitui, com avaliação e classificação.
3. **Given** o botão direito, com ou sem Shift, Ctrl ou Alt, **When** o jogador arrasta ou clica, **Then** aparecem setas e círculos nas cores atuais, guardados por lance.
4. **Given** as teclas de seta, Home, End, F e Esc, **When** pressionadas, **Then** fazem o mesmo que hoje.

---

### User Story 3 - Continuar em segundo plano e reabrir na hora (Priority: P2)

A análise segue quando o jogador troca de aba ou abre outra partida, com abas de partidas abaixo do topo, como as de um navegador
mostrando o andamento. Análises prontas ficam guardadas.

**Why this priority**: evita espera repetida e foi pedida recentemente.

**Independent Test**: abrir duas partidas, voltar à lista, ver as duas nas abas, fechar o app e reabrir uma delas.

**Acceptance Scenarios**:

1. **Given** uma análise em curso, **When** outra partida é aberta, **Then** a última aberta passa à frente e a anterior espera na fila.
2. **Given** uma análise pronta com o mesmo motor e profundidade, **When** a partida é reaberta, **Then** o resultado aparece sem refazer.
3. **Given** uma análise em curso, **When** o jogador clica em Parar ou no × da aba, **Then** ela é cancelada sem afetar as outras.

---

### User Story 4 - Analisar o perfil (Priority: P3)

O jogador analisa as últimas 50, 100 ou 300 partidas e recebe derrotas, erros repetidos, estilo, plano
de 30 dias e puzzles.

**Why this priority**: é a parte maior e usa tudo o que as anteriores entregam.

**Independent Test**: rodar 50 partidas, parar no meio, continuar, abrir as cinco abas e resolver um puzzle.

**Acceptance Scenarios**:

1. **Given** um nick, os ritmos e a quantidade, **When** a análise termina, **Then** as cinco abas mostram o mesmo conteúdo da versão atual para os mesmos dados.
2. **Given** uma análise interrompida, **When** ela é refeita, **Then** só as partidas que faltam são avaliadas.
3. **Given** um relatório salvo, **When** o app é reaberto, **Then** relatório, dias marcados e puzzles resolvidos continuam lá, e Apagar análise pede confirmação.

---

### User Story 5 - Instalar, atualizar e não perder nada (Priority: P3)

O jogador usa a versão portátil para testar e, depois da troca, recebe a versão nova pelo botão
Verificar atualizações, com relatórios, planos e puzzles preservados.

**Why this priority**: só importa quando as outras histórias estiverem aprovadas.

**Independent Test**: num computador com a versão atual e dados salvos, instalar a nova e conferir os dados.

**Acceptance Scenarios**:

1. **Given** a versão atual instalada, **When** a versão de teste é aberta, **Then** as duas funcionam lado a lado sem mexer uma nos dados da outra.
2. **Given** a troca aprovada, **When** o jogador atualiza pelo app atual, **Then** a versão nova é instalada, abre sozinha e oferece trazer os dados antigos.
3. **Given** uma falha ao trazer os dados, **When** ela acontece, **Then** os dados antigos continuam intactos.

### Edge Cases

- O motor fecha ou não abre: a análise falha com mensagem e o app oferece tentar de novo.
- Partida sem relógio, sem lances ou com menos de 8 lances por lado: segue as regras atuais.
- Partidas que não são de xadrez padrão são ignoradas.
- Limite de consultas dos sites: mensagem atual, sem travar a tela.
- Segunda abertura do app: traz a janela existente para a frente.
- Computador sem o componente de janela do Windows (WebView2): mensagem com o link oficial para instalar.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O app MUST buscar partidas do chess.com e do Lichess pelo nick, com filtros, atualização e paginação.
- **FR-002**: O app MUST avaliar todas as posições e classificar os lances nas dez classes atuais, com os mesmos critérios.
- **FR-003**: O app MUST mostrar resumo, gráfico, precisão geral e por fase, rating estimado, dicas, momentos-chave e tempo por lance.
- **FR-004**: O app MUST permitir mover peças, criar, navegar e apagar variantes e subvariantes avaliadas.
- **FR-005**: O app MUST permitir setas e círculos nas quatro cores, girar o tabuleiro e escolher a velocidade da animação.
- **FR-006**: O app MUST manter uma fila de análises em segundo plano com uma aba por partida aberta abaixo do topo, como num navegador: mostra o andamento, fica visível em todas as telas e só sai quando o jogador a fecha.
- **FR-007**: O app MUST guardar análises completas, relatórios, planos, progresso dos puzzles e preferências.
- **FR-008**: O app MUST gerar o relatório de perfil com as cinco abas atuais.
- **FR-009**: O app MUST oferecer as profundidades atuais (12, 16 e 20; no perfil 10, 12 e 14).
- **FR-010**: O app MUST usar o Stockfish 19 completo. As opções 18, 17.1, Lite e de 1 thread saem (decisão do Rafael em 30/12/2026).
- **FR-011**: O app MUST ter versão portátil e instalador para Windows, e AppImage e .deb para Linux.
- **FR-012**: O botão Verificar atualizações MUST funcionar como hoje em cada tipo de instalação.
- **FR-013**: Na troca, o app MUST trazer relatórios, planos, puzzles, análises e nicks da versão atual.
- **FR-014**: Botões, abas, campos e avisos MUST funcionar pelo teclado e ter nome para leitores de tela.

### Key Entities

- **Partida**: site, endereço, jogadores, ratings, ritmo, resultado e lances com relógio.
- **Análise**: avaliação de cada posição e classe de cada lance, com motor e profundidade usados.
- **Variante**: sequência criada pelo jogador a partir de um lance ou de outra variante.
- **Resumo de partida do perfil**: erros, tempo, estilo e fase decisiva de uma partida.
- **Relatório de perfil**: conjunto de resumos, puzzles, plano e progresso.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Nas partidas de comparação, 100% das classes, precisões e textos são iguais aos da versão atual para as mesmas respostas do motor.
- **SC-002**: No mesmo computador, a análise de perfil de 50 partidas na profundidade 12 leva no máximo o tempo da versão atual.
- **SC-003**: A versão portátil mostra a janela em até 5 segundos a partir da segunda abertura; hoje leva cerca de 20.
- **SC-004**: O arquivo portátil tem no máximo metade do tamanho atual, de 308,7 MB, com um só motor.
- **SC-005**: Depois da troca, 100% dos relatórios e do progresso salvos aparecem na versão nova.
- **SC-006**: O Rafael completa as cinco histórias na versão portátil sem precisar voltar à atual.

## Assumptions

- O visual mantém cores, textos e disposição atuais; o RustUI muda o acabamento de botões, abas, cartões e campos.
- A forma de uso no navegador (`iniciar.bat`) termina na troca; o app passa a ser só de desktop.
- Os números do motor podem variar um pouco entre as versões, porque o motor passa a ser o nativo. A igualdade exigida é a dos cálculos sobre as mesmas respostas.
- A versão em Rust será numerada 2.0.0.
