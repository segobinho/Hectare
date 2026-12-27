# 0018. Lixeira própria e segundo lugar com `unsafe`

**Situação:** aceita em 27 de dezembro de 2026.

No Windows, o `hectare-ops` fala direto com a Lixeira, em `features/cleanup/logic/src/sys/recycle.rs`. É o segundo e último arquivo do projeto que aceita `unsafe`. O primeiro continua sendo `features/scan/engine/src/sys/windows/calls.rs`.

## Alternativa descartada

Usar o crate `trash`, previsto no planejamento.

## Motivo

Quando um item não cabe na Lixeira, ou o disco não tem uma, o `trash` deixa o Windows apagar de vez e responde que deu certo. A pessoa perderia o arquivo achando que podia restaurar. O código próprio recusa a operação no momento em que o Windows decide que ela não vai para a Lixeira.

O Windows só oferece isso por COM, que exige `unsafe`. Todo o acesso fica atrás de uma função segura, em um arquivo pequeno que pode ser revisado de uma vez.
