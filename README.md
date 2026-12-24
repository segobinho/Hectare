# Hectare

Analisador de armazenamento em Rust, com interface em [GPUI](https://github.com/zed-industries/gpui). Mostra o que ocupa espaço no disco e ajuda a liberar.

**Situação:** em desenvolvimento, na Etapa 2 de 16. Já é possível varrer uma pasta pelo terminal. A interface chega na Etapa 9.

## Objetivos

- No Windows, ler direto a tabela de arquivos do NTFS, para varrer o disco rápido.
- Em outros discos e sistemas, varrer as pastas em paralelo.
- Mostrar o resultado em tabela, treemap e sunburst, sem travar.
- Limpar com cautela: Lixeira por padrão e pastas do sistema protegidas.

## Como compilar

Instale o [Rust](https://rustup.rs). A versão certa é baixada sozinha, a partir de `rust-toolchain.toml`.

```
cargo test
cargo run --release -- scan <PASTA>
```

## Onde encontrar

| Pasta | Conteúdo |
| --- | --- |
| `apps/cli` | comando `hectare` |
| `features/scan` | varredura de pastas |
| `shared/core` | árvore de arquivos e somas |
| `shared/testkit` | ferramentas de teste |
| `docs/organizacao.md` | como as pastas são organizadas |
| `docs/planejamento` | pesquisa, arquitetura, testes e etapas |
| `docs/decisoes` | decisões técnicas e seus motivos |

## Licença

À sua escolha: [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).

Toda contribuição enviada ao projeto é oferecida nas duas licenças, sem condições adicionais.
