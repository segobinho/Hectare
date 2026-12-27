# hectare-charts

O treemap e o sunburst na janela, com mouse, teclado, legenda e dica. Fica em `shared/` porque a exploração e a comparação usam o mesmo gráfico.

## Regras

- Não calcula posições. Elas vêm do `hectare-viz`.
- Mostra e altera a `Session` que recebe. Quem quer um gráfico independente cria outra `Session`.
- O menu do botão direito é de quem usa o gráfico, e chega por `ItemMenu`.
- Com `show_differences`, a cor e o texto de cada forma dizem o que mudou, e não o tipo. Quem compara é a fatia de comparação.
- `bind_keys` liga as teclas do gráfico. A tecla Delete é da tela que tem a lista de limpeza.

## Como funciona

1. A `Session`, o tamanho do espaço ou a escolha de gráfico muda, e `chart.rs` pede um desenho.
2. `drawing.rs` calcula posições e cores fora da janela. O desenho anterior continua na tela até o novo ficar pronto.
3. `picture.rs` pinta tudo em um elemento só e faz a passagem de uma pasta para outra.
4. Outro elemento, por cima, contorna o item sob o mouse e o selecionado. O gráfico não é pintado de novo por causa deles.

| Arquivo | Conteúdo |
| --- | --- |
| `chart.rs` | o gráfico ligado à `Session`, com o mouse |
| `chart/keyboard.rs` | o gráfico pelo teclado |
| `chart/drawing.rs` | um gráfico calculado e como achar um item nele |
| `chart/picture.rs` | o que está pintado e a passagem |
| `chart/paint.rs`, `chart/paint/pen.rs` | pintura das formas e dos textos |
| `chart/legend.rs`, `chart/tooltip.rs` | legenda e dica |

| Tecla no gráfico | Ação |
| --- | --- |
| → ← | próximo item e anterior na mesma pasta |
| ↓ ↑ | maior item dentro da pasta e pasta que contém o item |
| Enter | entra na pasta |
| Backspace, Alt+↑ | volta para a pasta de cima |
| Ctrl+C | copia o caminho |
| Esc | tira a seleção |

## Decisões

- **Um cálculo por vez.** Se algo muda no meio, outro começa em seguida. Cancelar deixaria a tela sem gráfico enquanto a janela é redimensionada.
- **Trocar de cor reaproveita as posições.** Só as cores são calculadas de novo.
- **A passagem dura 200 ms e só existe na troca de pasta.** As formas que estão nos dois gráficos mudam de lugar, e as outras somem ou surgem. Sem animações, a troca é direta.
- **O gráfico só muda de lugar quando a diferença dá para ver.** Enquanto o disco é acompanhado, uma mudança pequena só troca os números. O desenho é refeito quando o lado de alguma forma estaria errado em mais de 2 pixels, ou quando algo visível entra ou sai. O erro é medido desde o último desenho, e por isso não se acumula.
- **Durante a leitura, no máximo quatro gráficos por segundo e 2 mil formas.** Uma pasta fechada fica sem cor de tipo até o fim, porque o tipo que mais pesa nela ainda não se sabe.
- **No sunburst, só as pastas têm nome.** Nos anéis de fora há arquivos demais.
- **A marca do item selecionado tem uma linha da cor do fundo por dentro.** No tema claro, o contorno escuro sumia em um retângulo escuro.

## Como testar

```
cargo test -p hectare-charts
```

As medições de quadros estão em `features/explore/README.md`.
