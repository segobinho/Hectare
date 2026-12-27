# Telas da leitura

Escolher o disco, acompanhar a leitura e entender o que não foi lido. Etapa 9.

Nomes e tamanhos nas imagens são inventados. Cores, letras e componentes estão no [guia visual](../../../shared/design/README.md).

## Início

![Início](telas/inicio.png)

Um cartão por disco, com espaço usado e livre. “Ler disco” começa a leitura. A opção de leitura rápida explica por que o Windows pede permissão.

## Pedido de permissão

![Pedido de permissão](telas/permissao.png)

A janela real é a do Windows. Esta imagem é uma imitação. Se a pessoa recusar, a leitura comum começa sozinha.

## Leitura em andamento

![Leitura em andamento](telas/lendo.png)

A tabela e o gráfico já podem ser usados e crescem até o fim. “Cancelar” mantém o que foi lido. A limpeza fica desligada.

## Leitura cancelada

![Leitura cancelada](telas/cancelada.png)

O aviso diz que os totais estão incompletos e oferece ler de novo.

## Sem permissão de administrador

![Sem permissão de administrador](telas/sem-administrador.png)

A leitura comum termina com um aviso que pode ser fechado.

## Disco mudou

![Disco mudou](telas/desatualizado.png)

Aparece quando muda mais do que dá para acompanhar. O resto do tempo, a tela se atualiza sozinha, e a barra do topo mostra “Ao vivo”.

## Disco desconectado

![Disco desconectado](telas/desconectado.png)

O que foi lido continua na tela. Adicionar à limpeza e apagar ficam desligados até ele voltar. Se for uma pasta que saiu do lugar, o aviso diz isso.

## Erros

![Erros](telas/erros.png)

Cada pasta não lida mostra o motivo e o que fazer. O espaço não identificado aparece à parte.

## Regras

- O número da aba “Erros” é a quantidade de pastas não lidas.
- “Ao vivo”, ou “Pausado” quando há um dos dois avisos acima, fica antes de “Ler de novo”. Sem acompanhamento, não há sinal.
- Avisos ficam acima da tabela e não cobrem o conteúdo.
- Pastas ignoradas ficam fora da leitura e são escolhidas em Configurações. A mudança vale na leitura seguinte.
