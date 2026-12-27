# Hectare: planejamento técnico

24 de dezembro de 2026

O Hectare será um analisador de armazenamento em Rust com interface em GPUI. No Windows, lê a tabela do NTFS, a técnica que torna o WizTree rápido. Em outros discos e sistemas, usa uma varredura comum em paralelo. O plano tem 16 etapas, e a primeira versão utilizável chega na Etapa 10.

As medições deste documento usaram programas descartáveis, fora do projeto.

**Situação:** plano geral aprovado em 24 de dezembro de 2026.

## Recomendações aprovadas

| Decisão | Recomendação | O que muda se você escolher outra |
| --- | --- | --- |
| Sistema principal | Windows primeiro, com Linux e macOS pela varredura comum | priorizar os três por igual adia a primeira versão utilizável |
| Licença | MIT ou Apache-2.0, à escolha de quem usar | GPL-3.0 obrigaria versões derivadas a abrir o código |
| Administrador | só um processo auxiliar lê a MFT; a interface roda sem esse poder | o programa inteiro como administrador é mais simples e mais arriscado |
| Testes no Windows | o plano de cada etapa pede autorização para enviar um branch temporário ao GitHub | sem isso, os testes do Windows dependem do seu computador |

## O que as referências ensinam

| Ferramenta | Melhor ideia | Limitação que o Hectare evita |
| --- | --- | --- |
| WizTree | ler a MFT em vez de abrir pasta por pasta | código fechado, tudo roda como administrador |
| WinDirStat 2 | leitura da MFT aberta, com volta automática ao modo comum | só Windows, um objeto na memória por item |
| dua-cli | roubo de trabalho e árvore compacta | sem interface gráfica e sem MFT |
| gdu | regra fixa para links físicos | três vezes mais memória que o dua |
| SquirrelDisk 2 | gráficos animados e espaço oculto explícito | sem MFT, e o tamanho em disco no Windows é estimado |

Um teste descartável do modelo de dados guardou 1 milhão de itens com 56 MB de pico. O dua usou 76 MB e o gdu, 236 MB, no mesmo computador e com a mesma pasta. O método e os limites dessas medições estão na seção Pesquisa.

A Etapa 5 mediu a MFT em um SSD com 3,5 milhões de itens. Ela foi 6 vezes mais rápida que o motor comum na primeira varredura e 2,8 vezes nas seguintes, com os dados já na memória do Windows. A leitura mudou depois dessa medida, e a repetição no mesmo computador está pendente.

## Arquitetura em resumo

- **Partes separadas.** Ler o disco, guardar a árvore e desenhar a tela ficam em crates diferentes. Só os crates de tela conhecem o GPUI. Cada função do produto tem uma pasta com sua lógica, tela, testes e documentação.
- **Dois motores, uma árvore.** MFT e varredura comum entregam o mesmo resultado, e um serve para conferir o outro.
- **Árvore em vetores contínuos.** Cada item ocupa 32 bytes mais o nome. Guarda o tamanho lógico e o tamanho em disco.
- **Sem trava disputada.** Várias threads leem pastas, e uma só monta a árvore.
- **Interface sempre livre.** Trabalho demorado roda em segundo plano.
- **Limpeza cautelosa.** Lixeira por padrão, pastas do sistema bloqueadas e nova conferência antes de apagar.

## Como a qualidade será verificada

Toda varredura é comparada com uma versão simples, feita só para os testes. No Windows, os dois motores também são comparados entre si. Há testes de unidade, integração, propriedades, fuzzing, desempenho, estresse, regressão e interface, cada um com critério objetivo na seção Testes.

As metas principais são até 64 MB por milhão de itens, varredura comum no máximo 10% mais lenta que o dua e 95% dos quadros da interface em até 16,7 ms.

## Caminho até a versão 1.0

1. **Fundação (etapas 0 a 3).** Organização das pastas, base do projeto, árvore e varredura comum rápida, usada pelo terminal.
2. **Velocidade no Windows (etapas 4 a 6).** Leitor de NTFS, motor MFT e processo auxiliar.
3. **Aplicativo (etapas 7 a 10).** Geometria dos gráficos, identidade visual e telas aprovadas por você, depois janela, tabela e gráficos. Fecha a versão 0.1.
4. **Uso completo (etapas 11 a 14).** Busca, limpeza, atualização ao vivo e comparação entre datas.
5. **Lançamento (etapa 15).** Instalador, documentação e versão 1.0.

**Maiores riscos:** o GPUI ainda muda bastante, o ganho da MFT precisa ser confirmado e apagar arquivos exige cuidado extra. Cada um tem um plano B na etapa correspondente.

# Pesquisa das referências

O código de SquirrelDisk, dua-cli, gdu e WinDirStat foi lido na versão de dezembro de 2026. O WizTree é fechado, então o que se sabe dele vem do próprio fabricante. Cada item traz um grau de certeza: **comprovado** (visto no código), **declarado** (dito pelo autor, sem código para conferir) ou **hipótese** (conclusão nossa, ainda por medir).

## WizTree

O WizTree é rápido porque não percorre pastas: lê a tabela de arquivos do NTFS de uma vez só. O código é fechado, então nada nesta seção é comprovado.

- **Leitura (declarado).** Lê a MFT [diretamente do disco, sem passar pelo Windows](https://diskanalyzer.com/). A leitura rápida [exige administrador](https://diskanalyzer.com/faq). Sem isso, ou fora do NTFS, faz uma varredura comum.
- **Por que é rápido (hipótese apoiada no WinDirStat).** A MFT guarda um registro por arquivo, em geral de 1 KiB, em poucos trechos contíguos. Ler 1 GiB em sequência troca centenas de milhares de aberturas de pasta por poucas leituras grandes. O leitor do WinDirStat, que é aberto, funciona assim.
- **Correção (declarado).** Conta links físicos uma vez só e separa tamanho de espaço alocado. Os metadados do NTFS não aparecem como arquivos, por isso [o total fica um pouco abaixo do que o Windows mostra](https://diskanalyzer.com/faq).
- **Apresentação (declarado).** Árvore, lista plana de arquivos, treemap, tipos de arquivo e filtros. A lista plana mostra [só 1.000 resultados por padrão](https://diskanalyzer.com/guide). A busca de duplicados compara nome, tamanho e data, não o conteúdo.
- **Evolução (declarado).** As [versões de 2026](https://diskanalyzer.com/whats-new) chegaram ao macOS e ao Linux, com leitura direta de NTFS, ext2/3/4 e Btrfs.
- **Desempenho (declarado).** O fabricante anuncia [46 vezes a velocidade do WinDirStat](https://diskanalyzer.com/wiztree-vs-windirstat). A comparação usa o WinDirStat 1.1.2, anterior à leitura de MFT. Contra as versões atuais, esse número não vale.

**Limitações:** código fechado, uso comercial pago e aplicativo inteiro rodando como administrador para ter a velocidade máxima.

## SquirrelDisk

O SquirrelDisk mudou muito: a [versão 2](https://github.com/adileo/squirreldisk/tree/1f13a1487d90df8572a543507533a788207b2e5c) foi reescrita do zero em Rust com egui e OpenGL. Hoje é o concorrente mais próximo da nossa proposta. A licença é AGPL-3.0.

| Aspecto | Como funciona (comprovado) |
| --- | --- |
| Estrutura | Um único crate de cerca de 22 mil linhas. A pasta `scan/` varre, `tree.rs` guarda a árvore, `ui/` desenha, `dupes/` acha duplicados e `safety.rs` protege pastas do sistema |
| Varredura | De 4 a 8 threads tiram pastas de uma fila protegida por `Mutex`. O resultado entra na árvore sob uma trava de escrita ([local.rs](https://github.com/adileo/squirreldisk/blob/1f13a1487d90df8572a543507533a788207b2e5c/src/scan/local.rs)). A ordem em largura faz o gráfico crescer do centro para fora |
| Memória | Guarda no máximo 48 arquivos por pasta. Os demais viram um item “arquivos pequenos”, que é relido do disco ao abrir ([mod.rs](https://github.com/adileo/squirreldisk/blob/1f13a1487d90df8572a543507533a788207b2e5c/src/scan/mod.rs)) |
| Links e erros | Não segue links nem junções. Pasta negada recebe uma marca. Uma falha em uma pasta não derruba a varredura |
| Espaço oculto | A diferença entre o uso do volume e o que foi visto aparece como “Hidden space” |
| Gráficos | Sunburst com shader próprio e treemap squarified. Cada item tem uma chave estável, o que permite animar a transição ao entrar em uma pasta. Itens com menos de 90 pt² são agrupados ([treemap.rs](https://github.com/adileo/squirreldisk/blob/1f13a1487d90df8572a543507533a788207b2e5c/src/ui/treemap.rs)) |
| Atualização | O crate `notify` avisa das mudanças e só a pasta afetada é relida. No Linux, vigia apenas o que está na tela |

**Limitações comprovadas no Windows** ([platform.rs](https://github.com/adileo/squirreldisk/blob/1f13a1487d90df8572a543507533a788207b2e5c/src/scan/platform.rs)):

- Não lê a MFT.
- Estima o espaço alocado arredondando para 4 KiB, em vez de perguntar ao sistema.
- Não reconhece links físicos, então conta em dobro pastas como a WinSxS.

**O que aproveitar:** animação por chave estável, espaço oculto explícito, regras de proteção antes de apagar e a área de coleta antes da limpeza.

## dua-cli

O [dua-cli 3.2](https://github.com/Byron/dua-cli/tree/7d6341390da970f56225d659dbfbe1be66598f10) tem o motor de varredura mais refinado entre os projetos abertos. Ele deixou de usar `jwalk` e `petgraph`, embora o README ainda cite o segundo. A licença é MIT.

- **Roubo de trabalho (comprovado).** O crate [`dua-core`](https://github.com/Byron/dua-cli/blob/7d6341390da970f56225d659dbfbe1be66598f10/crates/dua-lib/src/lib.rs) usa filas do `crossbeam`: cada thread tem a sua e busca trabalho nas outras quando fica ociosa. Threads paradas dormem e são acordadas aos poucos.
- **Lotes e canal limitado (comprovado).** As threads mandam blocos de entradas por um canal com capacidade fixa. Se quem consome atrasa, quem produz espera, e a memória não cresce sem controle.
- **Metadados nativos (comprovado).** No Windows, [`GetFileInformationByHandleEx`](https://github.com/Byron/dua-cli/blob/7d6341390da970f56225d659dbfbe1be66598f10/crates/dua-lib/src/windows.rs) devolve nome, tamanho, espaço alocado e identificador do arquivo em buffers de 64 KiB. Não é preciso abrir cada arquivo. No macOS, usa `getattrlistbulk`.
- **Árvore compacta (comprovado).** Cada item ocupa [48 bytes](https://github.com/Byron/dua-cli/blob/7d6341390da970f56225d659dbfbe1be66598f10/src/traverse.rs) em um vetor contínuo, com índices de 32 bits. Os nomes ficam em um único bloco de bytes.
- **Soma agrupada (comprovado).** Os totais de irmãos são somados antes de subir para as pastas de cima, o que reduz as escritas.
- **Snapshots e comparação (comprovado).** Salva uma varredura em arquivo com verificação de integridade e compara duas delas.
- **Limpeza guiada (comprovado).** `dua clean` acha `node_modules`, `target` e caches do Python, mas exige o arquivo de projeto ao lado para não apagar instalações globais.
- **Interface.** Terminal com painel de itens marcados, busca por padrão e exclusão em várias etapas.

**Limitações comprovadas:** não lê a MFT, não tem interface gráfica e guarda um único tamanho por varredura (real ou alocado, nunca os dois). A primeira ocorrência encontrada de um link físico leva o tamanho. Com várias threads, essa ordem pode mudar entre execuções.

**O que aproveitar:** roubo de trabalho, lotes com canal limitado, árvore em vetor contínuo e snapshots com comparação.

## gdu

O [gdu 6](https://github.com/dundee/gdu/tree/f4f5a56f6608a9c9279abed05550a070724860a7) é escrito em Go e tem a separação mais limpa entre varrer e guardar o resultado. A licença é MIT.

- **Varredura (comprovado).** Uma goroutine por subpasta enquanto houver vaga, com limite de duas por processador. Sem vaga, a própria goroutine continua o trabalho, então ninguém fica esperando ([walk.go](https://github.com/dundee/gdu/blob/f4f5a56f6608a9c9279abed05550a070724860a7/pkg/analyze/walk.go)). Há um modo sequencial para HDs.
- **Destino trocável (comprovado).** O mesmo percurso alimenta a árvore em memória, um banco SQLite ou BadgerDB, ou apenas os totais. A interface `dirSink` separa as duas partes.
- **Leitura no Linux (comprovado).** Chama `getdents64` com buffer de 32 KiB e consulta cada arquivo a partir da pasta já aberta, sem refazer o caminho completo.
- **Links físicos determinísticos (comprovado).** As subpastas são ordenadas por nome antes da contagem. O mesmo link recebe o tamanho em toda execução.
- **Dados compartilhados (comprovado).** `--exclusive-size` mostra só o que seria liberado ao apagar, em Btrfs, XFS e APFS.
- **Apresentação (comprovado).** Terminal com barras proporcionais e marcas de erro por pasta (`!`, `.`, `H`, `e`). Uma interface web nova traz treemap e cores por local, idade ou potencial de limpeza.

**Limitações comprovadas no Windows** ([dir\_windows.go](https://github.com/dundee/gdu/blob/f4f5a56f6608a9c9279abed05550a070724860a7/pkg/analyze/dir_windows.go)): usa o tamanho lógico como uso em disco, não reconhece links físicos e não lê a MFT. Em qualquer sistema, cada arquivo é um objeto separado na memória, o que custa mais que um vetor contínuo.

**O que aproveitar:** destino trocável, contagem determinística de links, marca de “leitura incompleta” que sobe até a raiz e treemap colorido por idade ou por potencial de limpeza.

## WinDirStat

O [WinDirStat 2](https://github.com/windirstat/windirstat/tree/e0078ef38a7d2561434b8803e628a12451d47085) já lê a MFT diretamente, com código aberto. É a melhor fonte para entender a técnica do WizTree. É C++ para Windows, com licença GPL-3.0.

**Leitura da MFT, passo a passo (comprovado em [FinderNtfs.cpp](https://github.com/windirstat/windirstat/blob/e0078ef38a7d2561434b8803e628a12451d47085/windirstat/FinderNtfs.cpp)):**

1. Abre o volume sem cache e pede ao Windows a geometria do NTFS e a lista de trechos onde a MFT está.
2. Lê os trechos em blocos de 4 MiB. Em SSD, vários em paralelo. Em HD, em ordem de posição no disco, para não mover a cabeça à toa.
3. Valida cada registro e corrige os marcadores de setor. Registros danificados são ignorados sem parar a leitura.
4. Extrai nome, pasta-mãe, tamanhos, datas e tipo de link. Nomes curtos do DOS são descartados.
5. Junta os registros de extensão, usados quando um arquivo não cabe em um só.
6. Monta a árvore com um mapa de pasta para filhos. Se algo essencial falhar, volta para a varredura comum.

**Outros pontos comprovados:**

- **Casos especiais do Windows.** Trata compactação WOF, arquivos esparsos, arquivos na nuvem, junções e volumes montados, cada um com regra própria ([FinderBasic.cpp](https://github.com/windirstat/windirstat/blob/e0078ef38a7d2561434b8803e628a12451d47085/windirstat/FinderBasic.cpp)).
- **Threads.** São 4 por padrão, com uma fila central, e o usuário pode mudar.
- **Links físicos.** Ficam em um grupo próprio, `<Hardlinks>`, e o total do disco continua certo.
- **Treemap.** Quatro arranjos (linhas, squarified, Hilbert e Moore) e sombreamento em almofada, calculado pixel a pixel. O arranjo é separado do desenho, e uma grade acelera a busca do item sob o mouse ([TreeMap.cpp](https://github.com/windirstat/windirstat/blob/e0078ef38a7d2561434b8803e628a12451d47085/windirstat/Controls/TreeMap.cpp)).
- **Outras visões.** Sunburst, flame graph, tipos de arquivo, maiores arquivos, duplicados, permissões e busca.
- **Erros.** Cada pasta termina como completa, parcial, ausente ou com falha, e o relatório avisa quando a varredura ficou incompleta.
- **Testes.** Roteiros em PowerShell exercitam o programa inteiro no Windows, inclusive exclusão e varredura.

**Limitações:** só existe para Windows, cada item é um objeto separado na memória, e a leitura rápida exige reabrir o programa inteiro como administrador. O treemap é desenhado pela CPU.

**O que aproveitar:** a sequência de leitura da MFT, o cuidado com HD, a volta automática para a varredura comum, a separação entre arranjo e desenho e a correspondência entre a cor do tipo de arquivo e o treemap.

## Comparação e medições

### O que cada ferramenta tem

| Recurso | WizTree | SquirrelDisk 2 | dua-cli 3.2 | gdu 6 | WinDirStat 2 |
| --- | --- | --- | --- | --- | --- |
| Lê a MFT | sim (declarado) | não | não | não | sim |
| Sem administrador | mais lento | sim | sim | sim | mais lento |
| Tamanho em disco no Windows | sim (declarado) | estimado | sim | usa o lógico | sim |
| Links físicos no Windows | sim (declarado) | não | sim, ordem pode variar | não | sim |
| Treemap | sim | sim | não | só na versão web | sim |
| Sunburst | não encontrado | sim | não | não | sim |
| Comparar duas varreduras | não encontrado | não encontrado | sim | não encontrado | não encontrado |
| Sistemas | Windows, macOS, Linux | Windows, macOS, Linux | Windows, macOS, Linux | Windows, macOS, Linux | Windows |
| Código | fechado | AGPL-3.0 | MIT | MIT | GPL-3.0 |

O espaço livre para o Hectare está na combinação: leitura da MFT, dois tamanhos corretos, comparação entre datas e interface gráfica moderna, sem rodar tudo como administrador. Nenhuma das cinco reúne esses pontos.

### Medições em 1 milhão de itens

Árvore sintética com 100 mil pastas e 900 mil arquivos, em ext4, no Linux, com 4 núcleos. “Teste próprio” é um programa descartável de 120 linhas, feito só para conferir o modelo de dados proposto. Ele não faz parte do projeto.

| Programa | Disco em cache | Sem cache | Pico de memória com a árvore completa |
| --- | --- | --- | --- |
| dua, 4 threads | 0,84 s | 4,7 s | 76 MB (modo interativo) |
| dua, 16 threads | 0,90 s | 3,1 s | não medido |
| gdu, padrão | 1,17 s | 4,9 s | 236 MB (modo interativo) |
| SquirrelDisk, sem janela | 1,78 s | 5,0 s | não comparável |
| `du`, 1 thread | 2,76 s | não medido | não guarda árvore |
| Teste próprio, 1 thread | 4,01 s | não medido | não medido |
| Teste próprio, 4 threads | 1,21 s | 4,9 s | 56 MB |
| Teste próprio, 16 threads | 1,08 s | 3,2 s | não medido |

Com cache, são médias de 5 execuções. Sem cache, são médias de 2 execuções, depois de esvaziar o cache do sistema.

**O que os números mostram:**

- **O modelo de dados funciona.** A árvore com os dois tamanhos coube em 56 MB, e a soma de 1 milhão de itens levou cerca de 10 ms.
- **Mais threads que núcleos ajudam quando o disco é o gargalo.** Sem cache, 16 threads em 4 núcleos cortaram um terço do tempo. Com cache, quase não mudaram o resultado. Em HD o efeito deve ser o contrário, então o Hectare precisa ajustar o número ao disco.
- **O dua é a referência a alcançar.** Ele fez o mesmo trabalho 30% mais rápido que o teste próprio, que não foi otimizado.

**Limites destas medições:** o disco é virtual, os arquivos são sintéticos e nada foi medido no Windows. A velocidade da MFT ainda é hipótese, e a Etapa 5 existe para confirmá-la. No SquirrelDisk, só foi possível ler a árvore inteira pela saída JSON, que aumenta a memória.

## GPUI e crates disponíveis

**GPUI.** A versão 0.3.0 saiu em 9 de dezembro de 2026 em [repositório próprio](https://github.com/zed-industries/gpui), com licença Apache-2.0. Desenha com DirectX 11 no Windows, Metal no macOS e `wgpu` no Linux. Tem ferramentas para testar telas sem abrir janela. Ainda não chegou à versão 1.0, então cada atualização pode quebrar código.

**gpui-kit 1.1.** Reúne tabela virtualizada, árvore, menus e temas prontos, e fixa a versão exata do GPUI.

**Teste feito aqui.** Um programa descartável com GPUI 0.3 e `gpui-kit` 1.1 compilou e abriu janela no Linux com Rust 1.101. O mesmo programa passou na checagem do compilador para Windows, mas ainda não rodou lá. Ele desenhou uma grade de retângulos para medir o custo de cada quadro no processador:

| Retângulos por quadro | Tempo mediano | Pior caso |
| --- | --- | --- |
| 2 mil | 0,28 ms | 0,37 ms |
| 10 mil | 1,4 ms | 2,2 ms |
| 50 mil | 6,5 ms | 13 ms |

Um quadro a 60 Hz tem 16,7 ms, então o limite de 10 mil retângulos deixa boa folga. O custo na placa de vídeo não foi medido, porque este ambiente não tem uma.

**Custo de compilação.** São cerca de 800 pacotes. A compilação completa levou 3 minutos em modo de desenvolvimento e quase 11 em modo final, com 4 núcleos. Por isso os crates sem interface são separados: seus testes compilam sem o GPUI.

**Crates de NTFS avaliados:**

| Crate | Ponto forte | Por que não serve como base |
| --- | --- | --- |
| [`ntfs-reader`](https://crates.io/crates/ntfs-reader) 0.6 | feito para listar a MFT inteira | lê a tabela duas vezes, sem paralelismo, e não informa o tamanho em disco |
| [`ntfs`](https://crates.io/crates/ntfs) 0.4 | implementação portátil do sistema de arquivos | feito para navegar por arquivos, não para ler a tabela inteira |
| [`mft`](https://crates.io/crates/mft) 0.11 | análise forense | o foco é detalhar cada registro, não a velocidade |
| [`usn-journal-rs`](https://crates.io/crates/usn-journal-rs) 0.5 | lê o diário de mudanças | candidato para o experimento da Etapa 14 |

A conclusão sobre `ntfs-reader` vem do código. As de `ntfs` e `mft` vêm da documentação, sem medição.

## Fontes

**Código lido, na versão exata:**

- [SquirrelDisk](https://github.com/adileo/squirreldisk/tree/1f13a1487d90df8572a543507533a788207b2e5c)
- [dua-cli](https://github.com/Byron/dua-cli/tree/7d6341390da970f56225d659dbfbe1be66598f10)
- [gdu](https://github.com/dundee/gdu/tree/f4f5a56f6608a9c9279abed05550a070724860a7)
- [WinDirStat](https://github.com/windirstat/windirstat/tree/e0078ef38a7d2561434b8803e628a12451d47085)
- [GPUI](https://github.com/zed-industries/gpui/tree/cdd4e3f8a47e338e8a0f0142f8072668e9612cc6)

**WizTree:** [página oficial](https://diskanalyzer.com/), [perguntas frequentes](https://diskanalyzer.com/faq), [guia](https://diskanalyzer.com/guide) e [novidades](https://diskanalyzer.com/whats-new).

**Windows e NTFS:**

- [CreateFile e acesso direto a volumes](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew): exige administrador.
- [ReadDirectoryChangesW](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-readdirectorychangesw): os avisos podem se perder, e o programa precisa reler a pasta.
- [Por que o tamanho na pasta pode estar desatualizado](https://devblogs.microsoft.com/oldnewthing/20111226-00/?p=8813), sobretudo em links físicos.

**Testes:** [máquinas do GitHub Actions](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), gratuitas em repositórios públicos e com administrador no Windows.

**Não consultado:** as listas de problemas relatados por usuários (issues) dos projetos, porque o acesso não estava disponível neste ambiente.

# Arquitetura

## Visão geral

O Hectare é um workspace Rust com crates pequenos, cada um com uma única responsabilidade. A regra central é que ler o disco, guardar a árvore e desenhar a tela não se misturam. Assim, quase tudo pode ser testado sem janela e sem Windows.

*Diagrama: A árvore em hectare-core separa a leitura do disco da interface (Crates do Hectare e o sentido dos dados entre eles)*

Disco: pastas, tabela MFT e avisos de mudança\
hectare-scan · Motor comum: lê pastas em paralelo · Motor MFT: lê a tabela do NTFS · Progresso, cancelamento e mudanças ao vivo\
hectare-ntfs · Interpreta os bytes da MFT · Não acessa o disco\
lotes de itens\
hectare-core · Árvore em vetores contínuos, somas, ordenação e links físicos · Não conhece disco, sistema operacional nem interface\
hectare-viz · Treemap e sunburst · Só geometria e cores\
hectare-analyze · Busca e filtros · Maiores, tipos, idade\
hectare-ops · Lixeira e exclusão · Caminhos protegidos\
hectare-snapshot · Salvar e reabrir · Comparar duas datas\
Telas: um crate -ui por fatia · Discos, tabela, gráficos, busca, limpeza e comparação · Visual comum em hectare-design · Seleção e pasta atual em hectare-session\
hectare-cli · Comandos do terminal · JSON e medições\
hectare-app · Abre a janela e junta as telas das fatias

| Crate | Responsabilidade | Não pode | Etapa |
| --- | --- | --- | --- |
| `hectare-core` | árvore, somas, ordenação, links físicos | acessar disco ou sistema | 0 e 1 |
| `hectare-testkit` | conferir as regras de pastas, gerar árvores de teste e comparar resultados com uma varredura simples | ir para o programa final | 0 e 1 |
| `hectare-scan` | motores de varredura, volumes, progresso, mudanças ao vivo | conhecer a interface | 2 |
| `hectare-cli` | varredura no terminal, JSON, medições | ter regra de negócio própria | 2 |
| `hectare-ntfs` | interpretar bytes do NTFS | acessar disco ou usar `unsafe` | 4 |
| `hectare-viz` | arranjo do treemap e do sunburst, busca por posição | depender do GPUI | 7 |
| `hectare-design` | cores, letras, espaçamentos e componentes comuns | conhecer varredura ou exclusão | 9 |
| `hectare-session` | árvore aberta, pasta atual e seleção, compartilhadas pelas telas | desenhar tela | 9 |
| `hectare-app` | abrir a janela e juntar as telas | conter regra de alguma fatia | 9 |
| `hectare-analyze` | busca, filtros, maiores arquivos, tipos, idade | alterar a árvore | 11 |
| `hectare-ops` | Lixeira, exclusão, abrir no gerenciador, proteções | decidir sem confirmação da interface | 12 |
| `hectare-snapshot` | salvar, abrir e comparar | alterar a árvore atual | 14 |
| crates `-ui` | telas de cada fatia | conter regra de varredura ou de exclusão | 9 a 14 |

Cada crate nasce na etapa indicada, nunca antes. O compilador impede dependências em círculo.

## Organização das pastas

O projeto é organizado em fatias verticais. Cada função do produto tem uma pasta com tudo que é dela: lógica, tela, testes e documentação. Esta é a proposta inicial. A parte A da Etapa 0 detalha a estrutura e passa pela sua aprovação antes de qualquer pasta ser criada.

```
hectare/
├── apps/
│   ├── desktop/          hectare-app: abre a janela e junta as fatias
│   └── cli/              hectare-cli: comandos do terminal
├── features/             uma pasta por função do produto
│   ├── scan/             escolher o disco e varrer
│   │   ├── README.md     o que faz, regras, decisões, como testar
│   │   ├── docs/         telas aprovadas e detalhes técnicos
│   │   ├── engine/       hectare-scan
│   │   │   ├── src/      código com os testes de unidade ao lado
│   │   │   ├── tests/    testes de integração
│   │   │   └── benches/  medições de desempenho
│   │   ├── ntfs/         hectare-ntfs, com fuzz/
│   │   └── ui/           hectare-scan-ui: telas, textos e testes
│   ├── explore/          tabela e tela de exploração
│   │   └── ui/           hectare-explore-ui
│   ├── analyze/          busca, maiores arquivos, tipos, idade
│   │   ├── logic/        hectare-analyze
│   │   └── ui/           hectare-analyze-ui
│   ├── cleanup/          Lixeira e exclusão
│   │   ├── logic/        hectare-ops
│   │   └── ui/           hectare-ops-ui
│   └── compare/          salvar e comparar datas
│       ├── logic/        hectare-snapshot
│       └── ui/           hectare-snapshot-ui
├── shared/               só o que duas ou mais fatias usam
│   ├── core/             hectare-core
│   ├── session/          hectare-session
│   ├── design/           hectare-design
│   ├── viz/              hectare-viz
│   ├── charts/           hectare-charts
│   └── testkit/          hectare-testkit
└── docs/                 só o que vale para o projeto inteiro
    ├── organizacao.md
    ├── decisoes/
    └── planejamento/
```

Todas as fatias seguem o modelo de `scan/`, com `README.md`, `docs/` e testes, mesmo quando a árvore acima não repete isso.

**Regras:**

1. **Uma fatia não depende de outra.** O que duas precisam sobe para `shared/`, com justificativa. Um teste automático confere isso.
2. **Teste perto do código.** O de unidade fica junto do arquivo testado. Integração, medições e fuzzing ficam no próprio crate.
3. **Documentação perto do código.** Cada fatia tem um `README.md`. Funções públicas têm comentários de documentação. A pasta `docs/` da raiz guarda só o que é geral.
4. **Lógica e tela são crates vizinhos.** Assim a lógica é testada sem compilar os cerca de 800 pacotes da interface.
5. **Nomes.** Pastas e código em inglês, como é comum em Rust. Documentação em português.

## Modelo de dados

A árvore inteira fica em poucos vetores, divididos em blocos de 65.536 itens, com índices de 32 bits no lugar de ponteiros. Isso reduz a memória, evita uma alocação por arquivo e deixa a soma dos tamanhos muito rápida. Os blocos permitem crescer sem copiar o que já foi guardado.

| Estrutura | Conteúdo | Tamanho |
| --- | --- | --- |
| `Node` (um por item) | tamanho em disco, tamanho lógico, pasta-mãe, posição do nome, data ou índice da pasta, marcas, extensão | 32 bytes |
| `DirInfo` (um por pasta) | primeiro filho, número de filhos, total de arquivos, total de pastas, data mais recente | até 32 bytes |
| `NameArena` | todos os nomes em sequência, com o comprimento na frente | tamanho do nome + 1 a 2 bytes |
| `ExtTable` | cada extensão guardada uma única vez | desprezível |

**Regras que valem sempre, verificadas nos testes:**

1. A pasta-mãe tem índice menor que o de qualquer filho. Por isso a soma dos tamanhos é uma única passada do fim para o começo, sem recursão.
2. Os filhos de uma pasta ocupam posições vizinhas, então abrir uma pasta é ler um trecho do vetor.
3. O total de uma pasta é igual à soma dos filhos, tanto no tamanho em disco quanto no lógico.
4. Toda pasta que não foi lida por completo marca a si mesma e as pastas acima dela como incompletas.
5. Somas e índices usam operações com verificação de estouro. Ao passar do limite de 4,29 bilhões de itens, a varredura termina com erro claro, nunca com número errado.

**Os dois tamanhos aparecem no produto.** O tamanho lógico é o conteúdo do arquivo. O tamanho em disco é o espaço que ele ocupa de verdade, e difere em arquivos compactados, esparsos ou guardados só na nuvem. O padrão da interface é o tamanho em disco, porque é ele que se recupera ao apagar.

**Nomes.** No Windows, nomes podem conter UTF-16 inválido. Eles são guardados em WTF-8, que preserva o nome original. No Linux e no macOS são guardados os bytes originais. A conversão para texto acontece só na tela.

**Links físicos.** O mesmo arquivo com vários nomes conta uma vez só. Durante a varredura, o primeiro nome encontrado recebe o tamanho. No fim, a regra passa a ser fixa: recebe o tamanho o primeiro nome em ordem de caminho. Assim, duas varreduras do mesmo disco dão o mesmo resultado. Os outros nomes aparecem como compartilhados.

**Mudanças depois da varredura.** Itens removidos são marcados como vazios. Uma pasta relida ganha um novo trecho no fim do vetor. Quando mais de 25% do vetor estiver vazio, a árvore é compactada em segundo plano, a partir da Etapa 13.

## Motores de varredura

Há dois motores, e os dois entregam os mesmos dados à mesma árvore. A interface não sabe qual foi usado, a não ser para informar a pessoa.

### Motor comum: pastas em paralelo

Funciona em qualquer sistema de arquivos, sem privilégio especial.

1. Cada thread pega uma pasta, lê todas as entradas e monta um lote.
2. O lote vai por um canal com limite para uma única thread, dona da árvore. Não há trava sobre a árvore.
3. Só depois de enviar o lote a thread libera as subpastas para as demais. Isso garante que a pasta-mãe sempre chegue antes dos filhos.
4. Quem fica sem trabalho rouba pastas das outras threads (`crossbeam-deque`).

| Sistema | Chamadas usadas | Por quê |
| --- | --- | --- |
| Windows | `GetFileInformationByHandleEx` com `FileIdExtdDirectoryInfo` e buffer de 64 KiB | uma chamada traz centenas de entradas, já com os dois tamanhos e o identificador do arquivo, também em ReFS; `FileIdBothDirectoryInfo` busca o nome curto de cada item e foi dez vezes mais lenta |
| Linux | `openat`, `getdents64` e `statx` por meio de `rustix` | evita remontar o caminho completo e pede só os campos necessários |
| macOS (depois da versão 1) | `getattrlistbulk` | traz atributos em lote, como no Windows; até lá usa a leitura portátil |

**Número de threads.** Duas por núcleo, com máximo de 32, em qualquer disco. A ideia inicial era usar 1 ou 2 em HD, mas nas medições da Etapa 3 ele não ficou mais lento com 12 threads, e com os dados já na memória ficou mais de quatro vezes mais rápido. No Linux, com 4 núcleos e sem cache, passar de 4 para 8 threads cortou 28% do tempo.

### Motor MFT: leitura direta do NTFS

A MFT é a tabela em que o NTFS guarda um registro por arquivo. Ler a tabela em sequência evita abrir cada pasta.

1. Abre o volume (exige administrador) e obtém os trechos da MFT.
2. Lê blocos de 1 MiB, em paralelo em SSD e em ordem no HD.
3. Várias threads validam e interpretam os registros, em uma única passada pelo disco.
4. Junta os registros de extensão e descarta nomes DOS.
5. Agrupa os itens por pasta com ordenação por contagem, sem mapa de hash, e entrega a árvore na ordem exigida pelo modelo.
6. Itens cuja pasta-mãe não existe vão para um grupo “órfãos”, visível para a pessoa.

Se o volume não for NTFS, se a permissão for negada ou se a tabela estiver inconsistente, o Hectare usa o motor comum e diz o motivo.

### Regras dos dois motores

- Links simbólicos, junções e pontos de montagem aparecem na lista, mas nunca são seguidos. Isso evita ciclos e contagem dupla.
- Arquivos que estão só na nuvem nunca são abertos, para não disparar downloads.
- A varredura fica no volume escolhido, salvo pedido explícito.
- Cancelar responde em até 200 ms.
- O progresso traz itens, bytes, erros e pasta atual, em no máximo 10 atualizações por segundo.

## Agregação, atualização e snapshots

**Agregação.** Durante a varredura, a thread dona da árvore mantém os totais dos primeiros níveis, para a tela mostrar números parciais. No fim, a passada única calcula os totais exatos. Ordenação por tamanho é feita só na pasta que está aberta. Maiores arquivos, tipos de arquivo e faixas de idade são calculados sob demanda, em segundo plano.

**Entrega para a interface.** Enquanto a varredura roda, a tela recebe um retrato pequeno e limitado (a pasta aberta e os maiores itens dela) cerca de 10 vezes por segundo. No fim, recebe a árvore completa por `Arc`, sem cópia.

**Atualização após a varredura.** Em três níveis, do simples ao avançado:

1. **Reler uma pasta.** Relê só o trecho escolhido e corrige os totais acima dele.
2. **Observar mudanças.** O sistema avisa quais pastas mudaram, e o Hectare relê só elas, agrupadas em intervalos de 500 ms. Se o sistema perder avisos, a árvore é marcada como desatualizada e a tela sugere nova varredura. Nunca mostra um número errado como certo.
3. **Diário do NTFS (USN).** Permitiria reabrir um disco e aplicar só o que mudou. Entra como experimento na Etapa 14, com decisão baseada em medição.

**Cache.** Não haverá cache oculto. Reaproveitar uma varredura antiga em silêncio mostraria números velhos. Em vez disso, a pessoa pode salvar um **snapshot**, um arquivo compactado com a árvore, a data e o volume. Serve para reabrir sem varrer e para comparar duas datas (“o que cresceu”).

**Formato do snapshot.** Identificador, versão, seções com tamanho e verificação de integridade, compactadas com `zstd`. Quem lê valida tudo antes de reservar memória, porque o arquivo pode estar corrompido ou ter sido alterado.

## Interface com GPUI

**Base.** GPUI 0.3 com os componentes do `gpui-kit` 1.1 (tabela, árvore, temas, menus). As versões ficam fixas (`=`), porque o GPUI ainda não chegou à versão 1.0 e pode mudar. Só `hectare-app`, `hectare-design`, `hectare-session` e os crates `-ui` conhecem o GPUI. Uma mudança incompatível não chega à lógica.

**Visual.** O que está abaixo descreve funções, não aparência. Identidade visual, componentes e telas são definidos com você na Etapa 8, em rodadas de validação. Nenhuma tela é programada antes disso.

**Organização da tela principal:**

| Área | Conteúdo |
| --- | --- |
| Barra superior | volumes com espaço usado e livre, caminho atual clicável, busca, varrer e parar |
| Lado esquerdo | tabela em árvore com nome, tamanho, porcentagem, itens e data |
| Lado direito | gráfico: treemap (padrão) ou sunburst |
| Abas | maiores arquivos, tipos de arquivo, idade, erros da varredura, comparação |
| Barra inferior | progresso, motor em uso, itens lidos, erros, seleção |

**Seleção única.** Tabela, gráfico e listas compartilham a mesma seleção e a mesma pasta atual. Clicar em um lugar atualiza os outros.

**Estado.** `AppModel` guarda a sessão atual. As telas observam o modelo e nunca alteram a árvore. Trabalho demorado (varredura, arranjo do treemap, filtros, exclusão) roda fora da thread da interface, e resultados que chegam tarde são descartados por número de geração.

**Tabela.** Virtualizada, então só as linhas visíveis são criadas. As pastas abertas formam uma lista plana de linhas, atualizada ao abrir ou fechar.

**Treemap.** Usa o algoritmo squarified, que mantém os retângulos próximos do quadrado. `hectare-viz` calcula os retângulos em segundo plano e o GPUI só pinta.

- No máximo 10 mil retângulos por quadro. Itens menores que 3 pixels viram um bloco “itens menores”, que mantém a área correta.
- A busca do item sob o mouse desce pela hierarquia, sem testar todos os retângulos.
- Cores por tipo de arquivo, por idade ou por profundidade, com paleta segura para daltonismo.
- Clique seleciona, duplo clique entra, Backspace volta. A transição dura até 200 ms e respeita a opção do sistema de reduzir movimento.

**Sunburst.** Anéis por profundidade, até 6 níveis e 3 mil arcos. É melhor para mostrar hierarquia. O treemap é melhor para achar o que é grande.

**Espaço que não aparece.** Quando a soma dos arquivos é menor que o espaço usado do volume, a diferença aparece como “não identificado”, com explicação. As causas comuns são pastas sem permissão, pontos de restauração e metadados.

**Idiomas e acessibilidade.** Português do Brasil e inglês desde a primeira tela. Tudo que o gráfico mostra também está na tabela, e todas as ações funcionam pelo teclado.

## Erros, segurança e dependências

### Tratamento de erros

- Um item com problema nunca interrompe a varredura. Ele vira um `ScanIssue` com caminho, operação e código do sistema.
- Os 10 mil primeiros problemas são guardados com detalhes. Depois disso, só a contagem por tipo aumenta, para limitar a memória.
- Arquivo que sumiu durante a varredura é situação esperada, contada à parte.
- Só falhas na raiz (disco inexistente ou desconectado) encerram a varredura, preservando o que já foi lido.
- Bibliotecas devolvem erros com tipo próprio (`thiserror`). `unwrap` e `expect` são proibidos por lint fora dos testes.
- Registros técnicos (`tracing`) ficam no computador. Não há telemetria.

### Administrador só para ler a MFT

A interface nunca roda como administrador. Quando a pessoa pede a varredura rápida, o Windows mostra a confirmação de sempre, e um processo auxiliar separado lê a MFT.

- É o mesmo executável, iniciado em um modo que só sabe ler a MFT de um volume. Não escreve nem apaga nada.
- Os dados voltam por um canal interno com nome aleatório, aberto só para o usuário atual e com conferência do processo do outro lado.
- As mensagens têm versão e limite de tamanho, e a interface valida tudo.
- Se a pessoa recusar, a varredura comum começa sozinha.

Reabrir o programa inteiro como administrador, como faz o WinDirStat, seria mais simples. Porém, daria poderes demais à parte que mostra e apaga arquivos.

### Apagar com segurança

- O padrão é a Lixeira. A exclusão definitiva exige confirmação com lista e tamanho total.
- Antes de apagar, o Hectare confere se o arquivo ainda é o mesmo que foi varrido.
- Pastas do sistema ficam bloqueadas, e links são removidos sem tocar no destino.
- A árvore só muda depois que o sistema confirma a operação.

### Dependências

Cada uma só entra na etapa que precisa dela, com a justificativa no plano da etapa.

| Dependência | Uso | Por que não escrever |
| --- | --- | --- |
| `gpui`, `gpui-kit` | interface | é a tecnologia escolhida |
| `crossbeam-deque` | fila de trabalho | uma fila com roubo e sem trava é difícil de acertar |
| `rustix` | chamadas do Linux | API segura, sem custo extra |
| `windows-sys` | chamadas do Windows | só declarações, compila rápido |
| `thiserror` | erros | padrão da comunidade |
| `serde`, `serde_json` | temas e preferências | já vêm com o `gpui-kit` |
| `sys-locale`, `jiff` | idioma do sistema e datas no fuso local | já vêm com o `gpui-kit` |
| `embed-resource` | ícone do programa no Windows | já vem com o `gpui-kit` |
| `zstd` | snapshots | compactação madura |
| `notify` | avisos de mudança | cobre os três sistemas |
| `trash` | Lixeira | regras diferentes em cada sistema |
| `rust-i18n` | idiomas | já vem com o `gpui-kit` |
| `proptest`, `criterion`, `tempfile`, `cargo-fuzz` | testes | não vão para o programa final |

`cargo-deny` verifica licenças e falhas conhecidas a cada mudança. **Código inseguro** (`unsafe`) só é aceito em dois arquivos, `calls.rs` do `hectare-scan` e `recycle.rs` do `hectare-ops`, com comentário explicando por que é correto. Os demais crates usam `#![forbid(unsafe_code)]`.

## Registro das decisões

Uma decisão desta lista só muda com justificativa e nova aprovação.

| Nº | Decisão | Alternativa descartada e motivo |
| --- | --- | --- |
| D1 | Windows primeiro, com Linux e macOS pelo motor comum | três leitores nativos de uma vez: triplica o trabalho antes de haver produto |
| D2 | Licença MIT ou Apache-2.0, sem copiar código das referências | GPL-3.0: permitiria usar trechos do WinDirStat, mas obriga quem derivar a usar a mesma licença |
| D3 | Leitor de NTFS próprio | `ntfs-reader`: lê a MFT duas vezes, em sequência, e não informa o tamanho em disco; comparado só no planejamento |
| D4 | Varredura própria | `dua-core`: uma alocação por item, e os atributos do Windows ficam em API instável |
| D5 | Uma thread dona da árvore, com lotes por canal | árvore com trava (SquirrelDisk): as threads disputam a mesma trava |
| D6 | Vetores contínuos com índices `u32` | um objeto por item (gdu, WinDirStat): mais memória e acesso mais lento |
| D7 | Tamanho em disco como padrão, com o lógico ao lado | só o lógico: erra em arquivos compactados e na nuvem |
| D8 | Processo auxiliar para a MFT | programa inteiro como administrador: risco desnecessário |
| D9 | Snapshot explícito | cache automático: mostraria dados velhos sem avisar |
| D10 | `gpui-kit` com versão fixa | só GPUI puro: obrigaria a escrever tabela, menus e temas |
| D11 | Treemap squarified como padrão | “slice and dice”: retângulos finos e difíceis de comparar |
| D12 | Threads do sistema na varredura | `async`: leitura de pastas é bloqueante, então não há ganho |
| D13 | Crates criados só na etapa que os usa | estrutura completa vazia no início: contraria a regra do projeto |
| D14 | Pastas em fatias verticais, com testes e documentação em cada fatia | pastas por camada técnica: uma mudança simples passaria por várias pastas distantes |
| D15 | Lógica e tela de cada fatia em crates vizinhos | um crate só por fatia: testar a lógica exigiria compilar a interface inteira |
| D16 | Visual aprovado em protótipos antes do código de tela | desenhar direto em GPUI: cada ajuste de gosto custaria refazer código e testes |

# Testes e qualidade

O princípio é ter sempre uma segunda opinião. Todo resultado da varredura é comparado com uma varredura simples, de uma thread, escrita só para os testes. Se as duas divergirem, há erro.

## Categorias e critérios de aprovação

Uma etapa só pode ser apresentada para aprovação quando todos os critérios aplicáveis a ela passam.

| Categoria | O que verifica | Ferramenta | Critério de aprovação |
| --- | --- | --- | --- |
| Unidade | cada função e regra isolada | `cargo test` | 100% passam, sem testes ignorados sem motivo escrito |
| Integração | varredura de pastas reais, linha de comando, processo auxiliar | `cargo test`, `tempfile` | total, contagem e lista de itens idênticos à varredura simples |
| Propriedades | regras do modelo com milhares de árvores aleatórias | `proptest` | 1.000 casos por regra a cada mudança, 100 mil antes de fechar a etapa, zero falhas |
| Fuzzing | bytes arbitrários no leitor de NTFS, nos snapshots e no canal do processo auxiliar | `cargo-fuzz` | 60 s por alvo a cada mudança e 1 hora antes de fechar a etapa, sem travar, sem pânico e com memória limitada |
| Desempenho | tempo, memória e uso de CPU | `criterion` e um medidor próprio de tempo e pico de memória | metas da tabela abaixo |
| Estresse | 1, 5 e 10 milhões de itens, 10 mil níveis de pasta, 1 milhão de arquivos em uma pasta | gerador do `hectare-testkit` | termina, com resultado exato e memória dentro da meta |
| Regressão | todo erro corrigido ganha um teste que falhava antes | `cargo test` | nenhum teste antigo quebra, e nenhuma medição piora mais de 10% sem justificativa |
| Interface | estado, seleção, teclado, telas em claro e escuro | ferramentas de teste do GPUI | 100% passam, e as imagens das telas são conferidas em cada mudança |
| Qualidade | formatação, avisos, licenças, documentação | `fmt`, `clippy`, `cargo-deny`, `cargo doc` | zero avisos |

**Onde ficam.** Cada teste mora na fatia que ele verifica: o de unidade ao lado do arquivo testado, os demais dentro do mesmo crate. Só o gerador de dados é comum, em `shared/testkit`.

**Cobertura.** Os crates de lógica (`hectare-core`, `hectare-ntfs`, `hectare-viz`, `hectare-analyze`, `hectare-ops` e `hectare-snapshot`) devem ter pelo menos 90% das linhas cobertas, e `hectare-scan`, 80%. A interface não tem meta de cobertura, porque o número alto ali diz pouco. Cobertura é um mínimo, não uma prova de qualidade.

## Metas de desempenho

As metas saem das medições da seção Pesquisa. Onde o computador influencia muito, a meta é relativa a outra ferramenta, medida na mesma máquina e no mesmo dia.

| Medida | Meta | Etapa |
| --- | --- | --- |
| Memória da árvore | até 64 MB por milhão de itens, com nomes de 18 bytes em média | 1 |
| Soma de 1 milhão de itens | até 25 ms | 1 |
| Varredura comum no Linux | no máximo 10% mais lenta que o dua com o mesmo número de threads | 3 |
| Pico de memória da varredura | até 1,3 vez a memória da árvore, mais 32 MB | 3 |
| Crescimento de 1 para 10 milhões de itens | tempo e memória crescem no máximo 12 vezes | 3 |
| Interpretação da MFT, já em memória | pelo menos 1 GB/s com 4 núcleos | 4 |
| Varredura pela MFT no Windows | pelo menos 5 vezes mais rápida que o motor comum, em SSD com 1 milhão de arquivos | 5 |
| Arranjo de 10 mil retângulos | até 5 ms | 7 |
| Janela pronta para uso | até 1 s | 9 |
| Quadro da interface durante a varredura | 95% dos quadros em até 16,7 ms, sem travas acima de 100 ms | 10 |
| Filtro em 1 milhão de itens | até 100 ms | 11 |
| Abrir um snapshot de 1 milhão de itens | até 500 ms | 14 |

As metas das Etapas 4, 5, 11 e 14 são estimativas, porque ainda não há medição que as sustente. Se uma delas se mostrar errada, a etapa apresenta os números e propõe outra meta. Nenhuma meta é afrouxada em silêncio.

## Casos extremos

| Caso | Como é criado | Resultado esperado |
| --- | --- | --- |
| Pasta vazia | pasta temporária | tamanho zero, sem erro |
| Arquivo muito grande | arquivo esparso de 8 TiB | tamanho lógico de 8 TiB e tamanho em disco próximo de zero |
| Caracteres especiais | emoji, acentos compostos, quebra de linha, bytes inválidos em UTF-8 e UTF-16 | nome preservado, tela mostra uma versão legível |
| Caminho muito longo | mais de 260 caracteres no Windows e mais de 4.096 no Linux | itens encontrados normalmente |
| Sem permissão de leitura | pasta negada, com teste rodando como usuário comum | pasta marcada como incompleta, e o resto é lido |
| Links simbólicos | para arquivo, para pasta, quebrado e em ciclo | listados, não seguidos, e a varredura termina |
| Junções e volumes montados | criados na máquina Windows de teste | listados, não seguidos |
| Links físicos | 3 nomes para o mesmo arquivo, em pastas diferentes | contam uma vez, sempre no mesmo nome |
| Arquivo removido durante a varredura | outra thread apaga e cria itens sem parar | termina sem pânico, com totais coerentes entre pastas e filhos |
| Disco ou pasta inacessível | caminho inexistente e volume removido no meio | erro claro, com o que já foi lido preservado |
| Sistemas de arquivos diferentes | ext4, tmpfs, Btrfs, NTFS, exFAT e ReFS, conforme a máquina | mesmos resultados da varredura simples |
| Valores extremos | soma perto do limite de 64 bits, contagem perto do limite de 32 bits | erro claro, nunca número errado |
| Arquivos só na nuvem | item com os atributos usados pelo OneDrive | não é aberto, tamanho em disco correto |
| Compactados e esparsos no NTFS | `compact`, WOF e `fsutil` | tamanho em disco igual ao do Windows Explorer |

Os casos de contagem extrema usam limites reduzidos só nos testes, porque criar bilhões de arquivos não é viável.

## Como testar a MFT

1. **Registros montados à mão**, em bytes, para cada tipo de atributo e cada erro possível.
2. **Volumes NTFS em arquivo**, criados no Linux com `mkntfs` e preenchidos com `ntfs-3g`. O leitor e a montagem do Linux precisam concordar. Isso já foi conferido neste ambiente: criar, montar e gravar funciona.
3. **Volume virtual no Windows** (VHD), varrido pelos dois motores. Nomes, tamanhos e contagens precisam ser idênticos.
4. **Disco real da pessoa**, comparado com o WizTree e com o Windows. Diferença de até 0,1% no total, com qualquer sobra explicada.

## Onde os testes rodam

| Ambiente | O que cobre |
| --- | --- |
| Ambiente de desenvolvimento (Linux) | tudo, menos executar código do Windows e usar placa de vídeo; o compilador já confere aqui os tipos do código do Windows |
| GitHub Actions, Windows e Linux | compilação, testes e leitura da MFT com administrador |
| Seu computador Windows | uso real, fluidez da interface e disco cheio de verdade |

O código do Windows pode ser verificado pelo compilador no ambiente de desenvolvimento, mas não roda nele. Para testá-lo no GitHub Actions, é preciso enviar um branch temporário ao repositório. Como nenhum envio é feito sem aprovação, o plano detalhado de cada etapa trará esse pedido. Aprovar o plano autoriza só o branch daquela etapa.

As máquinas do GitHub variam de velocidade. Elas verificam se o resultado está certo e apontam pioras grandes, mas as metas de tempo são medidas em máquina fixa.

# Etapas de implementação

São 16 etapas, da base do projeto até a versão 1.0. O primeiro resultado que você pode abrir e usar chega na Etapa 10. As telas só são programadas depois que você aprovar o visual, na Etapa 8. Cada etapa só começa depois que a anterior foi implementada, testada, validada e aprovada por você.

## Sequência e dependências

| Etapa | Entrega | Depende de |
| --- | --- | --- |
| 0. Organização e base do projeto | estrutura de pastas aprovada por você, depois repositório pronto | aprovação deste plano |
| 1. Árvore e somas | `hectare-core` e gerador de testes | 0 |
| 2. Varredura portátil | varredura correta em qualquer sistema, pelo terminal | 1 |
| 3. Varredura rápida | leitores nativos e threads ajustadas | 2 |
| 4. Leitor de NTFS | interpreta a MFT a partir de bytes | 1 |
| 5. Motor MFT | varredura rápida no Windows, em terminal de administrador | 3 e 4 |
| 6. Processo auxiliar | varredura rápida sem abrir tudo como administrador | 5 |
| 7. Geometria dos gráficos | arranjo do treemap e do sunburst | 1 |
| 8. Identidade visual e telas | visual, componentes e telas **aprovados por você**, sem código de produto | 7 |
| 9. Janela e tabela | primeiro aplicativo, com volumes e tabela | 3, 6 e 8 |
| 10. Gráficos interativos | treemap e sunburst na tela, **primeira versão utilizável (0.1)** | 7 e 9 |
| 11. Busca e análises | filtros, maiores arquivos, tipos, idade | 10 |
| 12. Limpeza segura | Lixeira e exclusão | 11 |
| 13. Atualização ao vivo | a tela acompanha o disco | 12 |
| 14. Snapshots | salvar e comparar datas | 13 |
| 15. Versão 1.0 | instalador, revisão final, documentação | todas |

## Regras comuns

**Ciclo de cada etapa:**

1. Plano detalhado da etapa, com arquivos, assinaturas principais, testes e dependências novas.
2. Implementação.
3. Testes, incluindo os casos extremos aplicáveis.
4. Validação contra os critérios de aceitação e de desempenho.
5. Revisão do código inteiro da etapa.
6. Resumo para você, com resultados reais dos testes e qualquer pendência.
7. Commit com a sua identidade, só depois da sua aprovação. Envio ao GitHub também depende de aprovação.
8. Plano detalhado da etapa seguinte.

**Concluída, em qualquer etapa, significa:**

- todos os critérios de aceitação e de desempenho foram atingidos e medidos;
- `fmt`, `clippy`, testes e `cargo doc` passam sem avisos, no Linux e, quando há código do Windows, também lá;
- testes e documentação estão ao lado do código que descrevem, e as decisões que afetam o projeto inteiro estão em `docs/decisoes/`;
- não sobrou código sem uso nem tarefa pendente escondida;
- você aprovou o resumo.

O item 12 de cada etapa traz só o que se soma a essa lista.

**Mudança de rumo.** Se a implementação mostrar que uma decisão do plano estava errada, o trabalho para naquele ponto. Você recebe a justificativa, a alternativa e o impacto antes de qualquer mudança.

## Etapa 0: organização e base do projeto

A etapa tem duas partes. A parte B só começa depois que você aprovar a parte A.

- **Parte A, organização.** Planejar as pastas em fatias verticais, com testes e documentação perto do código. O ponto de partida é a seção “Organização das pastas”, na seção Arquitetura.
- **Parte B, base.** Montar o repositório com a estrutura aprovada e as verificações automáticas.

1. **Objetivo.** Ter uma organização clara, aprovada por você, e um repositório que compila, testa e verifica qualidade desde o primeiro commit.
2. **Justificativa técnica.** Mudar pastas depois de haver código custa caro. Regras automáticas também são mais baratas no início.
3. **Funcionalidades.** Nenhuma para o usuário final.
4. **Arquivos, módulos e crates.**
   - Parte A: um documento com a árvore de pastas completa, a responsabilidade de cada pasta, regras de nomes, regras de dependência, modelo de README e uma fatia de exemplo descrita do início ao fim. Fica em `docs/organizacao.md` quando o repositório for criado.
   - Parte B: `Cargo.toml` do workspace, `rust-toolchain.toml` (1.101.0), `rustfmt.toml`, `deny.toml`, `.gitignore`, `.gitattributes`, `LICENSE-MIT`, `LICENSE-APACHE`, `README.md`, `CONTRIBUTING.md`, `docs/`, `.github/workflows/ci.yml` e `shared/core` com o tipo de tamanho em bytes, para haver algo real a testar. O teste das regras de pastas fica em shared/testkit.
5. **Dependências.** Nenhuma no produto. Nos testes, proptest e serde\_json. `cargo-deny` só na verificação.
6. **Estratégia de implementação.** Na parte A, apresentar a proposta, ajustar com você e simular nela três mudanças reais: criar uma função, corrigir um erro e remover uma função. Na parte B, configurar a identidade do Git, criar o workspace, ligar os lints e escrever a verificação para Linux e Windows.
7. **Decisões arquiteturais.** Fatias verticais por função do produto. Pastas criadas só quando houver conteúdo. Edição 2024. `unsafe` proibido por padrão. `unwrap` e `expect` negados fora dos testes. `Cargo.lock` versionado.
8. **Testes.** Um teste automático lê as dependências do workspace e falha se uma fatia depender de outra. Unidade e propriedades do tipo de tamanho: formatação em KB, MB e GB, arredondamento e soma com estouro.
9. **Critérios de aceitação.** Você aprovou a organização. Nas três simulações, a mudança fica dentro da pasta de uma única fatia, fora o registro no workspace e no aplicativo. Um clone novo compila e testa com um único comando. O commit traz só a sua identidade.
10. **Desempenho.** Verificação automática em até 5 minutos.
11. **Riscos e dificuldades.** Fatias demais no início viram burocracia, então cada uma nasce só na etapa que a usa. A verificação no GitHub depende de enviar o código, o que precisa da sua aprovação.
12. **Definição de concluída.** Lista comum, mais a organização aprovada e uma execução verde no Linux e no Windows.

## Etapa 1: árvore e somas

1. **Objetivo.** Guardar milhões de itens com pouca memória e somar tamanhos com exatidão.
2. **Justificativa técnica.** Todo o resto lê esta estrutura. Mudá-la depois custaria caro.
3. **Funcionalidades.** Construir a árvore a partir de lotes, somar os dois tamanhos, contar itens, ordenar filhos, montar caminho completo, marcar leituras incompletas, tratar links físicos e remover ou substituir uma pasta.
4. **Arquivos, módulos e crates.** `hectare-core`: `node.rs`, `names.rs`, `tree.rs`, `builder.rs`, `aggregate.rs`, `sort.rs`, `hardlinks.rs`, `ext.rs`, `size.rs`. `hectare-testkit`: gerador de árvores e soma de referência.
5. **Dependências.** `thiserror`. Nos testes, `proptest` e `criterion`.
6. **Estratégia de implementação.** Primeiro a soma de referência, simples e lenta. Depois o construtor, a soma em passada única e, por fim, as alterações.
7. **Decisões arquiteturais.** `Node` de 32 bytes conferido na compilação. Índices com tipos próprios (`NodeId`, `DirId`), para não serem trocados por engano. Os campos são privados.
8. **Testes.** Propriedades das cinco regras do modelo com árvores aleatórias, comparação com a soma de referência, valores perto dos limites e sequências aleatórias de alterações.
9. **Critérios de aceitação.** Resultados idênticos à referência em 100 mil árvores aleatórias. Lote fora de ordem gera erro, nunca pânico.
10. **Desempenho.** Até 64 MB por milhão de itens. Soma de 1 milhão de itens em até 25 ms.
11. **Riscos e dificuldades.** Alterações depois da varredura complicam o modelo. Se a parte de alteração crescer demais, ela é proposta para a Etapa 13.
12. **Definição de concluída.** Lista comum, mais as medições de memória e tempo guardadas como base de comparação.

## Etapa 2: varredura portátil

1. **Objetivo.** Varrer qualquer pasta corretamente, no Windows, Linux e macOS.
2. **Justificativa técnica.** A exatidão vem antes da velocidade. Esta versão define o comportamento que os motores rápidos precisam repetir.
3. **Funcionalidades.** Varrer, mostrar progresso, cancelar, registrar erros, detectar links e, no Linux, links físicos. Comando `hectare scan` com resumo e JSON.
4. **Arquivos, módulos e crates.** `hectare-scan`: `lib.rs`, `options.rs`, `walker.rs`, `worker.rs`, `progress.rs`, `issue.rs`, `sys/path.rs`, `sys/portable.rs`. `hectare-cli`: `main.rs`, `args.rs`, `report.rs`.
5. **Dependências.** `crossbeam-deque`, `serde_json` e `clap` (só na linha de comando). Nos testes, `tempfile`.
6. **Estratégia de implementação.** Leitura com a biblioteca padrão, primeiro com uma thread e depois com várias. A leitura de uma pasta fica atrás de uma interface pequena, que a Etapa 3 implementa para cada sistema.
7. **Decisões arquiteturais.** Uma thread é dona da árvore. O canal tem limite. Links nunca são seguidos. A varredura não sai do volume.
8. **Testes.** Casos extremos da seção Testes que não dependem da MFT, cancelamento em momentos aleatórios e alterações no disco durante a varredura.
9. **Critérios de aceitação.** Resultado idêntico ao da varredura simples, com 1 e com várias threads. No Linux, o total confere com `du`. Cancelar responde em até 200 ms.
10. **Desempenho.** Sem meta de velocidade ainda. A memória extra dos lotes fica limitada a 32 MB.
11. **Riscos e dificuldades.** A biblioteca padrão não informa o tamanho em disco no Windows. Até a Etapa 3, esse valor aparece marcado como estimado.
12. **Definição de concluída.** Lista comum, mais o formato do JSON documentado.

## Etapa 3: varredura rápida

1. **Objetivo.** Chegar à velocidade dos melhores projetos abertos sem usar a MFT.
2. **Justificativa técnica.** Este motor atende ReFS, exFAT, Linux, macOS e quem não é administrador. Também é o plano B da MFT.
3. **Funcionalidades.** Lista de volumes, tamanho em disco exato e links físicos no Windows, detecção de HD e SSD, ajuste do número de threads, atributos de nuvem e compactação.
4. **Arquivos, módulos e crates.** `hectare-scan`: `sys/windows/{calls,dir,entry,volume}.rs`, `sys/linux/{dir,volume}.rs`, `sys/wtf8.rs` e `volume.rs`. `hectare-core`: `pages.rs` e `identity.rs`. Medidor de tempo e memória em `hectare-testkit`.
5. **Dependências.** `rustix` no Linux e `windows-sys` no Windows.
6. **Estratégia de implementação.** Um sistema por vez, cada um comparado com a versão portátil. Depois medir, achar o gargalo com um perfil de execução e só então otimizar.
7. **Decisões arquiteturais.** `unsafe` só em `sys/`, atrás de funções seguras. Nomes passam do buffer do sistema para o lote sem alocação por item.
8. **Testes.** Os mesmos da Etapa 2 nos novos leitores, bytes aleatórios no buffer de pasta do Windows, comparação entre leitores no mesmo volume e estresse com 10 milhões de itens em um disco simulado. O `cargo-fuzz` começa na Etapa 4.
9. **Critérios de aceitação.** Mesmo resultado da versão portátil em todos os casos. No Windows, o tamanho em disco confere com o do Explorer em arquivos comuns, compactados e esparsos.
10. **Desempenho.** Até 10% mais lenta que o dua com as mesmas threads. Pico de memória de até 1,3 vez a árvore, mais 32 MB. De 1 para 10 milhões de itens, custo no máximo 12 vezes maior.
11. **Riscos e dificuldades.** A quantidade ideal de threads varia por disco. O ajuste automático não trouxe ganho, então o número é fixo.
12. **Definição de concluída.** Lista comum, mais uma tabela de medições contra dua e gdu no Windows e no Linux, e contra o `parallel-disk-usage`, o motor do SquirrelDisk, no Linux.

## Etapa 4: leitor de NTFS

1. **Objetivo.** Interpretar a MFT a partir de bytes, com correção e sem confiar nos dados.
2. **Justificativa técnica.** Separar a interpretação do acesso ao disco permite testar tudo no Linux e com fuzzing.
3. **Funcionalidades.** Setor de inicialização, correção de setores, registros base e de extensão, nomes, datas, os dois tamanhos, compactados, esparsos, WOF, fluxos alternativos, pontos de reanálise, contagem de links e listas de trechos.
4. **Arquivos, módulos e crates.** `hectare-ntfs`: `boot.rs`, `record.rs`, `fixup.rs`, `attribute.rs`, `runs.rs`, `name.rs`, `merge.rs`, `error.rs`, mais `fuzz/`.
5. **Dependências.** `thiserror`. Nos testes, `proptest` e `cargo-fuzz`. A comparação é com o próprio sistema, e não com o `ntfs-reader`: é uma dependência a menos, e a resposta vem de quem criou os arquivos. O fuzzing usa o Rust nightly; o produto continua no Rust estável.
6. **Estratégia de implementação.** Escrever a partir da documentação do formato, sem copiar código do WinDirStat. Começar por registros montados à mão e depois usar volumes reais em arquivo.
7. **Decisões arquiteturais.** Sem `unsafe`. Todo acesso a bytes confere o limite. Registro ruim vira um problema contado, e a leitura segue.
8. **Testes.** Unidade por atributo, propriedades (montar e interpretar devolve o mesmo valor), fuzzing de registros e listas de trechos, volumes NTFS criados no GitHub pelo Windows, em um disco virtual, e pelo Linux, com `mkntfs`.
9. **Critérios de aceitação.** Em volumes de teste, nomes, tamanhos e contagens iguais aos vistos com o volume montado. Uma hora de fuzzing por alvo sem falha.
10. **Desempenho.** Pelo menos 1 GB/s com 4 núcleos (estimativa a confirmar).
11. **Riscos e dificuldades.** Formato sem especificação oficial completa. Casos raros, como registros de 4 KiB e arquivos muito fragmentados, exigem volumes próprios para teste.
12. **Definição de concluída.** Lista comum, mais um documento com o formato usado e suas fontes.

## Etapa 5: motor MFT no Windows

1. **Objetivo.** Varrer um volume NTFS inteiro lendo a MFT direto do disco.
2. **Justificativa técnica.** É a técnica do WizTree e o maior ganho de velocidade possível no Windows.
3. **Funcionalidades.** Leitura em blocos, interpretação paralela, montagem da árvore, varredura de uma pasta específica, itens órfãos e volta automática para o motor comum.
4. **Arquivos, módulos e crates.** `hectare-scan`: `mft/{reader,pipeline,assemble}.rs`, `sys/windows/raw_volume.rs`, `engine.rs` (escolha do motor).
5. **Dependências.** `hectare-ntfs`. Nenhuma externa nova.
6. **Estratégia de implementação.** Primeiro ler de um arquivo com a imagem do volume, o que funciona no Linux. Depois trocar a origem pelo volume real e, por último, tornar a leitura paralela.
7. **Decisões arquiteturais.** Origem dos bytes separada da montagem. Agrupamento por ordenação, sem mapa de hash. Nada de escrita no volume: ele é aberto só para leitura.
8. **Testes.** Os dois motores no mesmo volume virtual, volume fragmentado, volume em uso durante a leitura, tabela com registros danificados e recusa de permissão.
9. **Critérios de aceitação.** Os dois motores dão a mesma árvore em um volume parado. Em discos com registros de 4 KB, os tamanhos são os do Windows, incluindo os arquivos que ele compacta. No disco real, diferença de até 0,1% para o WizTree, com a sobra explicada.
10. **Desempenho.** Pelo menos 5 vezes mais rápido que o motor comum em SSD com 1 milhão de arquivos. Pico de memória de até 2,3 vezes a árvore (eram 2, e o limite mudou com a sua aprovação, depois do protótipo).
11. **Riscos e dificuldades.** O volume muda enquanto é lido. A meta de velocidade ainda é hipótese. Se o ganho ficar abaixo de 2 vezes, a etapa para e a continuidade da MFT é rediscutida com você.
12. **Definição de concluída.** Lista comum, mais um teste no seu computador comparado com o WizTree.

**Medição pendente.** O teste no computador da pessoa rodou uma vez, antes das últimas correções na leitura, na memória em HD e no cancelamento. A etapa foi fechada com a repetição pendente, por decisão da pessoa. Ela deve conferir:

- varreduras repetidas de um SSD pelo menos 5 vezes mais rápidas que as do motor comum (foram 2,8);
- pico de memória de até 2,3 vezes a árvore, também em HD (foi 2,33);
- cancelamento em até 200 ms (foram 367 ms logo no início).

## Etapa 6: processo auxiliar com administrador

1. **Objetivo.** Usar a MFT sem dar poder de administrador à interface.
2. **Justificativa técnica.** O Windows exige administrador para ler o volume. A parte que apaga arquivos não deve ter esse poder.
3. **Funcionalidades.** Pedido de permissão do Windows, transferência da árvore com progresso, cancelamento e volta ao motor comum em caso de recusa.
4. **Arquivos, módulos e crates.** `hectare-scan`: `helper/{protocol,server,client}.rs`, `sys/windows/{pipe,elevate}.rs`.
5. **Dependências.** Nenhuma nova. O formato das mensagens é próprio e pequeno.
6. **Estratégia de implementação.** Protocolo testado em memória, depois com dois processos comuns e só então com permissão elevada.
7. **Decisões arquiteturais.** O auxiliar aceita um único pedido: ler a MFT de um volume. O canal é restrito ao usuário e ao processo esperado. O auxiliar termina junto com a interface.
8. **Testes.** Fuzzing do protocolo, mensagem fora de ordem, versão diferente, fim inesperado de cada lado, outro usuário tentando conectar e recusa da permissão.
9. **Critérios de aceitação.** Mesma árvore da Etapa 5. Nenhum processo elevado sobra depois de fechar ou cancelar. A revisão de segurança não deixa problema aberto.
10. **Desempenho.** A transferência acrescenta no máximo 15% ao tempo da Etapa 5.
11. **Riscos e dificuldades.** É a parte mais sensível em segurança. Antivírus podem desconfiar de um programa sem assinatura digital.
12. **Definição de concluída.** Lista comum, mais um documento com ameaças consideradas e proteções.

**Teste pendente.** A pergunta do Windows só aparece para uma pessoa na frente do computador. A etapa foi planejada com esse teste para depois. Em um terminal comum, `hectare scan C:\ --elevate` deve:

- mostrar a pergunta e, ao permitir, varrer pela MFT;
- ao recusar, varrer pasta por pasta e dizer que a permissão foi recusada;
- não deixar nenhum processo do Hectare aberto no fim, nem ao fechar o terminal no meio.

## Etapa 7: geometria dos gráficos

1. **Objetivo.** Calcular posições, tamanhos e cores dos gráficos sem depender de janela.
2. **Justificativa técnica.** Geometria pura é fácil de testar com exatidão e pode rodar em segundo plano.
3. **Funcionalidades.** Treemap squarified, sunburst, agrupamento de itens pequenos, busca por posição, chave estável por item e paletas por tipo, idade e profundidade.
4. **Arquivos, módulos e crates.** `hectare-viz`: `treemap.rs`, `sunburst.rs`, `hit.rs`, `group.rs`, `color.rs`, `geometry.rs`. No detalhamento entraram `chart.rs`, com o que os dois gráficos têm em comum, e `kind.rs`, com o tipo de cada extensão. O `hectare-core` ganhou `ExtId` e `Tree::extensions`.
5. **Dependências.** Nenhuma. O plano previa `insta` nos testes, mas comparar arquivos SVG como texto bastou.
6. **Estratégia de implementação.** Seguir o [artigo original do squarified](https://classes.engineering.wustl.edu/cse557/readings/squarified-treemap.pdf), sem recursão e com limite de itens por quadro.
7. **Decisões arquiteturais.** Cálculo em `f64` e saída em `f32`. O resultado é uma lista pronta para pintar. Nenhum tipo do GPUI.
8. **Testes.** Propriedades: retângulos não se sobrepõem, ficam dentro do pai, e a área é proporcional ao tamanho. A busca por posição confere com a busca em lista. Imagens de referência para casos fixos.
9. **Critérios de aceitação.** Erro de área de no máximo 1 pixel por retângulo. A soma das áreas cobre o espaço disponível, descontadas as margens. Paletas aprovadas em simulação de daltonismo.
10. **Desempenho.** 10 mil retângulos em até 5 ms. Busca por posição em até 10 µs. Pasta com 1 milhão de arquivos em até 50 ms. Tipo que mais pesa em cada pasta, com 3,3 milhões de itens, em até 100 ms.
11. **Riscos e dificuldades.** Pastas com um item enorme e muitos minúsculos geram retângulos finos. O agrupamento reduz o problema.
12. **Definição de concluída.** Lista comum, mais imagens de exemplo para você avaliar.

## Etapa 8: identidade visual, componentes e telas

Esta etapa é só de planejamento visual. Nenhuma tela do produto é programada nela. Você valida uma rodada de cada vez, e a seguinte só começa com o seu “gostei”.

| Rodada | O que você recebe | O que você decide |
| --- | --- | --- |
| 1. Direção | três estilos diferentes aplicados à mesma tela | qual seguir, ou o que combinar de cada um |
| 2. Identidade | nome na tela, símbolo, cores, letras, ícones, espaçamento e tom dos textos, em claro e escuro | se a marca tem a sua cara |
| 3. Componentes | catálogo com botões, campos, tabela, menus, dicas, avisos, gráficos e legendas, em todos os estados | o que fica, muda ou sai |
| 4. Telas | todas as telas da lista abaixo, com dados realistas | organização e conteúdo de cada tela |
| 5. Protótipo | telas ligadas, clicáveis no navegador | se o uso está natural |

**Telas previstas:** início com os discos, varredura em andamento, exploração com tabela e gráfico, busca e análises, lista de limpeza e confirmação, comparação entre datas, configurações, sobre e os estados vazio, sem permissão, cancelado e com erro.

1. **Objetivo.** Definir com você a identidade visual, os componentes e as telas antes de escrever código de interface.
2. **Justificativa técnica.** Mudar um desenho leva minutos. Mudar uma tela pronta em GPUI, com testes, custa muito mais.
3. **Funcionalidades.** Nenhuma no produto. A entrega é o desenho aprovado de tudo que as Etapas 9 a 14 vão construir.
4. **Arquivos, módulos e crates.** `shared/design/README.md` com o guia visual e o catálogo. `features/<fatia>/docs/telas.md` com as telas de cada fatia. Só documentos e imagens, nenhum crate.
5. **Dependências.** Nenhuma. Fontes e ícones só entram se a licença permitir distribuição junto com o programa.
6. **Estratégia de implementação.** Protótipos visuais descartáveis, que abrem no navegador, ajustados até você aprovar cada rodada. Antes da rodada 3, os componentes de maior risco são testados em um programa GPUI descartável, para não aprovar algo que ele não consegue desenhar bem.
7. **Decisões arquiteturais.** Cores, tamanhos e espaçamentos recebem nomes, que o código usará depois sem valores soltos. Parte-se dos componentes do `gpui-kit`, e um componente próprio só é proposto quando o existente não atende.
8. **Testes.** Contraste, simulação de daltonismo, textos em português e inglês, nomes muito longos, janela de 1024 × 640 até 4K e escala do Windows de 100% a 200%.
9. **Critérios de aceitação.** As cinco rodadas foram aprovadas por você. Toda função das Etapas 9 a 14 tem tela e estados de erro desenhados. O contraste dos textos é de pelo menos 4,5 para 1. Cada componente indica se vem do `gpui-kit`, é adaptado ou é novo.
10. **Desempenho.** O teste descartável dos componentes de maior risco mantém 95% dos quadros em até 16,7 ms no seu computador.
11. **Riscos e dificuldades.** O protótipo no navegador pode prometer algo que o GPUI faz diferente, por isso existe o teste descartável. Funções novas que surgirem aqui viram proposta de mudança no plano, não entram em silêncio.
12. **Definição de concluída.** Lista comum, no que se aplica a documentos, mais a sua aprovação escrita do guia visual, do catálogo e das telas. Depois disso, mudar o visual aprovado exige nova validação sua.

## Etapa 9: janela e tabela

1. **Objetivo.** Primeiro aplicativo: escolher um volume, varrer e navegar pela tabela.
2. **Justificativa técnica.** Prova cedo que a varredura e o GPUI funcionam juntos sem travar.
3. **Funcionalidades.** Lista de volumes, escolha de pasta, progresso, cancelar, tabela em árvore, ordenação, caminho clicável, temas claro e escuro carregados de arquivos, português e inglês, opção de varredura rápida, pastas ignoradas e lista de erros.
4. **Arquivos, módulos e crates.** `hectare-app`: `main.rs`, `window.rs`, `settings.rs`, `preferences.rs`. `hectare-session`: `session.rs`. `hectare-design`: `design.rs`, `theme.rs`, `components/`. `hectare-scan-ui`: `reader.rs`, `home.rs`, `progress.rs`, `issues.rs`. `hectare-explore-ui`: `table.rs`, `rows.rs`, `breadcrumb.rs`. Os textos traduzidos ficam na pasta de cada fatia.
5. **Dependências.** `gpui-kit`, `rust-i18n`, `serde`, `serde_json`, `sys-locale`, `jiff` e `embed-resource`. O `tracing` ficou de fora: os erros já aparecem na tela, e ainda não há uso para registros técnicos.
6. **Estratégia de implementação.** Começar com dados gerados, sem disco. Ligar a varredura depois que a tabela estiver fluida com 1 milhão de itens. As telas seguem o desenho aprovado na Etapa 8. Se algo precisar mudar, você vê a proposta antes do código.
7. **Decisões arquiteturais.** Estado em um modelo central. As telas não fazem trabalho pesado. Resultado atrasado é descartado.
8. **Testes.** Modelo sem janela, telas com as ferramentas do GPUI, teclado, troca de idioma, cancelamento e nova varredura no meio da anterior.
9. **Critérios de aceitação.** Todas as ações funcionam por mouse e teclado. Nenhum texto fica fora da tradução. As telas conferem com o desenho aprovado na Etapa 8, e você valida no seu computador.
10. **Desempenho.** Janela pronta em até 1 s. Rolagem da tabela com 95% dos quadros em até 16,7 ms.
11. **Riscos e dificuldades.** O GPUI é novo e pode ter falhas no Windows. A versão fixa e o isolamento nos crates de tela limitam o impacto.
12. **Definição de concluída.** Lista comum, mais o resultado visto por você em imagens e vídeo. O seu uso no Windows ficou anotado como pendente.

## Etapa 10: gráficos interativos, versão 0.1

1. **Objetivo.** Mostrar de imediato o que ocupa espaço.
2. **Justificativa técnica.** É o motivo principal para usar o programa e fecha a primeira versão utilizável.
3. **Funcionalidades.** Treemap e sunburst, dica ao passar o mouse, seleção ligada à tabela, entrar e voltar com transição, espaço livre e não identificado em uma faixa acima do gráfico, legenda, divisória ajustável, opção de animações e gráfico crescendo durante a varredura.
4. **Arquivos, módulos e crates.** `hectare-explore-ui`: `explorer.rs`, `disk_strip.rs`, `menu.rs`, `charts.rs` e `charts/{drawing,picture,paint,keyboard,legend,tooltip}.rs`. `hectare-core`: `outline.rs`.
5. **Dependências.** `windows`, que o GPUI já usa, só para saber se as animações estão ligadas no Windows.
6. **Estratégia de implementação.** Elemento próprio do GPUI que recebe a lista de `hectare-viz` e pinta. Primeiro estático, depois interação e, por fim, transição. O sombreamento em almofada ficou de fora.
7. **Decisões arquiteturais.** O arranjo roda em segundo plano, e a tela pinta o último pronto. No máximo 10 mil retângulos ou 3 mil arcos.
8. **Testes.** Clique e teclado simulados, seleção igual entre tabela e gráfico, redimensionamento, telas de alta densidade e imagens de referência.
9. **Critérios de aceitação.** O item sob o mouse é sempre o destacado. Toda informação do gráfico também está na tabela. A opção de reduzir movimento é respeitada.
10. **Desempenho.** 95% dos quadros em até 16,7 ms durante a varredura, sem travas acima de 100 ms.
11. **Riscos e dificuldades.** Os textos sobre os retângulos podem custar mais que os retângulos. Só os que cabem serão desenhados.
12. **Definição de concluída.** Lista comum, mais você achar os maiores itens do seu disco usando só o Hectare.

## Etapa 11: busca e análises

1. **Objetivo.** Responder perguntas como “quais vídeos com mais de 1 GB não mudam há um ano?”.
2. **Justificativa técnica.** Ver o que é grande não basta para decidir o que apagar. Os dados já estão na memória.
3. **Funcionalidades.** Busca por nome, filtros por tamanho, data, tipo e pasta, maiores arquivos, tipos de arquivo, faixas de idade e exportação em CSV e JSON.
4. **Arquivos, módulos e crates.** `hectare-analyze`: `filter.rs`, `fold.rs`, `search.rs`, `summary.rs`, `parallel.rs`, `export.rs`. `hectare-analyze-ui`: `analyzer.rs`, `search.rs`, `filters.rs`, `list.rs`, `largest.rs`, `summary.rs`, `export.rs`, `work.rs`. `hectare-core`: `kind.rs`, `age.rs`. O comando `hectare search` fica em `hectare-cli`.
5. **Dependências.** `icu_normalizer`, que o GPUI já usa, para ignorar acentos. O `memchr` não foi preciso.
6. **Estratégia de implementação.** Percorrer o vetor inteiro em blocos paralelos. É mais simples que manter índices e deve bastar para a meta.
7. **Decisões arquiteturais.** O filtro é um dado, não código de tela, então serve ao aplicativo e ao terminal. Os totais filtrados deixam claro que são parciais.
8. **Testes.** Propriedades: o filtro confere com uma busca simples, e os maiores arquivos conferem com a ordenação completa. Busca sem diferenciar maiúsculas e acentos.
9. **Critérios de aceitação.** Resultados iguais aos da busca simples. A exportação abre em planilha com acentos e vírgulas corretos.
10. **Desempenho.** Busca em 1 milhão de itens em até 100 ms, ou 150 ms se todos os nomes tiverem acento.
11. **Riscos e dificuldades.** Busca sem acentos custa mais. Se passar da meta, entra um índice, com proposta antes.
12. **Definição de concluída.** Lista comum, mais a pergunta do item 1 respondida na tela em um passo.

## Etapa 12: limpeza segura

1. **Objetivo.** Liberar espaço sem apagar o que não devia.
2. **Justificativa técnica.** É a função mais perigosa. Vem só depois que os dados mostrados já são confiáveis.
3. **Funcionalidades.** Abrir local do arquivo, juntar itens em uma lista de limpeza, enviar à Lixeira, excluir de vez com confirmação, mostrar espaço a liberar e relatório de falhas.
4. **Arquivos, módulos e crates.** `hectare-ops`: `plan.rs`, `protect.rs`, `trash.rs`, `delete.rs`, `run.rs`. `hectare-ops-ui`: `cleaner.rs`, `confirm.rs`, `page.rs`, `report.rs`. A lista fica em `hectare-session`.
5. **Dependências.** `dirs` e `winapi-util`. O `trash`, previsto antes, foi descartado: apaga de vez o que não cabe na Lixeira.
6. **Estratégia de implementação.** Separar o plano (o que será feito) da execução. O plano é mostrado, conferido e só então executado.
7. **Decisões arquiteturais.** O padrão é a Lixeira. Cada item é conferido de novo antes da ação. Links nunca levam ao destino. A Lixeira não conta como espaço liberado até ser esvaziada.
8. **Testes.** Todos em pastas temporárias: arquivo trocado depois da varredura, link apontando para fora, arquivo em uso, sem permissão, caminhos protegidos escritos de formas diferentes e links físicos.
9. **Critérios de aceitação.** Nenhum teste consegue apagar algo fora da seleção. Pastas do sistema são recusadas em qualquer forma de escrita do caminho. A árvore confere com uma nova varredura depois da limpeza.
10. **Desempenho.** A interface continua respondendo ao apagar 100 mil arquivos.
11. **Riscos e dificuldades.** Perda de dados. Por isso há revisão de segurança própria e teste manual com você.
12. **Definição de concluída.** Lista comum, mais a lista de pastas protegidas aprovada por você.

## Etapa 13: atualização ao vivo

1. **Objetivo.** Manter a tela correta enquanto o disco muda.
2. **Justificativa técnica.** Evita varrer tudo de novo depois de cada limpeza.
3. **Funcionalidades.** Reler uma pasta, observar mudanças, aviso de dados desatualizados e opção de desligar.
4. **Arquivos, módulos e crates.** `hectare-scan`: `watch.rs`, `rescan.rs`. `hectare-core`: `patch.rs`, `compact.rs`.
5. **Dependências.** `notify`.
6. **Estratégia de implementação.** Primeiro reler uma pasta por comando. Depois ligar os avisos do sistema, agrupados por 500 ms.
7. **Decisões arquiteturais.** O aviso só diz onde olhar. O valor vem sempre de uma nova leitura. No Linux, só as pastas visíveis são observadas, por causa do limite do sistema.
8. **Testes.** Mudanças aleatórias no disco, seguidas de comparação com uma varredura nova. Perda de avisos provocada. Pasta observada apagada ou renomeada.
9. **Critérios de aceitação.** Depois de 10 mil mudanças aleatórias, a árvore é igual à de uma varredura nova. Se houver perda de avisos, a tela diz.
10. **Desempenho.** Mudança visível em até 1 s. Menos de 1% de CPU com o disco parado.
11. **Riscos e dificuldades.** Muitas mudanças seguidas, como em uma instalação. Acima de um limite, a atualização pausa e a tela sugere varrer.
12. **Definição de concluída.** Lista comum, mais um teste de 1 hora com o programa aberto e memória estável.

## Etapa 14: snapshots e comparação

1. **Objetivo.** Mostrar o que cresceu entre duas datas.
2. **Justificativa técnica.** “Por que meu disco encheu esta semana?” é uma pergunta que as ferramentas gráficas avaliadas não respondem bem. O dua mostra que a ideia funciona.
3. **Funcionalidades.** Salvar, abrir, comparar com a varredura atual, lista do que cresceu, diminuiu, surgiu e sumiu, e treemap colorido pela variação.
4. **Arquivos, módulos e crates.** `hectare-snapshot`: `format.rs`, `write.rs`, `read.rs`, `diff.rs`. `hectare-snapshot-ui`: `list.rs`, `compare.rs`. Comandos `save` e `diff` em `hectare-cli`. O elemento de treemap passa para `shared/`, porque uma segunda fatia começa a usá-lo.
5. **Dependências.** `zstd`.
6. **Estratégia de implementação.** Formato com versão desde o primeiro arquivo. Comparação percorrendo as duas árvores em ordem de nome. O diário USN é testado à parte, com relatório, e só entra se você aprovar.
7. **Decisões arquiteturais.** Arquivo salvo é tratado como dado não confiável. A gravação é feita em arquivo temporário e renomeada no fim, para nunca deixar um arquivo pela metade.
8. **Testes.** Propriedade: salvar e abrir devolve a mesma árvore. Fuzzing do leitor. Arquivos cortados e adulterados. Comparação conferida com uma versão simples.
9. **Critérios de aceitação.** Nenhum arquivo inválido causa pânico ou memória descontrolada. A soma das variações é igual à diferença entre os totais.
10. **Desempenho.** Abrir 1 milhão de itens em até 500 ms e comparar em até 1 s. Arquivo de até 20 MB por milhão de itens (estimativas a confirmar).
11. **Riscos e dificuldades.** Pastas renomeadas aparecem como uma que sumiu e outra que surgiu. O identificador do arquivo pode ajudar no NTFS.
12. **Definição de concluída.** Lista comum, mais o formato documentado e o relatório sobre o diário USN.

## Etapa 15: versão 1.0

1. **Objetivo.** Entregar um programa que outra pessoa instala e usa sem ajuda.
2. **Justificativa técnica.** Instalação, acessibilidade e documentação revelam problemas que os testes não mostram.
3. **Funcionalidades.** Instalador para Windows, versão portátil, pacote para Linux, ícone, tela “Sobre” com licenças, guia de uso e relatório de falha que você decide se envia.
4. **Arquivos, módulos e crates.** `packaging/`, `docs/guia/`, `.github/workflows/release.yml`, `CHANGELOG.md`.
5. **Dependências.** Ferramenta de instalador, escolhida no plano da etapa.
6. **Estratégia de implementação.** Congelar funcionalidades, repetir todos os testes, corrigir e empacotar. Avaliar também o leitor nativo do macOS para uma versão seguinte.
7. **Decisões arquiteturais.** Executáveis gerados só pela verificação automática, a partir de uma marca de versão, com código de conferência.
8. **Testes.** Instalar, atualizar e remover em máquina limpa. Leitor de tela. Todas as categorias da seção Testes, com 10 milhões de itens.
9. **Critérios de aceitação.** Todas as metas do plano atingidas ou renegociadas por escrito. Nenhum erro grave aberto. O desinstalador não deixa sobras.
10. **Desempenho.** Repetir a tabela completa de metas e publicar os resultados com o método.
11. **Riscos e dificuldades.** Sem assinatura digital, o Windows mostra um alerta ao abrir. O certificado é pago e depende da sua decisão.
12. **Definição de concluída.** Lista comum, mais a sua aprovação explícita para publicar a versão.
