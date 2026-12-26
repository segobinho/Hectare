# Exploração

Mostra o que ocupa espaço em uma pasta já lida: em uma tabela em árvore e, no cálculo que já está pronto, em treemap e em sunburst. Os gráficos entram na tela na Etapa 10.

- `layout/` (`hectare-viz`) calcula os gráficos, sem tela.
- `ui/` (`hectare-explore-ui`) tem a tabela, o caminho clicável e o rodapé com o item selecionado.

O `hectare-viz` recebe a árvore do `hectare-core` e devolve uma lista de formas pronta para pintar.

| Treemap | Sunburst |
| --- | --- |
| ![Treemap por tipo de arquivo](layout/tests/images/treemap-tipo.svg) | ![Sunburst por tipo de arquivo](layout/tests/images/sunburst-tipo.svg) |

As imagens usam dados inventados. As telas aprovadas estão em `docs/telas.md`.

## Regras

- A área de um retângulo é proporcional ao tamanho do item, dentro da pasta dele. No sunburst, o ângulo é.
- Vizinhos têm exatamente a mesma borda. Nada sai da pasta nem cobre um vizinho.
- A soma do que aparece em uma pasta aberta é sempre o total dela. O que é pequeno demais entra em "itens menores".
- Itens de tamanho zero não aparecem.
- O mesmo conteúdo dá sempre o mesmo desenho, em qualquer ordem de varredura.
- Este crate não conhece janela, disco nem relógio. A data de hoje vem de quem chama.

## Como funciona

1. `treemap` ou `sunburst` começa pela pasta escolhida e abre as maiores primeiro, até o limite de formas.
2. Em cada pasta, `group.rs` separa o que dá para ver e soma o resto.
3. O gráfico divide o espaço da pasta entre esses itens.
4. `Chart::hit` desce de pasta em pasta até o item em uma posição.
5. `tones` diz o significado da cor de cada forma, e `Palette` escolhe a cor.

| Arquivo | Conteúdo |
| --- | --- |
| `chart.rs` | lista de formas e a ordem em que as pastas abrem |
| `group.rs` | o que aparece em cada pasta |
| `treemap.rs`, `sunburst.rs` | posição de cada forma |
| `geometry.rs` | ponto, retângulo e arco |
| `hit.rs` | item em uma posição |
| `kind.rs` | tipo de arquivo pela extensão |
| `color.rs` | significado das cores e paleta provisória |

### Tabela

1. A `Session` muda, e `table.rs` pede as linhas das pastas abertas.
2. `rows.rs` monta a lista fora da janela, com a ordem de cada pasta guardada de uma vez para outra.
3. A tabela cria só as linhas visíveis.

| Arquivo | Conteúdo |
| --- | --- |
| `table.rs` | a tabela, os atalhos e a ligação com a `Session` |
| `table/files.rs` | conteúdo das células e menu do item |
| `rows.rs` | a árvore aberta transformada em lista de linhas |
| `columns.rs` | colunas e larguras |
| `breadcrumb.rs`, `selection_bar.rs` | caminho no topo e rodapé |
| `actions.rs` | atalhos |

| Tecla | Ação |
| --- | --- |
| ↑ ↓ | muda de item |
| → ← | abre e fecha a pasta |
| Enter | entra na pasta |
| Backspace, Alt+↑ | volta para a pasta de cima |
| Ctrl+C | copia o caminho |
| Esc | tira a seleção |

## Decisões

**Tabela**

- **As linhas são preparadas fora da janela.** Ordenar uma pasta com um milhão de itens leva tempo, e a tela continua respondendo com as linhas anteriores.
- **A mesma lista serve para a leitura em andamento e para a pronta.** A ordem é igual nas duas, e a tabela não salta quando a leitura termina.
- **Se a janela for estreita, as colunas menos importantes saem.** O nome e o tamanho ficam sempre.
- **Uma pasta ignorada aparece sem tamanho.** Um zero diria que ela está vazia.

**Gráficos**


- **Squarified, de Bruls, Huizing e van Wijk.** Mantém os retângulos perto do quadrado. A decisão está em `docs/decisoes/0011-treemap-squarified.md`.
- **As maiores pastas abrem primeiro, sem recursão.** Se o limite acabar, só as menores ficam fechadas. Pastas muito fundas não estouram a pilha.
- **Itens pequenos saem antes da ordenação.** Uma pasta com um milhão de arquivos não obriga a ordenar um milhão de itens.
- **Uma pasta em que nada seria visível fica fechada.** Ela aparece com a cor do tipo que mais pesa. Um bloco cinza dentro dela não diria nada. A pasta escolhida é a exceção.
- **Retângulos guardados pelas bordas.** Com posição e tamanho, a soma dos dois é arredondada e abre frestas.
- **Contas em `f64`, saída em `f32`.** O GPUI pinta em `f32`.
- **Fatias de pelo menos 3 pixels no sunburst.** Com 2 ou 1,5, mais pastas abriam, mas quase só para mostrar itens menores: o cinza subiu de 6% para 8,5% e 10% da imagem de exemplo.
- **Os anéis ocupam o raio inteiro.** Se a pasta tiver só dois níveis, eles ficam mais largos.
- **A cor é um passo à parte.** Trocar de cor não refaz o desenho, e um tema novo não muda o cálculo.
- **O tipo de uma pasta é o que mais ocupa espaço nela.** Conta tudo o que está dentro, mesmo o que não aparece. O tipo é decidido uma vez por extensão, e não por arquivo, o que reduziu o tempo pela metade.
- **Sete tipos e "outros".** Qualquer cor pode ficar ao lado de qualquer outra no treemap. Com mais tipos, seria difícil manter todos os pares diferentes para quem tem daltonismo.
- **Imagens de referência em SVG, comparadas como texto.** Um teste comum resolve, sem a biblioteca `insta`.

## Como testar

```
cargo test -p hectare-viz -p hectare-explore-ui
cargo run -p hectare-explore-ui --example tabela
cargo bench -p hectare-viz
```

Os testes sorteiam árvores e conferem as regras acima em cada gráfico. A busca por posição e o tipo de cada pasta são comparados com versões lentas e simples. As cores passam pela simulação das três formas de daltonismo, com as matrizes de Machado, Oliveira e Fernandes.

`tests/images.rs` compara os gráficos de um disco inventado com os arquivos de `tests/images/`. Depois de uma mudança desejada, refaça-os com a variável `HECTARE_NOVAS_IMAGENS=1` e olhe o resultado antes de guardar.

## Medições

Ryzen 5 5600X, Windows 11, tela 4K. Cada tempo é uma mediana.

| Operação | Tempo |
| --- | --- |
| Treemap com 10 mil retângulos, árvore de 3,3 milhões de itens | 1,1 ms |
| Treemap de uma pasta com 1 milhão de arquivos | 23 ms |
| Tipo que mais pesa em cada pasta, 3,3 milhões de itens | 79 ms |
| Item sob o mouse, com 10 mil itens na mesma pasta | 7,8 µs |

Tabela com 1 milhão de linhas, em janela de 1600 × 900 e tela de 144 Hz:

| Medida | Resultado |
| --- | --- |
| Quadros durante a rolagem, 95% | 7,0 ms |
| Pior quadro ao rolar ou trocar a ordem | 14,4 ms |
| Ordenar por tamanho, nome ou data | 0,1 s |
| Memória do programa inteiro | 139 MB |

O exemplo `medir` e o teste `a_folder_with_a_million_items_is_sorted_fast` repetem estas medidas.

## Limites conhecidos

- Espaço livre e espaço não identificado do disco ainda não aparecem. Eles chegam na Etapa 10.
- O tipo vem só da extensão. O conteúdo do arquivo nunca é lido.
- A paleta só foi conferida em fundo escuro. O tema claro entra na Etapa 10.
- Um item enorme ao lado de poucos pequenos ainda pode gerar retângulos finos.
