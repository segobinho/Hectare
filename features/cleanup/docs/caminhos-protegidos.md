# Caminhos protegidos

O que o Hectare nunca apaga, mesmo que a pessoa peça. A lista foi aprovada antes do código, e mudar qualquer linha dela pede nova aprovação.

Um item é recusado se for um destes lugares, se estiver dentro de um lugar do primeiro grupo ou se contiver qualquer um deles.

## Nada sai daqui

| Windows | Linux |
| --- | --- |
| `Windows` | `/usr`, `/bin`, `/sbin`, `/lib`, `/lib32`, `/lib64` |
| `Program Files`, `Program Files (x86)`, `Program Files (Arm)` | `/opt`, `/snap` |
| `ProgramData\Microsoft`, `ProgramData\Package Cache` | `/etc`, `/var/lib` |
| `System Volume Information`, `$Recycle.Bin`, `Recovery`, `Boot`, `EFI`, `$WinREAgent`, `$Extend` | `/boot`, `/dev`, `/proc`, `/run`, `/sys`, `/lost+found` |
| `AppData\Local\Microsoft`, `AppData\Roaming\Microsoft` | |
| pasta do Hectare e das preferências dele | pasta do Hectare e das preferências dele |

Se o programa do Hectare estiver solto em um lugar do próximo grupo, como Downloads, só o arquivo dele fica protegido. De outro modo, nada em Downloads poderia sair.

## A pasta fica, e o que está dentro pode sair

| Windows | Linux |
| --- | --- |
| raiz de qualquer disco | `/`, `/media`, `/mnt`, `/srv`, `/tmp`, `/var` |
| `Users` e a pasta de cada pessoa | `/home`, `/root` e a pasta de cada pessoa |
| Área de Trabalho, Documentos, Downloads, Imagens, Músicas, Vídeos e OneDrive, mesmo mudados de lugar | as mesmas pastas, onde o sistema disser que estão |
| `AppData`, com `Local`, `LocalLow` e `Roaming` | `.cache`, `.config`, `.local`, `.local/share` |
| `ProgramData` | |

## Arquivos soltos do Windows

`pagefile.sys`, `hiberfil.sys`, `swapfile.sys`, `bootmgr`, `BOOTNXT`, `BCD`, `DumpStack.log`, os arquivos `NTUSER.*` de cada conta, tudo que começa com `$` na raiz e o que o Windows marca como de sistema na raiz de um disco. Os atalhos antigos do Windows, como "Meus Documentos", também ficam.

Um disco montado em uma pasta não é apagado, nem o atalho que leva a ele. A pasta que o contém não vai para a Lixeira.

## Como a comparação funciona

- O caminho é resolvido pelo sistema antes de comparar: nomes curtos (`PROGRA~1`), `..`, links e maiúsculas não enganam a proteção.
- Os lugares do Windows valem pelo nome em qualquer disco. Continuam protegidos mesmo com as variáveis do sistema erradas, e em um disco com outro Windows.
- Se o Hectare não conseguir descobrir estes lugares, a limpeza fica desligada.

O código está em `logic/src/protect.rs` e nos arquivos ao lado dele. Os testes escrevem os mesmos lugares de várias formas.
