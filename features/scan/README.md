# Varredura

Lê uma pasta inteira e diz quanto espaço cada parte dela ocupa. É usada pelo programa com janela e pelo comando `hectare scan`. Também lista os discos.

Enquanto o programa está aberto, relê sozinha as pastas que mudaram.

Tem três partes:

- `engine/` (`hectare-scan`) lê as pastas.
- `ntfs/` (`hectare-ntfs`) interpreta os bytes da MFT, a tabela de arquivos do NTFS.
- `ui/` (`hectare-scan-ui`) tem o início, o andamento, os avisos, a aba de erros e as opções de leitura.

Há dois motores, que dão a mesma árvore:

- **Comum:** abre pasta por pasta. Funciona em qualquer disco e sistema.
- **MFT:** lê a tabela de arquivos de um volume NTFS direto do disco. Exige administrador. Se não der, o comum assume, e `Scan::fallback` diz o motivo. Com `Options::elevate`, o Windows pede a permissão, e só um processo auxiliar a recebe.

## Regras

- O resultado é o mesmo com qualquer número de threads.
- Links simbólicos, junções e outros volumes aparecem na lista, mas nunca são seguidos.
- Um problema em um item não interrompe a varredura. Ele é registrado, e a pasta fica marcada como incompleta.
- Um item que some durante a varredura não é um problema, e tem contagem própria.
- Cancelar preserva o que já foi lido.
- O conteúdo dos arquivos nunca é lido. No Windows, alguns são abertos só para perguntar o tamanho.
- Um arquivo que está na nuvem não é baixado.
- Uma pasta ignorada aparece na árvore, marcada e sem conteúdo.
- Todo o `unsafe` fica em `sys/windows/calls.rs`, atrás de funções seguras.
- O volume é aberto só para leitura.
- Só o processo auxiliar recebe poder de administrador, e só depois de um pedido claro. Ele apenas lê a MFT.
- O `hectare-ntfs` não acessa o disco, não usa `unsafe` e não confia nos dados. Um registro estragado vira um erro, sem pânico.

## Como funciona

1. `scan` confere a raiz e inicia as threads.
2. Cada thread pega uma pasta, lê o conteúdo e monta um lote (`worker.rs`).
3. O lote vai por um canal com limite para a dona da árvore, que é a thread que chamou `scan` (`walker.rs`).
4. Só depois disso as subpastas entram na fila. Assim, a pasta-mãe sempre chega antes à árvore.
5. Quem fica sem trabalho rouba pastas das outras threads.

6. No Windows, o tamanho dos arquivos com vários nomes é confirmado no final, com um nome de cada um.

Uma pasta enorme é enviada em partes de 128 KB, por um canal só dela. Enquanto ela chega, a árvore não aceita outra pasta.

| Arquivo | Conteúdo |
| --- | --- |
| `options.rs`, `progress.rs`, `issue.rs` | escolhas, andamento, cancelamento e problemas |
| `ignored.rs` | pastas que não devem ser lidas |
| `watch.rs` | avisos do sistema sobre o que mudou |
| `rescan.rs` | relê algumas pastas e atualiza a árvore |
| `follow.rs` | retratos da árvore durante a leitura |
| `walker.rs`, `worker.rs` | dona da árvore e threads que leem |
| `sys/windows/` | leitura de NTFS e ReFS |
| `sys/linux/` | leitura com `getdents64` e `statx` |
| `sys/portable.rs` | leitura com a biblioteca padrão, para os outros casos |
| `volume.rs` | lista de discos |
| `sys/path.rs` | caminhos longos e nomes especiais do Windows |

### Telas

`ui/src/reader.rs` faz a leitura em segundo plano e guarda o que se sabe dela. As telas só mostram esse estado e repassam os pedidos.

1. `Reader::read` abre o lugar na `Session` e chama `scan` fora da janela.
2. A cada 100 ms, o andamento e o retrato das pastas visíveis vão para a tela.
3. No fim, a árvore pronta toma o lugar do retrato.

- **A tela espera no máximo 100 ms por uma leitura cancelada.** Um pedido que o disco já recebeu não pode ser desfeito, e em um disco lento levou 0,6 s. A tela já mostra a leitura como cancelada, e o resultado entra quando chegar.
- **Uma leitura por vez.** Começar outra ou fechar a janela cancela a anterior.
- **Um lugar que não abre não apaga a leitura anterior dele.**
- **Uma leitura salva entra por `Reader::show_saved`.** Ela interrompe a leitura e o acompanhamento em andamento, e nada nela é relido sozinho. O motivo de uma pasta não ter sido lida não é salvo, e a aba Erros diz isso.
- **Cancelada, a leitura não entra nos recentes.** O tamanho estaria errado.
- **A barra de andamento só aparece em um disco inteiro.** Em uma pasta, não dá para saber o total antes de ler.
- **Na leitura rápida, a tabela só aparece perto do fim.** A MFT não vem em ordem de pastas, e a árvore é montada depois dela. A quantidade e a barra andam desde o começo.

As telas aprovadas estão em `docs/telas.md`.

### Atualização ao vivo

1. `Watch` começa antes da varredura, para que nada do que mudar no meio se perca.
2. Cada aviso vira uma pasta para reler: só a lista dela ou, quando uma pasta chega, tudo que há dentro.
3. `ui/src/reader/live.rs` recolhe os avisos a cada 250 ms e chama `rescan` em segundo plano, com uma thread.
4. A `Session` troca a árvore, e a pasta aberta, a seleção e a lista de limpeza ficam como estavam.

- **O aviso só diz onde olhar.** O valor vem sempre de uma leitura nova. Um aviso repetido ou fora de ordem não estraga nada.
- **Depois de cada releitura há um descanso de 20 vezes o que ela custou, entre 0,5 s e 10 s.** Reler um disco que não para de mudar ocupa no máximo 5% de um núcleo. O mínimo de 0,5 s existe porque a tabela e o gráfico também são refeitos. O limite de 10 s evita que uma pasta enorme, copiada de uma vez, deixe a tela parada por minutos.
- **Se um aviso se perder ou mais de 10 mil pastas estiverem à espera, o acompanhamento para e a tela avisa.** Adivinhar deixaria um número errado sem ninguém saber.
- **A cada 5 s, a identidade do lugar é conferida.** O nome não basta: outro disco pode receber a mesma letra. Quando o lugar volta, tudo nele é relido, porque pode ter mudado em outro computador.
- **Durante a pergunta e a exclusão, nada é trocado.** O que mudar espera.
- **Uma pasta que não abre fica com o valor antigo.** Vale também para o que só a leitura rápida viu.
- **As pastas ignoradas são as da leitura que está na tela.** Mudar a lista vale a partir da próxima.
- **`notify` recebe os avisos.** Cada sistema tem uma chamada própria, e a do Windows exigiria mais `unsafe`.

Medido na Etapa 13, com a janela aberta sobre 100 mil arquivos e 10 mudanças por segundo durante 1 hora: 3,9% de um núcleo em média, e a tabela terminou igual à de uma leitura nova. Sem mudanças, 0,9% de um núcleo.

Com mudanças sem parar, o descanso faz a tela se atualizar a cada 1,5 s com 1 milhão de itens e a cada 5 s ou mais com 3,3 milhões. São estimativas, a partir do custo de trocar a árvore em memória.

### Motor MFT

1. `engine.rs` decide se a MFT pode ser usada. No modo automático, só quando a pasta escolhida é um volume inteiro.
2. `mft/reader.rs` acha todos os pedaços da tabela, a partir do primeiro setor e do primeiro registro.
3. `mft/pipeline.rs` lê blocos de 1 MB em até 8 threads e guarda só o que a árvore precisa. Em HD são só duas threads, e um bloco é lido por vez, na ordem do disco. Um registro gravado pela metade é relido.
4. `mft/assemble.rs` agrupa os itens por pasta, contando quantos cada uma tem, e os entrega a partir da raiz.
5. `mft/sink.rs` recebe os itens e monta a árvore. Com o auxiliar, quem os recebe primeiro é o canal.

Itens cuja pasta não existe mais ficam em `<órfãos>`. Em um disco em uso, alguns aparecem porque a pasta foi criada durante a leitura.

- **A leitura não usa o cache do Windows.** Ele tomaria gigabytes da memória dos outros programas. Por isso o tempo é quase igual na primeira vez e nas seguintes.
- **Blocos de 1 MB.** Com várias leituras ao mesmo tempo, blocos de 2 MB não foram mais rápidos em um SSD, e em um disco lento atrasavam o cancelamento.
- **As threads leem ao mesmo tempo.** Um arquivo aberto do jeito comum atende uma leitura por vez. Por isso o volume é aberto com `FILE_FLAG_OVERLAPPED`.
- **Achar a tabela fica em uma thread à parte.** Em um disco em uso, a primeira leitura da tabela levou até 0,8 s, e as seguintes são rápidas. Assim, cancelar não espera por ela.
- **A posição da tabela vem dos próprios bytes do disco.** O mesmo código lê um disco de verdade e um disco simulado nos testes.
- **Dados em blocos de memória, sem vetores que crescem.** Um vetor que dobra copia tudo e chega a ocupar o triplo.
- **Uma tabela com mais de 1% de registros danificados não é confiável.** O motor comum assume.

### Processo auxiliar

É este mesmo programa, aberto como administrador com um argumento próprio. Por isso, quem usa `Options::elevate` precisa chamar `run_helper` ao começar.

1. `helper.rs` cria o canal, pede a permissão em outra thread e espera o auxiliar.
2. O auxiliar lê a MFT com o mesmo código do motor e envia os itens em mensagens de até 256 KB (`helper/server.rs`).
3. O Hectare confere cada mensagem e monta a árvore enquanto elas chegam (`helper/client.rs`).
4. O auxiliar termina quando acaba ou quando o canal fecha.

| Arquivo | Conteúdo |
| --- | --- |
| `helper/protocol.rs` | formato, limites e conferência das mensagens |
| `sys/windows/pipe.rs` | canal e quem pode usá-lo |
| `sys/windows/elevate.rs`, `process.rs` | pergunta do Windows e o processo aberto |

- **O auxiliar envia itens, e não o acesso ao disco.** Quem lê o disco direto lê o conteúdo de qualquer arquivo.
- **A árvore é montada fora do auxiliar.** Não existem duas árvores na memória.
- **As pastas são numeradas pela ordem de envio.** O número não precisa ir na mensagem.
- **Depois de um cancelamento, o auxiliar tem 100 ms.** Passado esse tempo, vale o que já chegou.

As ameaças e as proteções estão em `docs/seguranca-do-auxiliar.md`.

## Leitor de NTFS

O formato usado e as fontes estão em `docs/formato-ntfs.md`.

| Arquivo de `ntfs/src` | Conteúdo |
| --- | --- |
| `boot.rs` | primeiro setor: tamanhos e posição da MFT |
| `fixup.rs` | marcas de fim de setor |
| `record.rs`, `attribute.rs` | cabeçalho do registro e atributos |
| `name.rs` | nomes e pasta-mãe |
| `runs.rs` | listas de trechos |
| `merge.rs` | o que o arquivo tem, somando os registros dele |

- **Corrige as marcas no próprio bloco.** Evita copiar cada registro.
- **Devolve os nomes em UTF-16.** O motor já tem a conversão.
- **Fluxos extras em um campo separado.** O motor comum não os vê, e os dois motores precisam dar o mesmo total.
- **Os registros de um arquivo se somam em qualquer ordem.** Assim eles podem ser lidos em paralelo.

## Decisões

- **Teto de 32 MB para os lotes.** O tamanho das partes, da fila e o número de threads são conferidos na compilação.
- **A última pasta encontrada é a próxima lida.** A fila fica curta, porque um ramo termina antes de outro começar.
- **`crossbeam-deque` para dividir as pastas.** Uma fila que permite roubo sem trava é difícil de escrever certo.
- **Canal da biblioteca padrão.** Só uma thread recebe, então não é preciso outra dependência.
- **O progresso é consultado, e não enviado.** Quem mostra decide o ritmo, sem atrasar a leitura.
- **Os retratos só existem se alguém pedir.** `Control::follow` diz quais pastas estão à vista. Entre dois retratos passam no mínimo 100 ms e 20 vezes o custo do último, então a leitura atrasa no máximo 5%. `Control::outline` pede também o resumo de uma pasta para o gráfico, dentro do mesmo limite.
- **As pastas ignoradas viram uma árvore de nomes.** Cada pasta lida sabe em que ponto dela está. Fora desses caminhos não há comparação nenhuma.
- **Na MFT, o que está em uma pasta ignorada é lido e descartado.** A tabela é uma só para o disco inteiro. O andamento conta esses itens, e o total final não.
- **Formato `\\?\` no Windows.** Aceita caminhos com mais de 260 caracteres e nomes como `nul` ou terminados em ponto.
- **`FileIdExtdDirectoryInfo` no Windows.** Uma chamada traz centenas de itens, com o espaço no disco e a identidade de cada arquivo. `FileIdBothDirectoryInfo`, mais comum, também busca o nome curto (8.3) e foi dez vezes mais lenta.
- **O tamanho de arquivos com vários nomes é confirmado.** O Windows só atualiza a lista no nome usado para gravar. Os outros mostram o tamanho antigo.
- **Arquivo com conteúdo e sem espaço no disco é aberto.** É assim que aparecem os que o Windows compacta por fora do NTFS (WOF), como os do sistema.
- **Arquivo esparso também é aberto.** A lista pode mostrar zero mesmo quando ele ocupa espaço. O leitor de NTFS revelou o caso.
- **A lista do Windows é conferida posição por posição, em código seguro.** Uma lista estragada vira um problema registrado.
- **O leitor próprio só é usado se funcionar na raiz.** Em exFAT ou discos de rede, vale a leitura portátil, e `Scan::estimates` avisa o que é estimado.
- **`windows-sys` e `rustix`** trazem as chamadas de cada sistema. O primeiro só tem declarações, e o segundo é seguro.
- **`thiserror`** escreve o código repetitivo dos erros. Só nos testes, `tempfile` cria pastas temporárias e `hectare-testkit` traz a varredura simples.

## Como testar

```
cargo test -p hectare-scan -p hectare-ntfs
```

`tests/real_folders.rs` compara a varredura com a simples em pastas temporárias. `src/walker/tests.rs` usa um disco simulado para pastas enormes, falhas e cancelamento. Os testes de `sys/` comparam cada leitor com o portátil.

`tests/live.rs` faz 10 mil mudanças ao acaso em uma pasta temporária e compara a árvore atualizada com uma varredura nova. `HECTARE_SEED` escolhe o primeiro sorteio, e `HECTARE_SEEDS` diz quantos são.

O teste de 10 milhões de itens confere a memória e roda sozinho:

```
cargo test -p hectare-scan --release --lib ten_million -- --ignored --nocapture
```

`src/mft/tests.rs` usa discos simulados: tabela fragmentada, registros danificados ou gravados pela metade, órfãos, círculos e cancelamento. O teste de memória do motor MFT roda sozinho:

```
cargo test -p hectare-scan --release --lib three_million -- --ignored --nocapture
```

`tests/engines.rs` compara os dois motores em volumes de verdade e mede os tempos. Exige administrador e roda no GitHub Actions.

`src/helper/tests.rs` confere as mensagens na memória, e `src/helper/tests/processes.rs` usa dois processos de verdade. Os casos que leem um disco exigem administrador e rodam no GitHub Actions. A pergunta do Windows só aparece para uma pessoa, então precisa de um teste manual.

`tests/ntfs_images.rs` compara o leitor de NTFS com o sistema, em discos criados pelos roteiros de `tests/ntfs_images/`. Os roteiros exigem administrador e só devem rodar em uma máquina descartável. O GitHub Actions faz isso em `.github/workflows/ntfs.yml`, com registros de 1 KB e de 4 KB.

O fuzzing exige o Rust nightly e o `cargo-fuzz`, e também roda no GitHub Actions: 60 segundos por alvo a cada mudança. Antes de fechar uma etapa que mexa no leitor ou nas mensagens, são 3.600 segundos.

```
cd features/scan/ntfs
cargo +nightly fuzz run record
cd ../engine
cargo +nightly fuzz run messages
```

No Windows, criar links simbólicos exige administrador ou o modo de desenvolvedor. Sem isso, o teste avisa e termina. No GitHub Actions, a falta vira erro.

## Medições

Feitas na Etapa 3. Cada tempo é uma mediana. Os programas rodaram alternados, com o mesmo número de threads.

**Windows 11, Ryzen 5 5600X, 12 threads, dados já em memória**

| Pasta | Hectare | dua 3.2.0 | gdu 6.0.0 |
| --- | --- | --- | --- |
| Pasta do Windows em SSD, 380 mil itens | 6,7 s | 6,1 s | 10,7 s |
| SSD inteiro, 3,3 milhões de itens | 26,4 s | 26,3 s | não medido |

**Linux no GitHub Actions, 4 núcleos, 4 threads**

| Pasta | Hectare | dua 3.2.0 | gdu 6.0.0 | parallel-disk-usage |
| --- | --- | --- | --- | --- |
| 400 mil arquivos, em memória | 292 ms | 722 ms | 381 ms | 409 ms |
| 400 mil arquivos, sem cache | 1,26 s | 1,57 s | 1,39 s | 1,37 s |
| `/usr`, em memória | 1,11 s | 1,45 s | 0,97 s | 0,98 s |
| `/usr`, sem cache | 8,94 s | 8,88 s | 6,65 s | 8,79 s |

O `parallel-disk-usage` é o motor do SquirrelDisk. O gdu usa mais tarefas que o número pedido. Com 8 threads, o Hectare lê `/usr` sem cache em 6,47 s, e por isso o padrão é de duas por núcleo.

**HD, pasta com 8,9 mil subpastas, cache ocupado por outros dados**

| Threads | Primeira rodada | Segunda rodada | Em memória |
| --- | --- | --- | --- |
| 1 | 11,1 s | 6,2 s | |
| 2 | 19,2 s | 6,7 s | 735 ms |
| 4 | 6,2 s | 6,0 s | |
| 12 | 9,6 s | 5,8 s | 159 ms |

O cache não pôde ser esvaziado por completo, então os números do HD são aproximados.

**Outros:** com 10 milhões de itens simulados, o pico de memória foi de 1,02 vez a árvore. De 1 para 10 milhões, o tempo cresceu até 10,4 vezes.

**Leitor de NTFS:** 100 mil registros simulados de 1 KB, já em memória, no Ryzen 5 5600X: 6,6 GB por segundo com uma thread e 22 GB por segundo com 4. Para repetir, use `cargo bench -p hectare-ntfs`.

## Limites conhecidos

- **Windows, fora de NTFS e ReFS:** o tamanho em disco é estimado em blocos de 4 KiB, e um arquivo com vários nomes conta em cada um deles.
- **Windows:** fluxos extras de um arquivo não entram na conta, porque a lista só descreve o principal. O leitor de NTFS os vê, mas o motor MFT também os deixa de fora, para dar o mesmo total.
- **Windows:** um arquivo com vários nomes que não puder ser aberto fica com o tamanho da lista, que pode ser antigo.
- **Windows:** se os outros nomes de um arquivo estiverem fora da pasta varrida, a repetição não é percebida, e o tamanho pode ser antigo.
- **Windows:** discos montados em uma pasta, sem letra, não aparecem na lista de discos.
- **Windows:** o motor comum não marca como compactados alguns arquivos que o Windows compacta por fora do NTFS, porque parecem esparsos. O tamanho está certo, e o motor MFT marca.
- **Motor MFT:** mudanças dos últimos segundos podem ainda não estar no disco. Arquivos criados ou apagados durante a leitura podem ficar de fora ou aparecer com o tamanho anterior.
- **Motor MFT:** vê pastas que o Windows não deixa listar, como `System Volume Information`. O total pode ser maior que o do motor comum.
- **Linux:** só as pastas que estão na tela são acompanhadas, porque o sistema limita quantas podem ser.
- **Alguns discos de rede não avisam o que muda.** Neles, o sinal “Ao vivo” não aparece.
- **macOS:** usa a leitura portátil e não tem lista de discos.
- Um item cujos dados não puderam ser lidos não aparece na árvore, só nos problemas.
- Uma leitura presa no sistema, como a de um disco de rede que não responde, atrasa o fim da varredura cancelada. A janela não espera por ela, mas o comando `hectare scan` espera.
- Em uma árvore com muitos milhões de itens, a soma final também entra no tempo do cancelamento.
