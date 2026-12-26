# 0017. Toda aparência vem do tema

**Situação:** aceita em 25 de dezembro de 2026.

Nenhuma tela escreve uma cor, uma medida ou uma letra. Ela pede ao `hectare-design` pelo nome da função. Um tema é um arquivo JSON curto, e o que falta nele é calculado.

## Alternativa descartada

Usar direto as cores e os tamanhos do `gpui-kit`.

## Motivo

Trocar a identidade obrigaria a mexer em cada tela. Agora, um arquivo muda o programa inteiro. O teste `screens`, do `hectare-testkit`, impede valores soltos e textos sem tradução.
