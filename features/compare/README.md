# Salvar e comparar leituras

Guarda como o disco estava em um dia e mostra o que cresceu, apareceu e sumiu desde então.

- `logic/` (`hectare-snapshot`) salva, abre, compara e exporta, sem tela. A janela e o terminal usam o mesmo crate.
- `ui/` (`hectare-snapshot-ui`) tem a aba Comparar e a página "Leituras salvas".

As telas aprovadas estão em [docs/telas.md](docs/telas.md), e o formato do arquivo, em [docs/formato.md](docs/formato.md).

## Regras

- Uma leitura só é salva quando a pessoa pede, e fica só neste computador, em `Hectare\snapshots` dentro de `%LOCALAPPDATA%`. No Linux, dentro de `$XDG_DATA_HOME` ou `~/.local/share`. No macOS, de `~/Library/Application Support`.
- Salvar nunca deixa um arquivo pela metade.
- Antes de abrir a pasta das leituras, o programa avisa que elas mostram nomes e não têm senha.
- Uma leitura antiga mostra a data em todas as telas. Nada pode ser apagado a partir dela.
- A soma das diferenças é a diferença dos totais.
- Uma pasta que não foi lida por inteiro em uma das datas não é comparada e não entra na soma.
- Um disco diferente com a mesma letra é comparado, com um aviso.
- Um arquivo renomeado aparece como um que sumiu e um novo.
- Excluir uma leitura salva não mexe nos arquivos do disco.

## Como funciona

1. A janela entrega em `Links` o que só ela sabe: a pasta das leituras, o número do disco e a data do que está aberto.
2. O `Shelf` lista, salva, abre e exclui, sempre fora da thread da tela.
3. O `Comparer` escolhe as datas. Sem escolha, compara a última leitura salva com o que está aberto.
4. `changes.rs` faz a conta em segundo plano. Se o disco mudar no meio, a conta termina e é refeita só do lado que mudou. Se a pessoa trocar de data, a conta é abandonada.
5. A comparação percorre as duas árvores juntas, pasta por pasta, com os nomes em ordem.
6. O gráfico é o mesmo da exploração, em `shared/charts`, com as cores do que mudou.

| Arquivo de `logic/` | Conteúdo |
| --- | --- |
| `format.rs`, `write.rs`, `read.rs` | o arquivo `.hectare` |
| `library.rs` | a pasta das leituras salvas |
| `diff.rs` | a comparação |
| `export.rs` | CSV e JSON |

| Arquivo de `ui/` | Conteúdo |
| --- | --- |
| `shelf.rs`, `saved.rs`, `ask.rs` | leituras salvas, a página delas e as perguntas |
| `comparer.rs`, `comparer/` | aba Comparar: datas, frase, gráfico e rodapé |
| `changes.rs` | conta em segundo plano |
| `list.rs`, `list/` | lista de pastas e de arquivos |
| `notice.rs` | aviso de leitura antiga, para as outras telas |

| Tecla | Ação |
| --- | --- |
| Enter ou dois cliques | entra na pasta, ou mostra o arquivo em Explorar |
| Backspace | sobe uma pasta |
| Ctrl+C | copia o caminho |

## Exportação

Sai a lista que está na tela, na mesma ordem. No gráfico, saem os arquivos que mudaram. O CSV segue as regras da [busca](../analyze/README.md).

No JSON, o número em `format` muda quando um campo sai ou muda de sentido.

| Campo | Conteúdo |
| --- | --- |
| `format` | versão do formato, hoje 1 |
| `items` | os itens |
| `name`, `folder` | nome e pasta |
| `name_bytes` | bytes do nome, só quando ele não é UTF-8 válido |
| `change` | `new`, `grew`, `shrank`, `gone`, `same` ou `unknown` |
| `before_bytes`, `after_bytes` | espaço no disco em cada data |
| `difference_bytes` | a diferença, ou `null` quando não dá para comparar |

## Decisões

- **Formato próprio, em colunas.** Um milhão de itens ocupa 7 MB e abre em 0,16 s. JSON ocuparia dezenas de vezes mais.
- **`flate2` e `crc32fast`.** O projeto já os traz por outras dependências. O `zstd`, previsto no planejamento, exigiria compilar C.
- **O arquivo é tratado como suspeito.** Ele pode vir de outra pessoa. O leitor não usa `unsafe` e passa por fuzzing a cada mudança.
- **Maiúsculas seguem o sistema de onde a leitura veio.** No Windows, `Fotos` e `fotos` são a mesma pasta.
- **A comparação guarda só o que mudou.** O que ficou igual é lido das árvores.
- **O número do disco vem do sistema**, e não do nome, que a pessoa pode mudar.
- **Sem salvar sozinho.** Guardar os nomes dos arquivos é uma escolha da pessoa.

## Como testar

```
cargo test -p hectare-snapshot -p hectare-snapshot-ui
cargo bench -p hectare-snapshot
```

A ida e a volta são testadas com árvores sorteadas, com o arquivo cortado em cada ponto e com bytes trocados. A comparação é conferida com uma versão lenta e simples. O fuzzing roda no GitHub, no Linux.

## Medições

Ryzen 5 5600X, Windows 11.

| Operação | 1 milhão de itens | 3,3 milhões |
| --- | --- | --- |
| Salvar | 0,43 s | 1,74 s |
| Abrir | 0,16 s | 0,62 s |
| Comparar | 0,06 s | 0,22 s |
| Arquivo | 7,1 MB | 23,4 MB |

Quadros da tela Comparar, em janela de 1600 × 900 e tela de 144 Hz, com duas leituras de 1 milhão de arquivos em que mais de um terço mudou:

| Situação | 95% dos quadros | Pior quadro |
| --- | --- | --- |
| Rolar a lista de pastas | 7,7 ms | 12,7 ms |
| Rolar milhares de arquivos por quadro | 9,6 ms | 13,5 ms |
| Passar o mouse no gráfico | 7,7 ms | 8,2 ms |
| Trocar de lista para gráfico e de volta | 7,7 ms | 9,9 ms |
| O disco muda e tudo é comparado de novo | 7,7 ms | 10,4 ms |

```
cargo run --release -p hectare-snapshot-ui --example medir_comparacao
```

Em algumas execuções, o ritmo da janela inteira caiu para cerca de 30 quadros por segundo. O mesmo acontece no `medir_busca`, que não usa nada desta fatia, e a causa não foi achada. Por isso, as três últimas partes valem para a medição feita logo depois de abrir a janela.

## Limites conhecidos

- A leitura salva não é atualizada: comparar com agora exige ler o disco de novo. O motivo está em [docs/diario-ntfs.md](docs/diario-ntfs.md).
- Com mais de 32 mil pastas uma dentro da outra, a leitura não pode ser salva.
