# Formato do NTFS usado pelo Hectare

Descreve só o que o `hectare-ntfs` lê. Nenhum código de outro programa foi copiado.

## Fontes

A Microsoft publica parte das estruturas. O resto vem da documentação do projeto Linux-NTFS, feita por observação. Onde as duas não bastam, vale o que os discos de teste mostraram.

| Sigla | Fonte |
| --- | --- |
| MS | [Estruturas da MFT](https://learn.microsoft.com/en-us/windows/win32/devnotes/master-file-table), da Microsoft |
| LN | [Documentação do NTFS](https://flatcap.github.io/linux-ntfs/ntfs), do projeto Linux-NTFS |
| T | comportamento visto nos discos de teste (`engine/tests/ntfs_images.rs`) |

Os números têm o byte menos significativo primeiro. As posições estão em bytes, em decimal.

## Primeiro setor do volume

Fonte: LN, [$Boot](https://flatcap.github.io/linux-ntfs/ntfs/files/boot.html).

| Posição | Tamanho | Campo |
| --- | --- | --- |
| 3 | 8 | `NTFS` e quatro espaços |
| 11 | 2 | bytes por setor |
| 13 | 1 | setores por cluster; acima de 128, é um expoente negativo |
| 40 | 8 | setores do volume |
| 48 | 8 | primeiro cluster da MFT |
| 64 | 1 | clusters por registro; se for negativo, o registro tem 2 elevado ao valor positivo, em bytes |

O Hectare aceita setores de 512 a 4.096 bytes, clusters de até 2 MB e registros de 1, 2 ou 4 KB.

## Registro da MFT

Fontes: MS, [cabeçalho do registro](https://learn.microsoft.com/en-us/windows/win32/devnotes/file-record-segment-header); LN, [registro](https://flatcap.github.io/linux-ntfs/ntfs/concepts/file_record.html).

| Posição | Tamanho | Campo |
| --- | --- | --- |
| 0 | 4 | `FILE` |
| 4 | 2 | posição da lista de marcas |
| 6 | 2 | itens da lista de marcas |
| 16 | 2 | quantas vezes o registro foi reaproveitado |
| 20 | 2 | posição do primeiro atributo |
| 22 | 2 | 1 se está em uso, 2 se é pasta |
| 24 | 4 | bytes em uso |
| 32 | 8 | registro principal, em uma continuação |

**Marcas de fim de setor.** Os dois últimos bytes de cada 512 são trocados por um número, e os originais ficam na lista. O primeiro item da lista é o próprio número. A distância é de 512 bytes mesmo em discos com setores de 4.096 (MS, [cabeçalho das marcas](https://learn.microsoft.com/en-us/windows/win32/devnotes/multi-sector-header); T).

**Referência a um registro.** Tem 8 bytes: 6 com o número e 2 com a contagem de reaproveitamentos. Se a contagem não combinar, o registro hoje é de outro arquivo.

**Continuações.** Quando um arquivo não cabe em um registro, os outros apontam para o principal. O Hectare junta tudo por essa referência e não lê a lista de atributos (`0x20`), que repete a informação.

## Atributos

Fontes: MS, [cabeçalho do atributo](https://learn.microsoft.com/en-us/windows/win32/devnotes/attribute-record-header); LN, [cabeçalho](https://flatcap.github.io/linux-ntfs/ntfs/concepts/attribute_header.html).

| Posição | Tamanho | Campo |
| --- | --- | --- |
| 0 | 4 | tipo; `0xFFFFFFFF` encerra a lista |
| 4 | 4 | tamanho do atributo |
| 8 | 1 | 0 se o valor está no registro, 1 se está fora |
| 9 e 10 | 1 e 2 | tamanho e posição do nome |
| 12 | 2 | marcas: `0x00FF` compactado, `0x8000` esparso |

Com o valor no registro, o tamanho dele está em 16 (4 bytes) e a posição em 20 (2 bytes). Com o valor fora:

| Posição | Tamanho | Campo |
| --- | --- | --- |
| 16 | 8 | primeiro cluster do valor descrito aqui |
| 32 | 2 | posição da lista de trechos |
| 40 | 8 | espaço reservado |
| 48 | 8 | tamanho do conteúdo |
| 64 | 8 | espaço de verdade, só em compactados e esparsos |

Os tamanhos só valem quando o primeiro cluster é zero. As outras partes do mesmo valor não os repetem.

| Tipo | Uso no Hectare |
| --- | --- |
| `0x10` | data de modificação em 8, atributos em 32 |
| `0x30` | pasta-mãe em 0, atributos em 56, tipo do ponto de reanálise em 60, tamanho do nome em 64, espécie em 65, nome em 66 |
| `0x80` | conteúdo; sem nome é o principal, com nome é um fluxo extra |
| `0xC0` | tipo do ponto de reanálise em 0 |

- Um nome da espécie 2 é o nome curto do DOS e é ignorado, porque repete um nome longo.
- As datas contam centenas de nanossegundos desde 1601.
- Os tamanhos em `0x30` ficam desatualizados (LN) e não são usados.

## Lista de trechos

Fonte: LN, [data runs](https://flatcap.github.io/linux-ntfs/ntfs/concepts/data_runs.html).

Cada trecho começa com um byte. Os 4 bits baixos dizem quantos bytes tem a quantidade de clusters, e os 4 altos, quantos tem a posição. A posição é a distância, com sinal, até o trecho anterior. Sem posição, o trecho é um buraco. O byte zero encerra a lista.

## Tamanho em disco

| Caso | Espaço contado | Fonte |
| --- | --- | --- |
| Conteúdo fora do registro | espaço reservado, em 40 | MS |
| Compactado ou esparso | espaço de verdade, em 64 | LN, T |
| Conteúdo no registro | tamanho arredondado para múltiplos de 8 bytes | T |
| Compactado pelo Windows (WOF) | espaço do fluxo `WofCompressedData` | T |

Nos arquivos WOF, o ponto de reanálise é `0x80000017` ([lista de tipos](https://learn.microsoft.com/en-us/windows/win32/fileio/reparse-point-tags)) e o conteúdo principal é um buraco.

Quando os dados de um arquivo WOF cabem no registro, o Windows informa um cluster inteiro. O leitor informa os bytes usados, e o motor MFT arredonda.

## Parte gravada

O campo em 56 diz até onde o valor já foi gravado (LN). Na MFT, o que vem depois é lixo de arquivos antigos, e não é lido.

## Atributo que muda de sentido

O número `0x40000` quer dizer `RECALL_ON_OPEN` na lista de uma pasta e `EA` na MFT ([lista de atributos](https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants)). Na MFT, ele não indica um arquivo na nuvem.

## O que não é lido

- Espaço usado pelo índice de pastas grandes e pelos arquivos do próprio NTFS.
- Conteúdo dos arquivos, inclusive o que está dentro do registro.
