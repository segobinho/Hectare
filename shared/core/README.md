# hectare-core

Modelo de dados do Hectare: a árvore de arquivos, com os totais de cada pasta. Todas as outras partes do projeto usam este crate.

## Regras

- Não acessa disco nem interface. Do sistema, só pergunta a hora, em `Timestamp::now`.
- Nenhuma soma estoura em silêncio: o resultado que não cabe vira erro ou `None`.
- A pasta-mãe vem antes dos filhos, e os filhos de uma pasta ficam em posições vizinhas.
- O total de uma pasta é a soma dos filhos, no disco e no tamanho lógico.
- Uma pasta que não foi lida por completo marca a si mesma e as que estão acima dela.
- Um lote recusado não altera a árvore.

## Como funciona

1. A varredura cria um `TreeBuilder` e pede a `DirIds` um número para cada pasta que encontra.
2. Cada pasta lida vira um `Batch`, com todo o conteúdo dela. Uma pasta enorme pode vir em partes, uma logo depois da outra. O lote de uma pasta só é aceito depois do lote em que ela aparece.
3. `shared_files` lista os arquivos que apareceram com vários nomes, e `resize` corrige o tamanho deles, se for preciso.
4. `finish` escolhe o nome que recebe o tamanho de cada arquivo com vários nomes, calcula os totais e devolve uma `Tree`.
5. A `Tree` só permite consulta. Para remover, `edit` reabre a construção, e `finish` calcula tudo de novo.
6. Para trocar o conteúdo de algumas pastas, `Patch` recebe os lotes delas e regrava a árvore. `Item::same_dir` diz que uma subpasta continua como estava.

| Arquivo | Conteúdo |
| --- | --- |
| `size.rs` | `ByteSize`, com soma verificada e texto legível |
| `node.rs` | dados de cada item (32 bytes) e de cada pasta (24 bytes) |
| `names.rs`, `ext.rs` | nomes em sequência e extensões sem repetição |
| `pages.rs` | vetor dividido em blocos, que cresce sem copiar |
| `identity.rs` | identidade dos arquivos que podem ter outros nomes |
| `store.rs` | os vetores que formam a árvore |
| `batch.rs`, `builder.rs` | lotes, construção e alteração |
| `patch.rs` | troca do conteúdo de algumas pastas |
| `hardlinks.rs`, `aggregate.rs` | arquivos com vários nomes e totais |
| `tree.rs`, `sort.rs` | consulta e ordem |
| `kind.rs`, `age.rs` | tipo pela extensão e faixa de idade |
| `path.rs` | `ItemPath`, o endereço de um item que vale de uma leitura para outra |
| `removal.rs` | quanto alguns itens liberam e a árvore sem eles |
| `preview.rs` | `Preview`, um retrato da árvore ainda em construção |
| `outline.rs` | resumo de uma pasta em vários níveis, para o gráfico durante a leitura |

## Decisões

**Árvore**

- **A varredura numera as pastas.** Assim, uma thread envia o lote e segue para as subpastas sem esperar resposta.
- **Uma pasta entra inteira, sem outra no meio.** É o que mantém os filhos vizinhos, mesmo quando ela vem em partes. As partes evitam que um lote de 1 milhão de arquivos ocupe 100 MB.
- **Alterar refaz a soma inteira.** Há um só caminho para construir e alterar, sem ajustes parciais que possam errar.
- **Trocar uma pasta regrava a árvore.** O motivo está em [0019](../../docs/decisoes/0019-arvore-regravada.md).
- **Entre os nomes de um arquivo, o primeiro em ordem de caminho recebe o tamanho.** O resultado não depende da ordem da varredura. Os outros nomes mostram zero e ficam marcados com `is_shared`. Se o primeiro sair, o seguinte recebe.
- **Blocos em vez de um vetor só.** Um vetor que enche dobra de tamanho e copia tudo, o que quase dobrava o pico de memória. Com blocos de 65.536 itens, nada é copiado.
- **Identidade com ou sem certeza.** O Linux diz quais arquivos têm outros nomes. O Windows dá uma identidade a todos, e só no final se sabe quais se repetem. As que não se repetem são descartadas.
- **As consultas não expõem os vetores.** O armazenamento pode mudar sem afetar quem usa.
- **Data em segundos, em 32 bits.** Vale até 2106. Fora disso, o item fica sem data.
- **Extensões com até 16 bytes e 65.534 diferentes.** Cabem em 2 bytes por item. `ExtId` permite fazer uma conta por extensão, e não por arquivo. O texto mais longo depois do ponto é tratado como parte do nome, e as extensões que passam da quantidade viram `Extension::Other`.

- **`Tree::parts` entrega a árvore em partes.** Cada parte pode ir para uma thread, sem expor os vetores.
- **Tipo e idade ficam aqui.** O gráfico, a busca e o terminal usam a mesma divisão.
- **O retrato só tem as pastas pedidas e os maiores itens de cada uma.** O custo depende do que está na tela, e não do tamanho do disco. Os itens que ficam de fora viram uma contagem.
- **O resumo para o gráfico também é uma árvore.** O gráfico usa o mesmo código durante a leitura e no fim. As maiores pastas abrem primeiro, e o que fica de fora vira um item só, então os totais continuam certos.
- **O retrato conta cada nome de um arquivo.** Só no fim se sabe qual nome recebe o tamanho. Por isso, uma pasta com muitos arquivos repetidos pode encolher um pouco quando a leitura termina.
- **Uma pasta ignorada tem uma marca própria.** Sem ela, pareceria vazia.

**Tamanhos**

- **Múltiplos de 1024 com os símbolos KB, MB e GB.** É o que o Windows Explorer mostra, então os números podem ser comparados. Os símbolos KiB e MiB seriam mais exatos, mas pouca gente os reconhece.
- **Uma casa decimal, arredondada para o mais próximo.** O Explorer mostra três algarismos significativos e corta o resto, então a última casa pode diferir.
- **Aritmética só com inteiros.** Ponto flutuante perde exatidão em valores grandes.
- **O separador decimal fica para a interface.** `HumanSize` entrega as partes separadas, e cada idioma monta o texto.

**Dependências**

- `thiserror` escreve o código repetitivo dos erros.
- Só nos testes: `proptest` gera casos aleatórios, `criterion` mede tempo e `hectare-testkit` traz a soma de referência. O `hectare-testkit` depende deste crate para comparar, então só os testes em `tests/` podem usá-lo.

## Como testar

```
cargo test -p hectare-core
cargo test -p hectare-core --release --test large -- --ignored
cargo bench -p hectare-core
```

O segundo comando constrói árvores de 5 e 10 milhões de itens e usa cerca de 1 GB de memória.

As propriedades rodam com 1.000 casos aleatórios. Para fechar uma etapa, use 100 mil, com a variável `PROPTEST_CASES=100000`.

Medições da Etapa 1, em um Ryzen 5 5600X com Windows 11, para comparar com as próximas:

| Medida | Resultado | Meta |
| --- | --- | --- |
| Memória de 1 milhão de itens | 54,4 MB | 64 MB |
| Somar 1 milhão de itens | 11,4 ms | 25 ms |
| Receber os lotes de 1 milhão de itens | 74 ms | |
| Ordenar 100 mil itens por tamanho | 14,6 ms | |
| Trocar o conteúdo de 100 pastas, em 1 milhão de itens (Etapa 13) | 68 ms | |
| Trocar o conteúdo de 100 pastas, em 3,3 milhões de itens (Etapa 13) | 256 ms | |
| Pico de memória ao construir 10 milhões de itens | 933 MB, 1,7 vez a árvore | |

## Limites conhecidos

- Os nomes têm um teto de 4 GiB, que chega perto de 220 milhões de itens.
- No Windows, a identidade dos arquivos com um só nome é descartada no final, a não ser que `remember_files` seja chamado. Sem isso, se uma troca trouxer outro nome de um deles, os dois são contados.
