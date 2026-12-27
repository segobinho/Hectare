# Hectare no terminal

O comando `hectare`. Ele só lê opções e mostra resultados: a varredura fica em `features/scan`, a busca, em `features/analyze`, e a comparação, em `features/compare`.

```
hectare scan <PASTA> [--json] [--threads N] [--engine MOTOR] [--elevate] [--ignore PASTA] [--top N]
hectare search <PASTA> [NOME]... [--kind TIPO] [--larger-than TAMANHO] [--unchanged-for DIAS | --age FAIXA]
               [--csv | --json] [--output ARQUIVO] [--top N]
hectare save <PASTA> [--output ARQUIVO]
hectare diff <ANTES> [DEPOIS] [--csv | --json] [--output ARQUIVO] [--top N]
hectare volumes [--json]
```

`scan` varre uma pasta, `search` varre e procura arquivos dentro dela, `save` varre e salva a leitura, `diff` mostra o que mudou entre duas leituras, e `volumes` lista os discos.

Em todos os que varrem:

- `--threads N`: quantas threads leem o disco, até 32. Sem ela, usa duas por núcleo.
- `--engine MOTOR`: como varrer. `mft` lê a tabela de arquivos do NTFS direto do disco e exige um terminal de administrador ou `--elevate`. `folders` lê pasta por pasta. `auto`, o padrão, usa a MFT em um disco NTFS inteiro, se houver permissão. Quando a MFT não pode ser usada, a varredura é feita pasta por pasta e o motivo aparece.
- `--elevate`: se ler a MFT exigir administrador, o Windows pede a permissão. Só um processo auxiliar a recebe, e ele termina junto com a varredura. Vale para um disco inteiro, ou com `--engine mft`. Se você recusar, a varredura é feita pasta por pasta.
- `--ignore PASTA`: não lê esta pasta. Ela aparece marcada como ignorada e sem tamanho. Pode ser repetida.

Só em `scan`:

- `--json`: mostra o resultado no formato descrito abaixo.
- `--top N`: quantos itens da pasta mostrar, do maior para o menor. O padrão é 20.

Só em `search`:

- `NOME`: palavras do nome, em qualquer ordem. Maiúsculas e acentos não importam.
- `--kind TIPO`: `video`, `image`, `audio`, `document`, `archive`, `program`, `code` ou `other`.
- `--larger-than TAMANHO`: só o que ocupa mais que isto, como `500MB` ou `1,5GB`.
- `--unchanged-for DIAS`: só o que não muda há mais dias que isto.
- `--age FAIXA`: só uma faixa: `month`, `half-year`, `year`, `two-years` ou `older`.
- `--csv`, `--json`: planilha ou dados, nos formatos descritos em `features/analyze`.
- `--output ARQUIVO`: grava a planilha ou os dados neste arquivo. No PowerShell, prefira esta opção a `>`, que pode trocar os acentos.
- `--top N`: quantos arquivos mostrar. O padrão é 20 na tela e todos em CSV e JSON.

Em `save` e `diff`:

- `ANTES`, `DEPOIS`: arquivos `.hectare`. Sem `DEPOIS`, a mesma pasta é varrida agora.
- `--output ARQUIVO`: em `save`, onde salvar. Sem ela, a leitura vai para a pasta que o programa com janela usa. Em `diff`, onde gravar a planilha ou os dados.
- `--csv`, `--json`: planilha ou dados, nos formatos descritos em `features/compare`.
- `--top N`: quantos arquivos mostrar. O padrão é 20 na tela e todos em CSV e JSON.

Uma leitura salva mostra os nomes dos arquivos e não tem senha.

Por exemplo, os vídeos com mais de 1 GB que não mudam há um ano:

```
hectare search D:\ --kind video --larger-than 1GB --unchanged-for 365
```

O progresso aparece na saída de erros, e só quando ela é um terminal.

| Código de saída | Significado |
| --- | --- |
| 0 | tudo foi lido e, em `diff`, comparado |
| 1 | o comando não pôde ser feito |
| 2 | opção inválida |
| 3 | o comando terminou, mas parte do disco não pôde ser lida ou comparada |

## Formato do JSON de `scan` e `volumes`

O número em `format` muda quando um campo sai ou muda de sentido. Campos novos podem aparecer sem mudar o número.

| Campo | Conteúdo |
| --- | --- |
| `format` | versão do formato, hoje 1 |
| `elapsed_ms` | duração em milissegundos |
| `engine` | como foi feita: `mft` ou `folders` |
| `fallback` | por que a MFT não foi usada, ou `null`: `unsupported`, `not_ntfs`, `denied`, `refused`, `helper_failed`, `read_failed` ou `inconsistent` |
| `estimated.disk` | o tamanho em disco é uma estimativa |
| `estimated.hard_links` | arquivos com vários nomes podem contar mais de uma vez |
| `root` | a pasta varrida, no formato de um item |
| `entries` | os maiores itens dentro dela |
| `issues.denied`, `issues.failed` | quantas vezes o acesso foi negado e quantas outras falhas houve |
| `issues.vanished` | itens que sumiram durante a varredura |
| `issues.details` | os primeiros 10 mil problemas, com `path`, `operation` (`list_dir`, `read_item` ou `read_record`), `kind` (`denied` ou `failed`) e `os_code` |

Cada item tem:

| Campo | Conteúdo |
| --- | --- |
| `name` | nome; na raiz, o caminho completo |
| `name_bytes` | bytes do nome, só quando ele não é UTF-8 válido |
| `kind` | `file`, `dir`, `link` ou `other` |
| `disk_bytes`, `logical_bytes` | espaço no disco e tamanho do conteúdo |
| `modified` | segundos desde 1970, ou `null`; em pastas, a data mais recente do conteúdo |
| `shared` | o tamanho foi contado em outro nome do mesmo arquivo |
| `complete` | o item e tudo dentro dele foram lidos |
| `files`, `dirs` | só em pastas, a contagem em todos os níveis |
| `ignored` | só em pastas: não foi lida, a pedido |
| `online_only` | só em arquivos: o conteúdo está na nuvem |
| `compressed` | só em arquivos: o conteúdo está compactado no disco |

Em `hectare volumes --json`, a lista `volumes` tem um item por disco:

| Campo | Conteúdo |
| --- | --- |
| `root` | pasta em que o disco começa |
| `label` | nome do disco, ou `null` |
| `file_system` | sistema de arquivos |
| `total_bytes`, `free_bytes` | tamanho e espaço livre |
| `media` | `ssd`, `hdd`, `network` ou `unknown` |

## Decisões

- **`clap` para as opções.** Traz ajuda, mensagens de erro e conferência dos valores.
- **`serde_json` para o JSON.** Cuida dos caracteres que precisam de escape.
- **Caracteres de controle nunca vão para o terminal.** Um nome de arquivo pode conter comandos que mudam a tela, então eles aparecem como texto.

## Como testar

```
cargo test -p hectare-cli
```
