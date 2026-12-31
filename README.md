# Análise de Partidas (chess.com / Lichess + Stockfish)

Aplicativo para Windows e Linux que analisa suas partidas do chess.com ou do Lichess lance a lance, mostra o que mais custa pontos no seu jogo e monta um plano de treino. Escrito em Rust, com o Stockfish 19 rodando no seu computador.

> A versão 1.x, em JavaScript e Electron, está na branch [`legacy`](https://github.com/RafaelFelps/ChessAnalysis/tree/legacy).

## Instalar

Baixe na [Release mais recente](https://github.com/RafaelFelps/ChessAnalysis/releases/latest). O Stockfish já vem junto.

### Windows

- `AnaliseDePartidas-Setup-<versão>.exe`: instala e cria os atalhos na área de trabalho e no menu Iniciar.
- `AnaliseDePartidas-Portatil-<versão>.exe`: roda sem instalar.

O executável não é assinado, então o Windows pode mostrar "O Windows protegeu o computador". Clique em **Mais informações → Executar assim mesmo**. O app usa o Microsoft Edge WebView2, que já vem no Windows 11 e na maioria dos Windows 10; se faltar, ele oferece a página de download.

### Linux (64 bits)

- `.deb`, para Ubuntu 22.04 ou mais novo, Debian 12 ou mais novo, Mint e derivados:

  ```bash
  sudo apt install ./AnaliseDePartidas-Linux-*.deb
  ```

- `.AppImage`, sem instalar:

  ```bash
  chmod +x AnaliseDePartidas-Linux-*.AppImage
  ./AnaliseDePartidas-Linux-*.AppImage
  ```

### Atualizar

Em **Início**, o botão **Verificar atualizações** compara com a última Release. No app instalado no Windows, ele baixa e instala a versão nova e reabre o app; no portátil e no Linux, abre a página da Release.

**Vindo da 1.x:** o instalador substitui a versão antiga. As análises feitas nela não passam para a 2.0, porque são guardadas em outro formato, mas os arquivos continuam no computador.

## O que ele faz

### Partidas

- Busca suas partidas pelas APIs públicas do chess.com e do Lichess, com filtro por ritmo. O botão **Atualizar** traz as novas; as mais recentes do chess.com podem demorar, porque o site às vezes entrega uma cópia antiga da lista.
- Abre várias partidas em abas e analisa em segundo plano. O botão do meio do mouse fecha a aba.
- Classifica cada lance, calcula a precisão no geral e por fase, estima o rating pela partida e resume o ponto de virada, os erros e o que treinar.
- Usa o relógio da partida para apontar erros com pouco tempo e lances impulsivos.
- Guarda as análises: uma partida já analisada abre na hora.

### Análise de perfil

Analisa de uma vez as suas últimas 50, 100 ou 300 partidas nos ritmos que você marcar:

- **Visão geral**: nota de 0 a 100 com o nível, de onde ela vem, pontos fortes e fracos, evolução do rating e da precisão.
- **Derrotas**: por que você perdeu, com uma causa para cada derrota.
- **Erros repetidos**: os tipos de erro mais comuns e quantas derrotas cada um decidiu.
- **Estilo de jogo**: comparação com a média de jogadores do mesmo ritmo, conversão de vantagem e aberturas.
- **Plano de 7 dias**: um foco, o que mais custou partidas, com tarefas e puzzles. Ao analisar de novo, a evolução é medida só nas partidas novas, não importa quanto tempo passou. Com menos de 5 novas, o plano continua.
- **Puzzles**: até 30 posições em que você errou.

As partidas já analisadas não são refeitas: dá para parar e continuar.

Critérios: posição ganha é 75% ou mais de chance de vitória; erro grave é perder 10 pontos ou mais; lance decisivo é o último erro grave cometido quando ainda havia 40% ou mais de chance.

### Puzzles

Mais de 7 mil puzzles da base do Lichess, por tema e dificuldade, ou perto do seu rating.

### Configurações

Tema claro ou escuro, profundidade da análise (12, 16 ou 20), velocidade das peças e limite de análises guardadas.

## Tabuleiro

- **Testar outras linhas**: arraste uma peça, ou clique nela e no destino, em qualquer posição. A variante aparece na lista de lances e é avaliada pelo Stockfish. O botão direito num lance dela apaga dali em diante.
- **Setas e círculos**: botão direito, arrastando ou numa casa só. Laranja é o padrão; Shift é vermelho, Ctrl é azul e Alt é verde. O clique esquerdo limpa.
- **Teclado**: setas ◀ ▶ andam nos lances, ▲ ▼ vão ao começo e ao fim, X ou F vira o tabuleiro e Esc sai da variante.

## Como os lances são classificados

A avaliação do motor é convertida em chance de vitória (0–100%). A perda de chance causada pelo lance define a classe:

| Perda   | Classe      |
|---------|-------------|
| 0 (lance do motor) | Melhor |
| < 2%    | Excelente   |
| < 5%    | Bom         |
| < 10%   | Imprecisão  |
| < 20%   | Erro        |
| ≥ 20%   | Capivarada  |

- **Brilhante**: o melhor lance (perda ≤ 1%, não forçado) que sacrifica de verdade uma peça (não só peões) e tem uma ideia por trás. Todos os critérios abaixo precisam valer:
  - o material fica 2+ pontos abaixo mesmo depois da resposta do adversário e do seu lance seguinte, ou a peça fica oferecida e o motor confirma que capturá-la é um erro;
  - não é uma troca nem uma peça que já estava perdida (desperado);
  - era necessário: a melhor alternativa segura é bem pior (≥ 5%) ou o sacrifício força mate;
  - a posição não estava já totalmente ganha (> 90%), a não ser que o sacrifício leve a um mate mais rápido, e não fica perdida depois.

  A ferramenta mostra a ideia do sacrifício e a linha do motor que o justifica.
- **Ótimo lance**: o melhor lance quando a 2ª opção é muito pior (≥ 15%), ou seja, o único lance bom.
- **Chance perdida**: o adversário errou e você não aproveitou (perda ≥ 10%).

## Desenvolver

Precisa do [Rust](https://rustup.rs/) estável e de um executável do [Stockfish 19](https://stockfishchess.org/download/). No Linux, também de `libwebkit2gtk-4.1-dev` e `libxdo-dev`.

```bash
cd rust
STOCKFISH=/caminho/do/stockfish cargo run
cargo test
```

As classes do Tailwind ficam em `rust/tailwind.css`; depois de usar uma nova, gere `rust/assets/app.css` de novo com o Tailwind CLI 4. O planejamento está em `specs/001-port-rust/`.

### Publicar uma versão

1. Aumente `version` no `rust/Cargo.toml`.
2. Leve a mudança para a `main`.
3. O workflow `Release` testa, gera os pacotes do Windows e do Linux e cria a Release. Se a versão já tiver Release, ele só testa.

Para gerar os pacotes sem publicar, use **Run workflow** em outra branch.

## Créditos e licença

O código é [GPL-3.0](LICENSE), exigida pelo Stockfish e pela shakmaty.

- Motor: [Stockfish](https://stockfishchess.org/) (GPL-3.0).
- Regras e PGN: [shakmaty](https://github.com/niklasf/shakmaty) e pgn-reader (GPL-3.0).
- Tela: [Dioxus](https://dioxuslabs.com/) com componentes do [RustUI](https://github.com/rust-ui/ui).
- Puzzles e médias de estilo: [base pública do Lichess](https://database.lichess.org/) (CC0).
- Peças: conjunto *cburnett* de Colin M.L. Burnett (CC BY-SA 3.0), via [Lichess](https://github.com/lichess-org/lila).
- Precisão: fórmula pública do [Lichess](https://lichess.org/page/accuracy).
