# Busca e análises

Responde perguntas sobre tudo o que foi lido: quais arquivos têm este nome, quais são os maiores, quanto cada tipo ocupa e quanto não muda há tempo.

- `logic/` (`hectare-analyze`) faz as contas e exporta, sem tela. A janela e o terminal usam o mesmo crate.
- `ui/` (`hectare-analyze-ui`) tem as telas Buscar, Maiores, Tipos e Idade.

As telas aprovadas estão em `docs/telas.md`.

## Regras

- Um arquivo aparece se atende a todos os filtros. Pastas e atalhos não aparecem.
- Maiúsculas e acentos não importam. As palavras do nome podem vir em qualquer ordem.
- Os resultados vão do maior para o menor. Os empates têm sempre a mesma ordem.
- O tamanho é o ocupado no disco. Um arquivo com vários nomes soma uma vez só.
- Um arquivo sem data não entra em nenhum filtro de idade. A tela Idade diz quantos são.
- Nada é calculado para uma tela que não está à vista nem durante a leitura.

## Como funciona

1. A janela mostra uma das telas, e o `Analyzer` entrega a ela a árvore que está aberta.
2. A tela faz a conta em segundo plano. Uma tecla a mais cancela a busca anterior, e os últimos resultados ficam até os novos chegarem.
3. A conta divide a árvore em partes de 16.384 itens entre os núcleos.
4. Cada resultado guarda só o tamanho e a posição na árvore, 16 bytes. O nome, a pasta e a data são lidos quando a linha aparece.

| Arquivo de `logic/` | Conteúdo |
| --- | --- |
| `filter.rs` | `Filter`, as condições de uma busca |
| `fold.rs` | tira acentos e maiúsculas |
| `search.rs` | busca e maiores arquivos |
| `summary.rs` | total por tipo e por idade |
| `parallel.rs` | divisão do trabalho e cancelamento |
| `export.rs` | CSV, JSON e gravação |

| Arquivo de `ui/` | Conteúdo |
| --- | --- |
| `analyzer.rs` | as quatro telas e o que acontece entre elas |
| `search.rs`, `filters.rs` | busca e os filtros |
| `largest.rs`, `summary.rs` | maiores arquivos; tipos e idade |
| `list.rs`, `list/` | lista de arquivos, igual na busca e nos maiores |
| `export.rs` | o que vai em cada formato; o botão é do `shared/exporter` |
| `work.rs` | conta em segundo plano que pode ser cancelada |
| `actions.rs` | atalhos |

| Tecla | Ação |
| --- | --- |
| Ctrl+F | abre a busca, na pasta que está à vista |
| ↓ no nome | vai para os resultados |
| Esc | limpa o nome |
| Enter ou dois cliques | mostra o arquivo em Explorar |
| Ctrl+C | copia o caminho |
| Delete | põe na lista de limpeza, ou tira |

## Exportação

A lista exportada é a que está na tela, na mesma ordem.

**CSV.** Abre direto em uma planilha: tem a marca de UTF-8, datas como `2026-12-31 18:00:00` e, em português, ponto e vírgula entre as colunas. O tamanho vai em bytes, para poder ser somado. Um nome que começa com `=`, `+`, `-` ou `@` ganha um apóstrofo, para a planilha não o tratar como fórmula.

**JSON.** O número em `format` muda quando um campo sai ou muda de sentido.

| Campo | Conteúdo |
| --- | --- |
| `format` | versão do formato, hoje 1 |
| `files` | os arquivos |
| `name`, `folder` | nome e pasta |
| `name_bytes` | bytes do nome, só quando ele não é UTF-8 válido |
| `disk_bytes`, `logical_bytes` | espaço no disco e tamanho do conteúdo |
| `modified` | segundos desde 1970, ou `null` |
| `kind` | `video`, `image`, `audio`, `document`, `archive`, `program`, `code` ou `other` |
| `shared` | o tamanho foi contado em outro nome do mesmo arquivo |

## Decisões

- **Percorrer tudo, sem índice.** A busca fica dentro da meta. Um índice ocuparia memória e teria de ser refeito a cada mudança.
- **`icu_normalizer` para os acentos.** O GPUI já o traz. Nomes só com letras simples não passam por ele, o que deixa o caso comum duas vezes mais rápido. O `memchr`, previsto no planejamento, não foi preciso.
- **Threads da biblioteca padrão.** São poucas linhas, e dispensam mais uma dependência.
- **Só as marcas de acento saem.** Em outras escritas, um sinal parecido pode mudar a palavra.
- **O tipo é decidido uma vez por extensão.** A árvore já guarda as extensões sem repetição.
- **O filtro de pasta pertence ao lugar aberto.** Ler outro lugar tira só ele.
- **A exportação grava em um arquivo ao lado e troca no fim.** Se algo falhar, o arquivo que existia continua igual.
- **A lista dos maiores para em mil.** Quem quer mais usa a busca, que já vem ordenada.

## Como testar

```
cargo test -p hectare-analyze -p hectare-analyze-ui
cargo bench -p hectare-analyze
cargo run --release -p hectare-analyze-ui --example medir_busca
```

A busca, os maiores e os totais são comparados com versões lentas e simples em árvores sorteadas. Os testes das telas usam uma janela simulada, com mouse e teclado.

## Medições

Ryzen 5 5600X, Windows 11.

| Operação, 1 milhão de arquivos | 5% com acento | Todos com acento |
| --- | --- | --- |
| Sem filtro | 42 ms | 44 ms |
| Uma letra | 25 ms | 73 ms |
| Uma palavra | 21 ms | 56 ms |
| Mil maiores | 3,5 ms | 3,3 ms |
| Tipos e idade | 1,4 ms | 1,4 ms |

Com 3,3 milhões de arquivos, a busca sem filtro leva 155 ms, e uma palavra, 68 ms.

Janela de 1600 × 900 em tela de 144 Hz, com 1 milhão de resultados:

| Situação | 95% dos quadros | Pior quadro |
| --- | --- | --- |
| Digitar e apagar, 36 teclas por segundo | 8,1 ms | 13,3 ms |
| Rolar | 7,0 ms | 7,6 ms |
| Pular 1.300 linhas por quadro | 7,0 ms | 9,7 ms |
| Trocar de tela | 7,1 ms | 16,8 ms |

Um milhão de resultados ocupa cerca de 17 MB. Ao digitar muito rápido, a memória sobe até 70 MB acima disso por um instante, porque as listas velha e nova existem juntas.

## Limites conhecidos

- O tipo vem só da extensão.
- A data é a da última mudança. O último acesso não é usado, porque o Windows costuma não atualizá-lo.
- As telas mostram o disco como estava na última leitura.
