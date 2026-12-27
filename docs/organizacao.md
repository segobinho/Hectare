# Organização do projeto

Cada função do Hectare tem uma pasta com sua lógica, tela, testes e documentação.

Um teste automático, em `shared/testkit`, confere as regras de pastas e de dependências.

## Pastas e quando cada uma nasce

Se a pasta ainda não tem conteúdo, ela não existe.

| Pasta | O que guarda | Etapa |
| --- | --- | --- |
| `apps/desktop` | abre a janela e junta as telas | 9 |
| `apps/cli` | comandos do terminal | 2 |
| `features/scan` | escolher o disco, varrer e acompanhar mudanças | 2, 4 e 9 |
| `features/explore` | tabela e tela de exploração | 9 e 10 |
| `features/analyze` | busca, maiores arquivos, tipos e idade | 11 |
| `features/cleanup` | Lixeira e exclusão | 12 |
| `features/compare` | salvar e comparar datas | 14 |
| `shared/core` | árvore de arquivos e somas | 0 e 1 |
| `shared/viz` | posições e cores dos gráficos | 7 |
| `shared/charts` | treemap e sunburst na janela | 10 e 14 |
| `shared/exporter` | botão de exportar das listas | 14 |
| `shared/testkit` | teste das regras de pastas e gerador de dados | 0 e 1 |
| `shared/design` | guia visual na Etapa 8, código na 9 | 8 e 9 |
| `shared/session` | árvore aberta, pasta atual e seleção | 9 |
| `docs` | só o que vale para o projeto inteiro | 0 |

## Por dentro de uma fatia

A fatia de limpeza é um bom exemplo:

```
features/cleanup/
├── README.md                  o que faz, regras e decisões
├── docs/
│   ├── telas.md               telas aprovadas
│   └── caminhos-protegidos.md
├── logic/                     hectare-ops, sem interface
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs             só o que as outras partes podem usar
│       ├── plan.rs            o que será apagado
│       ├── plan/tests.rs      testes de plan.rs
│       ├── protect.rs         lugares que não podem ser apagados
│       ├── protect/           regras de cada sistema e testes
│       └── ...
└── ui/                        hectare-ops-ui, com GPUI
    ├── Cargo.toml
    ├── locales/               textos em português e inglês
    └── src/
        ├── lib.rs
        ├── cleaner.rs         em que ponto a limpeza está
        ├── cleaner/tests.rs   cliques e teclado simulados
        ├── confirm.rs         confirmação
        └── ...
```

**Como uma ação percorre a fatia:**

1. Você adiciona arquivos. A lista fica em `shared/session`.
2. `cleaner.rs` mostra a lista e pede um plano à lógica.
3. `plan.rs` monta o plano e `protect.rs` barra o que é protegido.
4. `confirm.rs` mostra o resultado e espera a sua confirmação.
5. A lógica confere cada item de novo, apaga ou envia à Lixeira e devolve o que saiu e o que ficou.
6. A tela atualiza a árvore em `shared/session`, e as outras telas mudam junto.

## Quem pode usar o quê

| De | Pode depender de | Não pode |
| --- | --- | --- |
| Lógica de uma fatia | `shared/core` e outra lógica da mesma fatia | outra fatia, telas, GPUI |
| Tela de uma fatia | lógica da mesma fatia, `shared` e GPUI | outra fatia |
| `shared` | outras pastas de `shared` | qualquer fatia |
| `apps` | tudo; `cli` não usa telas nem GPUI | ter regra própria |

Em `shared`, só `charts`, `design`, `exporter` e `session` podem usar o GPUI. Quem não pode usá-lo também não depende de um crate que pode. `testkit` só aparece como dependência de teste.

Quando duas fatias precisam da mesma coisa, ela sobe para `shared`, com justificativa no plano da etapa. Não existe pasta `utils`: tudo recebe o nome do que faz.

## Testes

| Tipo | Onde fica |
| --- | --- |
| Unidade e propriedades | ao lado do arquivo: `protect.rs` e `protect/tests.rs` |
| Integração | `tests/` do próprio crate |
| Desempenho | `benches/` do próprio crate |
| Fuzzing | `fuzz/` do próprio crate |
| Telas | `tests/` da pasta `ui/` da fatia, ou ao lado do arquivo quando o teste precisa do estado interno |
| Regras de pastas | `shared/testkit/tests/architecture.rs` |
| Textos e valores soltos nas telas | `shared/testkit/tests/screens.rs` |

O nome do teste diz o comportamento esperado, como `blocks_windows_folder_in_any_case`.

## Documentação

- **`README.md` da fatia:** o que ela faz e por quê. É o primeiro arquivo a ler.
- **Comentários de documentação:** toda função pública explica o uso e os erros possíveis. O compilador avisa quando falta.
- **`docs/` da fatia:** telas aprovadas e assuntos longos.
- **`docs/decisoes/` da raiz:** só decisões que afetam várias fatias, uma por arquivo, numeradas.

Mudança de comportamento e atualização do README entram no mesmo commit.

**Modelo de `README.md`:**

```
# Nome da função

O que ela faz para quem usa, em duas ou três frases.

## Regras
O que sempre precisa ser verdade.

## Como funciona
As partes principais e o caminho dos dados.

## Decisões
O que foi escolhido, o que foi descartado e por quê.

## Como testar
Comandos e casos importantes.

## Limites conhecidos
O que ainda não faz.
```

## Nomes, tamanho e commits

- **Código e pastas** em inglês. **Documentação e commits** em português.
- **Crates** começam com `hectare-`. Os de tela terminam em `-ui`.
- **Arquivos** com mais de 400 linhas, sem contar testes, são revistos para divisão. É um alerta, não uma proibição.
- **Commits** dizem a fatia e a mudança, como `cleanup: bloqueia a pasta do Windows`.
- **Branches** com nomes neutros, como `etapa-1-arvore`. Os temporários de teste começam com `validacao/`.
