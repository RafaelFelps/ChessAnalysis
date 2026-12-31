# Implementation Plan: Port do app para Rust

**Branch**: `feat/port-rust` | **Date**: 2026-12-30 | **Spec**: [spec.md](./spec.md)

**Status**: aguardando aprovação do Rafael. Nenhuma tarefa foi iniciada.

## Summary

Reescrever o app em Rust com as mesmas funções, usando Dioxus e os componentes do RustUI na tela e o
Stockfish nativo no lugar do WebAssembly. O cálculo é portado primeiro e conferido contra o JavaScript;
as telas são mostradas ao Rafael antes de receber a lógica; a versão atual só sai no fim.

## Technical Context

**Language/Version**: Rust estável (1.100), edição 2024

**Primary Dependencies**: dioxus 0.7 (desktop), componentes do rust-ui/ui, tw_merge, shakmaty, pgn-reader, tokio, reqwest, serde_json, rusqlite

**Storage**: SQLite na pasta de dados do usuário

**Testing**: `cargo test`, com arquivos de comparação gerados pelo JavaScript atual

**Target Platform**: Windows 10/11 e Linux, x86_64

**Project Type**: desktop-app

**Performance Goals**: SC-002 e SC-003 da especificação

**Constraints**: `main` e Releases intocadas; portátil com no máximo metade dos 308,7 MB atuais

**Scale/Scope**: cerca de 4.100 linhas de JavaScript de tela e cálculo, 455 de CSS, 4 telas

## Constitution Check

| Princípio | Antes da pesquisa | Depois do desenho |
|---|---|---|
| I. Paridade | Passa | Passa; a saída dos outros motores (FR-010) foi decidida pelo Rafael |
| II. Versão atual intocada | Passa | Passa: código em `rust/`; o `dados.json` só entra na última fase, com aval |
| III. Menor código | Passa | Passa: um só pacote, sem camadas extras, sem servidor interno |
| IV. Mesmo resultado | Passa | Passa: fase 2 cria a comparação antes das telas |
| V. Visual aprovado antes | Passa | Passa: a fase 3 para e espera aprovação |

## Project Structure

### Documentation (this feature)

```text
specs/001-port-rust/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/externos.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
rust/
├── Cargo.toml
├── Dioxus.toml           # instaladores
├── tailwind.css          # cores do app nos tokens do RustUI
├── assets/app.css        # gerado
├── src/
│   ├── main.rs           # janela e instância única
│   ├── lib.rs
│   ├── engine.rs         # Stockfish por UCI          (engine.js)
│   ├── game.rs           # PGN, lances, relógio       (analysis.js)
│   ├── analysis.rs       # classes, precisão, rating  (analysis.js)
│   ├── brilliant.rs      #                            (brilliant.js)
│   ├── insights.rs       #                            (insights.js)
│   ├── sources.rs        # chess.com e Lichess        (sources.js)
│   ├── jobs.rs           # fila                       (jobs.js)
│   ├── store.rs          # SQLite e importação
│   ├── update.rs         #                            (updater.js)
│   ├── profile/          # digest, style, report, plan, puzzles
│   └── ui/
│       ├── components/   # copiados do RustUI
│       ├── board.rs
│       ├── search.rs, games.rs, review.rs, moves.rs, game_tabs.rs
│       └── profile.rs
└── tests/
    ├── paridade.rs
    └── paridade/         # gerar.mjs, partidas e saídas do JavaScript
```

**Structure Decision**: um único pacote em `rust/`, ao lado do app atual, que segue na raiz até a troca.
Os módulos espelham os arquivos JavaScript para facilitar a comparação.

## Fases e pontos de aprovação

| Fase | Entrega | O Rafael decide |
|---|---|---|
| 1 e 2. Base e cálculo | Cálculo em Rust igual ao do JavaScript, provado por teste | Nada |
| 3. Telas | Imagens de todas as telas com o RustUI | **Aprova o visual** |
| 4. História 1 | Portátil que busca e analisa partidas | Testa no Windows |
| 5 e 6. Histórias 2 e 3 | Variantes, setas, segundo plano, análises salvas | Testa no Windows |
| 7. História 4 | Aba Perfil completa | Testa no Windows |
| 8. História 5 | Instaladores, atualização e importação | **Aprova a troca** |

## Riscos

| Risco | Resposta |
|---|---|
| RustUI ainda é experimental | Código copiado para o projeto, só os componentes usados |
| Arrastar peças e animar pela janela web nativa pode ficar menos fluido | Testado no início da fase 5, no Windows; se falhar, um trecho pequeno de JavaScript cuida só do arraste |
| Portátil barrado por antivírus | Trocar por .zip (research, item 8) |
| WebView2 ausente em Windows 10 antigos | Instalador inclui o instalador da Microsoft; portátil mostra o link |
| AppImage instável entre distribuições | .deb como caminho principal no Linux |

## Complexity Tracking

Nenhuma violação da constituição.
