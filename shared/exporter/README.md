# Exportar

O botão "Exportar" das telas com listas. Pergunta onde gravar, grava fora da thread da tela e avisa como terminou.

Usado pela [busca](../../features/analyze/README.md) e pela [comparação](../../features/compare/README.md). As fatias não se conhecem, e sem este crate o mesmo código ficaria nas duas.

## O que cada um faz

- Quem tem a lista entrega uma `Write`, que sabe escrever o arquivo inteiro sem deixar metade gravada. O conteúdo do CSV e do JSON é da fatia.
- Este crate cuida da pergunta, da extensão que faltou, da última pasta escolhida e do aviso de sucesso ou de falha.

## Regras

- Um arquivo que já existe só é trocado se a pessoa confirmar na janela do sistema. Se o nome foi digitado sem extensão e já houver um arquivo com o nome completo, o nome fica como foi digitado.
- Há uma gravação por vez.
