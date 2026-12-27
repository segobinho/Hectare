# O diário do NTFS atualizaria uma leitura salva?

O Windows mantém, em cada disco NTFS, um diário do que muda (USN journal). A ideia era abrir a leitura de ontem, perguntar ao diário o que mudou desde então e reler só essas pastas, em vez do disco inteiro.

**Conclusão: não por enquanto.** Funciona na maior parte dos casos, mas erra sem avisar, e a leitura completa já é rápida. Por isso, comparar com agora lê o disco de novo.

## O que foi medido

Em dezembro de 2026, no Windows do GitHub, em um disco virtual de 8 GB com 150 mil arquivos inventados.

| Pergunta | Resultado |
| --- | --- |
| O diário existe em todo disco? | Não. No disco novo ele estava desligado. No do sistema, estava ligado |
| Quanto tempo ele cobre? | Depende do uso. Cada registro ocupou 104 bytes, e cada arquivo mudado gerou cerca de 2. Com o limite de 32 MB do disco do sistema, cabem uns 160 mil arquivos mudados. Depois disso, o mais antigo é descartado |
| É rápido? | Sim. Depois de 5 mil mudanças, ler o diário levou 23 ms, e achar e reler as 2.592 pastas, 0,48 s |
| Quanto leva ler tudo? | 0,16 s pasta por pasta e 0,54 s pela MFT |
| Ele aponta tudo? | Não. De 2.593 pastas mudadas, faltou uma: a de um arquivo que já estava aberto e cresceu 900 KB. O registro só aparece quando o programa fecha o arquivo |
| Dá para saber se ele foi recriado? | Sim. O número do diário muda |
| Precisa de administrador? | Neste disco virtual, não: uma conta comum leu os registros, sem os nomes pela raiz do disco e com os nomes pelo volume. No disco do sistema, com uma conta comum, não foi testado |

## Por que não

- **O erro é silencioso.** Bancos de dados, máquinas virtuais e registros de programas ficam abertos por dias, e costumam ser justamente os arquivos que crescem. A comparação mostraria um número errado sem nenhum aviso.
- **O ganho seria pequeno.** Com poucas mudanças, a leitura completa já termina em segundos. Com muitas, o diário não cobre o período.
- **Dois caminhos para o mesmo resultado** teriam de ser mantidos e testados.

## Quando rever

Se a leitura completa de um disco com muitos milhões de arquivos for lenta demais no uso real. Nesse caso, o diário serviria só para uma prévia, com a leitura completa em seguida.
