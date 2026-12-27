# Arquivo `.hectare`

Uma leitura salva: nomes, tamanhos, datas e pastas. O conteúdo dos arquivos nunca entra. O arquivo não tem senha, e quem o abrir vê os nomes.

A versão atual é a 1. O código está em `logic/src/format.rs`, `write.rs` e `read.rs`.

## Partes

| Parte | Conteúdo |
| --- | --- |
| início | os 8 bytes `HCTR\r\n\x1A\n` e a versão, em 2 bytes |
| resumo | tamanho e CRC-32, de 4 bytes cada, e os dados |
| blocos | tamanho aberto, tamanho gravado e CRC-32, de 4 bytes cada, e os dados |
| fim | 12 bytes zerados, no lugar de mais um bloco |

Os números de tamanho fixo têm o byte menos significativo primeiro. Os demais usam LEB128: 7 bits por byte, e o bit mais alto diz que há mais.

**Resumo.** Na ordem: tamanho do caminho e caminho da pasta lida; data, em segundos desde 1970; espaço no disco; tamanho do conteúdo; número de arquivos e de pastas; se há número do disco, e ele; se há espaço do disco, o total e o livre; marcas da raiz; quantos itens há nela. A lista de leituras salvas abre só esta parte.

**Bloco.** Até 65.536 itens ou cerca de 4 MB. Começa com o número de itens e o tamanho de cada coluna. Depois vêm as colunas:

| Coluna | Conteúdo |
| --- | --- |
| marcas | 1 byte por item |
| tamanho dos nomes | em bytes |
| nomes | um depois do outro |
| conteúdo | tamanho do arquivo |
| disco | diferença para o tamanho arredondado a 4 KB |
| datas | diferença para o item anterior da mesma pasta |
| pastas | quantos itens há dentro |
| vários nomes | número do grupo, igual em todos os nomes do mesmo arquivo |

Nas marcas, os dois primeiros bits são o tipo: 0 arquivo, 1 pasta, 2 atalho e 3 outro. Os seguintes são compactado, só na nuvem, com vários nomes, lida em parte e ignorada.

Um bloco é compactado com DEFLATE, a não ser que isso não o diminua ou que ele encolha mais de 64 vezes. Nesses casos, os dois tamanhos são iguais, e os dados estão como são.

**Ordem.** As pastas vão nível por nível. A leitura monta a mesma fila, e por isso nenhum item diz em que pasta está.

## O que é conferido

- O CRC-32 pega um arquivo estragado por acaso. Ele não protege contra alguém que mude o arquivo de propósito.
- Por isso, cada número também é conferido antes de ser usado, e a memória só cresce junto com o que já foi lido. Um arquivo pequeno não consegue pedir muita memória.
- No fim, as somas da árvore precisam bater com o resumo.
- Um arquivo com qualquer parte errada é recusado inteiro. Um de uma versão mais nova diz isso.

## Mudar o formato

Um campo novo ou com outro sentido pede uma versão nova. O programa precisa continuar abrindo as antigas, e um arquivo salvo por cada versão entra nos testes.
