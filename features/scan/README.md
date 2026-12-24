# Varredura

Lê uma pasta inteira e diz quanto espaço cada parte dela ocupa. Hoje é usada pelo comando `hectare scan`. A escolha de discos e as telas chegam em outras etapas.

A lógica fica em `engine/` (`hectare-scan`).

## Regras

- O resultado é o mesmo com qualquer número de threads.
- Links simbólicos, junções e outros volumes aparecem na lista, mas nunca são seguidos.
- Um problema em um item não interrompe a varredura. Ele é registrado, e a pasta fica marcada como incompleta.
- Um item que some durante a varredura não é um problema, e tem contagem própria.
- Cancelar preserva o que já foi lido.
- Nenhum arquivo é aberto. Só as pastas e os dados dos itens são lidos.

## Como funciona

1. `scan` confere a raiz e inicia as threads.
2. Cada thread pega uma pasta, lê o conteúdo e monta um lote (`worker.rs`).
3. O lote vai por um canal com limite para a dona da árvore, que é a thread que chamou `scan` (`walker.rs`).
4. Só depois disso as subpastas entram na fila. Assim, a pasta-mãe sempre chega antes à árvore.
5. Quem fica sem trabalho rouba pastas das outras threads.

Uma pasta enorme é enviada em partes de 128 KB, por um canal só dela. Enquanto ela chega, a árvore não aceita outra pasta.

| Arquivo | Conteúdo |
| --- | --- |
| `options.rs`, `progress.rs`, `issue.rs` | escolhas, andamento, cancelamento e problemas |
| `walker.rs`, `worker.rs` | dona da árvore e threads que leem |
| `sys/portable.rs` | leitura com a biblioteca padrão |
| `sys/path.rs` | caminhos longos e nomes especiais do Windows |

## Decisões

- **Teto de 32 MB para os lotes.** O tamanho das partes, da fila e o número de threads são conferidos na compilação.
- **A última pasta encontrada é a próxima lida.** A fila fica curta, porque um ramo termina antes de outro começar.
- **`crossbeam-deque` para dividir as pastas.** Uma fila que permite roubo sem trava é difícil de escrever certo.
- **Canal da biblioteca padrão.** Só uma thread recebe, então não é preciso outra dependência.
- **O progresso é consultado, e não enviado.** Quem mostra decide o ritmo, sem atrasar a leitura.
- **Formato `\\?\` no Windows.** Aceita caminhos com mais de 260 caracteres e nomes como `nul` ou terminados em ponto.
- **`thiserror`** escreve o código repetitivo dos erros. Só nos testes, `tempfile` cria pastas temporárias e `hectare-testkit` traz a varredura simples.

## Como testar

```
cargo test -p hectare-scan
```

`tests/real_folders.rs` compara a varredura com a simples em pastas temporárias. `src/walker/tests.rs` usa um disco simulado para pastas enormes, falhas e cancelamento.

No Windows, criar links simbólicos exige administrador ou o modo de desenvolvedor. Sem isso, o teste avisa e termina. No GitHub Actions, a falta vira erro.

## Medições

Pasta temporária com 100 mil arquivos em mil pastas, em um Ryzen 5 5600X com Windows 11 e os dados já em memória. Cada tempo é a mediana de 5 rodadas. Servem de ponto de partida para a Etapa 3.

| Threads | Tempo |
| --- | --- |
| 1 | 167 ms |
| 4 | 50 ms |
| 8 | 29 ms |
| 12 | 25 ms |
| 32 | 28 ms |

## Limites conhecidos

- **Windows:** o tamanho em disco é estimado em blocos de 4 KiB, e um arquivo com vários nomes conta em cada um deles. `Scan::estimates` informa isso. A Etapa 3 resolve.
- **Linux:** caminhos com mais de 4.096 bytes não abrem. A pasta fica marcada como incompleta, com um problema registrado. A Etapa 3 resolve.
- Um item cujos dados não puderam ser lidos não aparece na árvore, só nos problemas.
- Uma leitura presa no sistema, como a de um disco de rede que não responde, atrasa o cancelamento.
- Em uma árvore com muitos milhões de itens, a soma final também entra no tempo do cancelamento.
