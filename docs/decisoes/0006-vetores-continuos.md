# 0006. Vetores contínuos com índices `u32`

**Situação:** aceita em 24 de dezembro de 2026.

## Alternativa descartada

Um objeto por item (gdu, WinDirStat).

## Motivo

Mais memória e acesso mais lento.

## Revisão na Etapa 3

Cada vetor passou a ser dividido em blocos de 65.536 itens. Um vetor único dobra de tamanho quando enche, e a cópia quase dobrava o pico de memória. Os índices e a velocidade das consultas não mudaram.
