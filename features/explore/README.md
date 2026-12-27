# Exploração

Mostra o que ocupa espaço em uma pasta, em uma tabela em árvore e, ao lado dela, em treemap ou sunburst. Os dois lados têm sempre a mesma seleção e crescem durante a leitura.

`ui/` (`hectare-explore-ui`) tem a tabela, a faixa com o espaço do disco, o caminho clicável e o rodapé com o item selecionado.

Os gráficos vêm de `shared/charts`, que também serve a outras fatias. As posições deles são calculadas em `shared/viz`.

As telas aprovadas estão em `docs/telas.md`.

## Como funciona

| Arquivo | Conteúdo |
| --- | --- |
| `explorer.rs` | a tela: tabela, divisória e gráfico |
| `disk_strip.rs` | espaço do disco |
| `menu.rs` | menu do item, igual nos dois lados |

### Tabela

1. A `Session` muda, e `table.rs` pede as linhas das pastas abertas.
2. `rows.rs` monta a lista fora da janela, com a ordem de cada pasta guardada de uma vez para outra.
3. A tabela cria só as linhas visíveis.

| Arquivo | Conteúdo |
| --- | --- |
| `table.rs` | a tabela, os atalhos e a ligação com a `Session` |
| `table/files.rs` | conteúdo das células |
| `rows.rs` | a árvore aberta transformada em lista de linhas |
| `columns.rs` | colunas e larguras |
| `breadcrumb.rs`, `selection_bar.rs` | caminho no topo e rodapé |
| `actions.rs` | atalhos |

| Tecla na tabela | Ação |
| --- | --- |
| ↑ ↓ | muda de item |
| → ← | abre e fecha a pasta |
| Enter | entra na pasta |
| Backspace, Alt+↑ | volta para a pasta de cima |
| Ctrl+C | copia o caminho |
| Delete | põe na lista de limpeza, ou tira |
| Esc | tira a seleção |

"Buscar nesta pasta", no menu, é um pedido para a janela, porque a busca é de outra fatia. O mesmo vale para a lista de limpeza e para "Mostrar na pasta".

## Decisões

- **As linhas são preparadas fora da janela.** Ordenar uma pasta com um milhão de itens leva tempo, e a tela continua respondendo com as linhas anteriores.
- **A mesma lista serve para a leitura em andamento e para a pronta.** A ordem é igual nas duas, e a tabela não salta quando a leitura termina.
- **Se a janela for estreita, as colunas menos importantes saem.** O nome e o tamanho ficam sempre.
- **Uma pasta ignorada aparece sem tamanho.** Um zero diria que ela está vazia.
- **A faixa do disco só aparece na raiz.** Em outra pasta, os números não seriam os dela. "Não identificado" é o espaço usado menos os arquivos lidos, e nunca fica negativo.
- **A divisória respeita um mínimo de cada lado.** A largura fica guardada para o tamanho normal da letra e cresce com ela. Dois cliques voltam ao padrão.

## Como testar

```
cargo test -p hectare-explore-ui
cargo run -p hectare-explore-ui --example tabela
```

## Medições

Ryzen 5 5600X, Windows 11, tela 4K. Cada tempo é uma mediana.

| Operação | Tempo |
| --- | --- |
| Treemap com 10 mil retângulos, árvore de 3,3 milhões de itens | 1,1 ms |
| Treemap de uma pasta com 1 milhão de arquivos | 23 ms |
| Tipo que mais pesa em cada pasta, 3,3 milhões de itens | 79 ms |
| Item sob o mouse, com 10 mil itens na mesma pasta | 7,8 µs |

Tela inteira em janela de 1600 × 900 e tela de 144 Hz, com 10 mil retângulos no treemap e mais de 2 mil arcos no sunburst. O valor é o tempo de 95% dos quadros:

| Situação | Treemap | Sunburst |
| --- | --- | --- |
| Mouse passando pelas formas | 10,0 ms | 7,5 ms |
| Entrar em uma pasta e sair dela | 9,5 ms | 7,5 ms |
| Gráfico crescendo durante a leitura | 7,5 ms | 7,3 ms |

Nenhum quadro passou de 15 ms. Preparar o desenho de uma pasta com 1 milhão de arquivos leva 21 ms no treemap e 34 ms no sunburst. Ler 55 mil arquivos levou 182,9 ms só com a tabela e 182,6 ms com o gráfico, uma diferença menor que a variação entre leituras.

Tabela com 1 milhão de linhas, em janela de 1600 × 900 e tela de 144 Hz:

| Medida | Resultado |
| --- | --- |
| Quadros durante a rolagem, 95% | 7,0 ms |
| Pior quadro ao rolar ou trocar a ordem | 14,4 ms |
| Ordenar por tamanho, nome ou data | 0,1 s |
| Memória do programa inteiro | 139 MB |

O exemplo `medir` e os testes com nome `a_folder_with_a_million_items_*` repetem estas medidas.

## Limites conhecidos

- Na leitura rápida, o gráfico só aparece perto do fim. A tabela de arquivos do disco não vem na ordem das pastas.
- O tipo vem só da extensão. O conteúdo do arquivo nunca é lido.
- Um item enorme ao lado de poucos pequenos ainda pode gerar retângulos finos.
