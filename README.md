# Hectare

Analisador de armazenamento em Rust, com interface em [GPUI](https://github.com/zed-industries/gpui). Mostra o que ocupa espaço no disco e ajuda a liberar.

**Situação:** em desenvolvimento, na Etapa 13 de 16. O programa com janela já lê um disco ou uma pasta e mostra o resultado em uma tabela em árvore, em treemap e em sunburst. Também busca arquivos por nome, tipo, tamanho e idade, e exporta o resultado. O que não serve mais vai para a Lixeira ou é excluído, depois de conferido. Enquanto está aberto, o programa relê sozinho as pastas que mudam. Com a sua permissão, lê um disco NTFS inteiro pela tabela de arquivos dele.

## Objetivos

- No Windows, ler direto a tabela de arquivos do NTFS, para varrer o disco rápido.
- Em outros discos e sistemas, varrer as pastas em paralelo.
- Mostrar o resultado em tabela, treemap e sunburst, sem travar.
- Encontrar arquivos em todo o disco por nome, tipo, tamanho e idade.
- Limpar com cautela: Lixeira por padrão e pastas do sistema protegidas.

## Como compilar

Instale o [Rust](https://rustup.rs). A versão certa é baixada sozinha, a partir de `rust-toolchain.toml`.

```
cargo test
cargo run --release -p hectare-app
cargo run --release -p hectare-cli -- scan <PASTA>
cargo run --release -p hectare-cli -- search <PASTA> --kind video --larger-than 1GB
cargo run --release -p hectare-cli -- volumes
```

O primeiro comando abre a janela. No Linux, ela precisa das bibliotecas listadas em `.github/workflows/ci.yml`.

## Onde encontrar

| Pasta | Conteúdo |
| --- | --- |
| `apps/desktop` | programa com janela |
| `apps/cli` | comando `hectare` |
| `features/analyze` | busca, maiores arquivos, tipos e idade |
| `features/cleanup` | lista de limpeza, Lixeira e exclusão |
| `features/explore` | tabela e gráficos |
| `features/scan` | varredura, início e andamento |
| `shared/core` | árvore de arquivos e somas |
| `shared/design` | guia visual, temas e componentes |
| `shared/session` | o que está aberto e selecionado |
| `shared/testkit` | ferramentas de teste |
| `docs/organizacao.md` | como as pastas são organizadas |
| `docs/planejamento` | pesquisa, arquitetura, testes e etapas |
| `docs/decisoes` | decisões técnicas e seus motivos |

## Licença

À sua escolha: [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).

Toda contribuição enviada ao projeto é oferecida nas duas licenças, sem condições adicionais.
