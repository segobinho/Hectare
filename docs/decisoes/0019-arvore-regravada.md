# 0019. A árvore é regravada a cada atualização

**Situação:** aceita em 27 de dezembro de 2026.

Quando algumas pastas são relidas, o `hectare-core` copia a árvore para vetores novos e troca o conteúdo dessas pastas no caminho (`patch.rs`). A árvore antiga continua válida até a nova ficar pronta.

## Alternativa descartada

O planejamento previa marcar os itens antigos como vazios, pôr os novos no fim dos vetores e compactar a árvore em segundo plano quando mais de um quarto estivesse vazio (`compact.rs`).

## Motivo

As telas leem a árvore de outras threads, e por isso ela não pode mudar no lugar. Seria preciso copiar tudo de qualquer jeito. Regravar custa o mesmo que copiar, e a árvore nova já sai compacta, na ordem de sempre: a pasta-mãe antes dos filhos e os filhos vizinhos. Some o passo da compactação, com os estados e os erros que ele traria.

O custo é ter duas árvores na memória enquanto a troca acontece.
