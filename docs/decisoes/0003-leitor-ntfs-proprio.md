# 0003. Leitor de NTFS próprio

**Situação:** aceita em 24 de dezembro de 2026.

## Alternativa descartada

`ntfs-reader`.

## Motivo

Lê a MFT duas vezes, em sequência, e não informa o tamanho em disco. A comparação nos testes é com o próprio sistema, que é quem criou os arquivos.
