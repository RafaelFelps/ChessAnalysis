# Análise de Partidas (chess.com / Lichess + Stockfish)

Ferramenta local para analisar suas partidas do chess.com ou do Lichess lance a lance.

## Como usar

### App para Windows

Instale com `AnaliseDePartidas-Setup-<versão>.exe` (cria atalho na área de trabalho e no menu Iniciar) ou use `AnaliseDePartidas-Portatil-<versão>.exe`, que roda sem instalar. O portátil se descompacta a cada abertura e leva uns 20 segundos para mostrar a janela; enquanto isso aparece um aviso na tela. Os dois ficam na pasta `dist/` depois de gerar o build.

> O executável não é assinado, então o Windows pode mostrar "O Windows protegeu o computador". Clique em **Mais informações → Executar assim mesmo**.

### App para Linux

Dois arquivos para computadores de 64 bits (x86_64), na [Release mais recente](https://github.com/RafaelFelps/ChessAnalysis/releases/latest):

- `AnaliseDePartidas-Linux-<versão>.AppImage`: roda sem instalar, em qualquer distribuição. Dê permissão de execução e abra:

  ```bash
  chmod +x AnaliseDePartidas-Linux-*.AppImage
  ./AnaliseDePartidas-Linux-*.AppImage
  ```

- `AnaliseDePartidas-Linux-<versão>.deb`: instala no Ubuntu, Debian, Mint e derivados, com atalho no menu de aplicativos:

  ```bash
  sudo apt install ./AnaliseDePartidas-Linux-*.deb
  ```

### Gerar os executáveis

No Windows:

```bash
npm.cmd install
npm.cmd run dist
```

No Linux:

```bash
npm install
npm run dist:linux
```

#### Atualizações

Na página inicial do app há o botão **Verificar atualizações**. Ele compara a versão instalada com a última Release do GitHub e, se houver uma nova, baixa o instalador e o executa em modo silencioso; o app fecha e abre de novo já atualizado. Na versão portátil e no Linux o botão abre a página da Release no navegador.

Para publicar uma versão nova:

1. Aumente `version` no `package.json` (ex.: `1.2.0`).
2. Leve a mudança para a `main`.
3. O workflow `Release` do GitHub Actions gera os executáveis e cria a tag e a Release com eles. Se a versão já tiver Release, ele não faz nada.

Para abrir o app sem gerar o instalador: `npm.cmd run app`. Dentro do app, F12 abre as ferramentas de desenvolvedor e F5 recarrega.

### No navegador

Dê dois cliques em `iniciar.bat` (instala as dependências na primeira vez, sobe o servidor e abre o navegador).

Ou pelo terminal:

```bash
node server.js
```

> No PowerShell, `npm start` pode falhar com "running scripts is disabled on this system". Use `npm.cmd start` ou `node server.js`.

Abra http://localhost:5173. No app ou no navegador, escolha o site (chess.com ou Lichess), digite seu nick, escolha a partida e aguarde a análise.

## O que ela faz

- Busca suas partidas pelas APIs públicas do chess.com e do Lichess (filtro por ritmo, carrega partidas mais antigas). O botão **Atualizar** busca as partidas novas sem refazer a busca; as mais recentes do chess.com podem demorar para aparecer, porque o site às vezes entrega uma cópia antiga da lista.
- Mantém a análise em segundo plano: dá para trocar de aba ou abrir outra partida, e uma faixa no topo mostra o andamento e avisa quando fica pronta.
- Mostra a precisão oficial do site ao lado da nossa, quando a partida já foi analisada lá.
- Analisa cada posição com o **Stockfish 19** rodando no navegador (WebAssembly), com opção de usar o 18 ou o 17.1.
- Classifica cada lance: Brilhante, Ótimo lance, Melhor, Excelente, Bom, Forçado, Imprecisão, Erro, Chance perdida e Capivarada.
- Calcula a precisão de cada jogador (no geral e por fase: abertura, meio-jogo e final).
- Gera um resumo com o ponto de virada, onde você errou, o que fez bem, dicas de treino e momentos-chave clicáveis.
- Usa o relógio do PGN para detectar erros com pouco tempo, lances impulsivos e derrotas por tempo.
- Aba **Lances** com todos os lances, o ícone de cada peça e quanto tempo cada um levou.
- Estima o rating de cada jogador pela precisão da partida, partindo do rating real.
- Botão **Analisar novamente** para refazer a análise com outro motor ou profundidade.

## Análise de perfil

A aba **Perfil** analisa de uma vez as suas últimas 50, 100 ou 300 partidas, só nos ritmos que você marcar (os que você já jogou aparecem com a quantidade de partidas). O relatório tem cinco partes:

- **Derrotas**: por que você perdeu, com cada derrota em uma causa só (no tempo com posição ganha, posição ganha entregue, erro grave em jogo equilibrado, abertura…). Clique numa causa para ver as partidas e abrir a análise no lance decisivo.
- **Erros repetidos**: os tipos de erro do mais frequente ao menos frequente, com quantas derrotas cada um decidiu, o mesmo lance ruim repetido na mesma posição e os lances que mais dão errado.
- **Estilo de jogo**: ataque, simplificação, ritmo e roque comparados com a média de jogadores do mesmo ritmo, conversão de vantagem, precisão por fase e aberturas.
- **Plano de 30 dias**: três focos escolhidos pelo que mais custou partidas, com tarefas e um puzzle por dia. O que você marca fica salvo. **Apagar análise** (no relatório ou em "Análises salvas") remove o relatório, o plano e o progresso dos puzzles.
- **Puzzles**: até 30 posições em que você errou, conferidas com busca mais funda para ter resposta clara.

Critérios: posição ganha é 75% ou mais de chance de vitória; erro grave é perder 10 pontos ou mais; lance decisivo é o último erro grave cometido quando ainda havia 40% ou mais de chance.

A análise usa vários Stockfish 19 Lite em paralelo. Abrir uma partida pelo relatório é imediato: ela usa a avaliação já feita, e **Analisar novamente** refaz com o motor do topo. Análises completas também ficam guardadas e reabrem na hora. As partidas analisadas ficam salvas neste computador, então dá para parar e continuar, e a análise seguinte só avalia as partidas novas. A média de estilo foi calculada com partidas da [base pública do Lichess](https://database.lichess.org/) (CC0).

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

## Tabuleiro

- **Testar novas linhas**: arraste uma peça (ou clique nela e depois no destino) para jogar outro lance a partir de qualquer posição da partida. Só lances legais são aceitos; se o lance for inválido, a peça simplesmente volta para a casa de origem. Na promoção você escolhe a peça.
  - O lance abre uma **variante**, mostrada na aba **Lances** logo abaixo do lance que ela substitui, como no chess.com (ex.: `2… f6 3. h3 h5`). Cada lance dela é avaliado pelo Stockfish e recebe a mesma classificação da revisão (Melhor, Erro, Capivarada…), com barra de avaliação, seta do melhor lance e a melhor linha.
  - As variantes ficam salvas enquanto a partida está aberta: dá para criar várias a partir do mesmo lance e jogar outro lance no meio de uma variante abre uma sub-variante recuada dentro dela. Clique em qualquer lance da lista para ir até ele; ◀/▶ (ou as setas do teclado) andam dentro da variante. **Voltar à partida** (ou Esc) retorna ao lance de origem e **Apagar** (ou o × ao passar o mouse na variante) remove a variante. Jogar o mesmo lance da partida apenas avança na partida.
  - Funciona mesmo enquanto a partida ainda está sendo analisada (as buscas dividem o mesmo motor).
- **Animação** das peças com velocidade configurável no topo (Desligada, Rápida, Normal, Lenta, Muito lenta).
- **Setas**: botão direito + arrastar de uma casa a outra. Botão direito numa casa a marca com um círculo. Repetir remove.
- **Cores**: laranja (padrão), Shift = vermelho, Ctrl = azul, Alt = verde.
- Clique esquerdo no tabuleiro limpa as marcações.
- As marcações ficam salvas por lance enquanto a partida está aberta.

## Motores

| Opção | Observação |
|---|---|
| Stockfish 19 · multi-thread (padrão) | Usa vários núcleos. Se o navegador não suportar, cai sozinho para 1 thread. |
| Stockfish 19 · 1 thread | Rede neural completa (~94 MB, carregada do disco local). |
| Stockfish 19 Lite | Bem mais leve, um pouco mais fraco. |
| Stockfish 18 · multi-thread | Versão anterior, com a rede neural completa. Se o navegador não suportar vários núcleos, cai para o 18 Lite. |
| Stockfish 18 Lite | Versão anterior, mais leve. |
| Stockfish 17.1 / 17.1 Lite | Versões mais antigas, em 1 thread. |

O motor e a profundidade em uso aparecem na barra de progresso da análise. As preferências ficam salvas no navegador.

## Créditos

- Motor: [Stockfish](https://stockfishchess.org/) via [stockfish.js](https://github.com/nmrugg/stockfish.js) (GPLv3), instalado pelo npm.
- Regras e PGN: [chess.js](https://github.com/jhlywa/chess.js).
- Peças: conjunto *cburnett* de Colin M.L. Burnett (CC BY-SA 3.0), via [Lichess](https://github.com/lichess-org/lila).
- Precisão: fórmula pública do [Lichess](https://lichess.org/page/accuracy).
