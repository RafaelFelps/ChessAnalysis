# Análise de Partidas Constitution

## Core Principles

### I. Paridade antes de novidade

A versão em Rust MUST fazer tudo o que a versão atual (1.7.0) faz, com os mesmos textos e os mesmos
critérios. Função nova ou removida MUST ter aprovação do Rafael na especificação. Motivo: sem isso não
dá para saber se uma diferença é melhoria ou defeito.

### II. A versão atual continua intocada

Todo o trabalho MUST ficar na branch `feat/port-rust`. A `main`, as Releases e o app instalado MUST
continuar funcionando até o Rafael testar a versão nova e pedir a troca. A versão de teste MUST usar
pasta de dados própria e nunca escrever nos dados da versão atual.

### III. O menor código que resolve (ponytail)

Antes de escrever código, a ordem MUST ser: não precisa existir; já existe no projeto; a biblioteca
padrão faz; uma dependência já instalada faz; só então o mínimo de código. Camadas, opções e
configurações que ninguém pediu MUST NOT entrar. Validação de dados externos, tratamento de erro que
evita perda de dados, segurança e acessibilidade MUST NOT ser cortados.

### IV. Mesma conta, mesmo resultado

Classificação, precisão, rating estimado, resumo, relatório de perfil, plano e puzzles MUST ser
conferidos por testes que comparam a saída em Rust com a do JavaScript atual, para as mesmas partidas
e as mesmas respostas gravadas do motor.

### V. Visual aprovado antes de desenvolvido

Cada tela MUST ser montada e mostrada ao Rafael antes de receber a lógica. Os componentes visuais MUST
vir do RustUI, com as cores do app atual. Barras e indicadores MUST usar o verde do app.

## Restrições

- Textos da interface, comentários e documentos em português do Brasil, sem emojis.
- O motor de xadrez roda em processo separado.
- Windows 10 ou 11 e Linux, ambos de 64 bits.

## Fluxo de trabalho

- A execução das tarefas MUST NOT começar antes de o Rafael aprovar `plan.md` e `tasks.md`.
- Commits seguem conventional commits, com autoria do Rafael e sem coautor.
- O teste final de cada entrega para Windows é feito na versão portátil.
- Cada fase termina com `cargo test` e `cargo clippy` limpos e uma revisão com `ponytail-review`.

## Governance

Esta constituição prevalece sobre as demais práticas do projeto. Mudanças dependem de aprovação do
Rafael e atualizam a versão: maior para remover ou redefinir princípio, menor para acrescentar, correção
para ajuste de texto. Todo plano MUST trazer a conferência dos princípios, e exceções MUST ser
justificadas nele.

**Version**: 1.0.0 | **Ratified**: 2026-12-30 | **Last Amended**: 2026-12-30
