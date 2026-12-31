# Research: Port do app para Rust

Medições feitas em 30/12/2026 com um protótipo descartável, num Linux de 4 núcleos. Ele não faz parte da branch.

## 1. Qual é o "RustUI"

- **Decision**: [rust-ui/ui](https://github.com/rust-ui/ui), licença MIT, na versão para Dioxus 0.7.
- **Rationale**: é o projeto ativo com esse nome (rust-ui.com), no estilo do shadcn. Os componentes são copiados para dentro do projeto, então não há dependência que possa sumir ou mudar sozinha. O autor o descreve como inicial e experimental; copiar o código reduz esse risco.
- **Alternatives considered**: a edição do mesmo projeto para Leptos, que exigiria também o Tauri e dois programas em Rust (tela em WebAssembly e parte nativa); [algoscienceacademy/RustUI](https://github.com/algoscienceacademy/RustUI), sem atualização desde junho de 2025.

## 2. Janela e interface

- **Decision**: [Dioxus](https://dioxuslabs.com/) 0.7 desktop, um único programa em Rust. A tela usa o componente web do sistema: WebView2 no Windows e WebKitGTK no Linux.
- **Rationale**: é o que o RustUI atual usa. O protótipo abriu janela, tabuleiro, botões, abas e cartões do RustUI, aceitou lances com o mouse e mostrou a avaliação do motor. O programa sem o motor ficou com 6 MB no Linux; com o motor (99 MB), cerca de 105 MB, ou perto de 80 MB comprimido, e também compila para Windows. Ainda falta abri-lo num Windows de verdade.
- **Alternatives considered**: interface sem componente web (egui, iced, Slint), incompatível com o RustUI; versões 0.8 do Dioxus, ainda em teste.

## 3. Motor

- **Decision**: Stockfish 19 oficial, nativo, em processo separado.
- **Rationale**: desde a versão 19 há um [binário universal](https://stockfishchess.org/blog/2026/stockfish-19/) que escolhe sozinho o melhor código para o processador. O completo nativo foi mais rápido que o Lite em WebAssembly, então o Lite perde a razão de existir.

| Média por posição, 1 thread | Prof. 12, 1 linha | Prof. 16, 2 linhas |
|---|---|---|
| Nativo 19 completo | 27 ms | 467 ms |
| Atual 19 Lite (usado no perfil) | 66 ms | 767 ms |
| Atual 19 completo | 56 ms | 950 ms |

  Foram 6 posições e uma compilação própria para AVX2, sem as otimizações do binário oficial. Serve como ordem de grandeza.
- **Alternatives considered**: manter 18 e 17.1. A versão 19 é a primeira com binário universal; as antigas exigem escolher um executável por tipo de processador e somam perto de 100 MB cada, pela rede neural embutida. O Rafael escolheu manter só o 19. O 19 Lite existe apenas no pacote stockfish.js, para WebAssembly.

## 4. Regras do xadrez e PGN

- **Decision**: [shakmaty](https://crates.io/crates/shakmaty) para regras, SAN, UCI e FEN, e [pgn-reader](https://crates.io/crates/pgn-reader) para PGN.
- **Rationale**: são mantidas pelo autor de partes do Lichess e evitam escrever regras à mão.
- **Consequência**: as duas são GPL-3.0-or-later. O programa em Rust passa a ser GPL-3.0. O repositório já é público e o app já distribui o Stockfish, também GPL, mas hoje o `package.json` diz ISC.
- **Alternatives considered**: `cozy-chess` (MIT), sem SAN nem PGN e sem versão nova desde 2024.

## 5. Dados salvos

- **Decision**: SQLite com uma tabela `(loja, chave, valor)`, valor em JSON, na pasta de dados do usuário.
- **Rationale**: repete o desenho atual do IndexedDB, grava de forma segura e aceita qualquer chave.
- **Alternatives considered**: arquivos JSON soltos, que exigiriam nomes seguros e gravação atômica à mão.

## 6. Trazer os dados da versão atual

- **Decision**: a última versão em Electron ganha a gravação de um arquivo `dados.json` com tudo o que está salvo; a versão em Rust lê esse arquivo uma vez.
- **Rationale**: o armazenamento do Electron usa um formato interno do Chromium, sem leitor confiável em Rust.
- **Alternatives considered**: ler esse formato direto (frágil); não trazer nada (perde plano e puzzles).

## 7. Consultas à internet

- **Decision**: `reqwest` com TLS em Rust. O servidor local interno deixa de existir, e com ele o problema da porta 51730.

## 8. Instaladores

- **Decision**: `dx bundle` gera NSIS, .deb e AppImage. O portátil é um executável único com o motor embutido, extraído uma vez para a pasta de dados e conferido por hash.
- **Rationale**: extrair só na primeira abertura elimina a espera de 20 segundos a cada uso.
- **Risco**: antivírus podem estranhar um executável que grava outro, e o app não é assinado. Se acontecer no teste, o portátil vira um .zip com os dois arquivos.
- **Risco**: AppImage com WebKitGTK costuma variar entre distribuições. Será testado antes de prometer; o .deb é o caminho garantido no Linux.

## 9. Estilo

- **Decision**: Tailwind 4, exigido pelo RustUI, com as cores atuais nos tokens. O CSS gerado fica no repositório, então compilar o app não exige Node.

## 10. ponytail

- **Decision**: [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) 5.4.0, MIT. Só as instruções `ponytail` e `ponytail-review` foram copiadas para `.claude/skills/`; os scripts automáticos do plugin ficaram de fora.
