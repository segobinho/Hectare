# Como contribuir

Leia antes [docs/organizacao.md](docs/organizacao.md), que explica onde cada coisa fica.

## Antes de enviar

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps
```

Os quatro comandos precisam passar sem avisos, no Windows e no Linux. O GitHub Actions repete essa verificação e usa o [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) para conferir as dependências.

## Regras

- Cada mudança vem com testes. Todo erro corrigido ganha um teste que falhava antes.
- Nenhum teste é desativado para fazer uma mudança passar.
- `unwrap` e `expect` só aparecem em testes. `unsafe` só é aceito em `features/scan/engine/src/sys/windows/calls.rs` e em `features/cleanup/logic/src/sys/recycle.rs`, com comentário que explique por que é correto.
- Uma dependência nova precisa de justificativa no README do crate que a usa.
- Uma decisão que afeta o projeto inteiro vira um arquivo em `docs/decisoes`.
- Não copie código do SquirrelDisk (AGPL) nem do WinDirStat (GPL). As licenças não são compatíveis com a do Hectare.

## Commits

Em português, com o lugar da mudança e o que ela faz, como `core: soma tamanhos sem estouro`.
