# hectare-testkit

Ferramentas usadas só nos testes do Hectare.

## Regras

- Só aparece em `[dev-dependencies]`. Nunca vai para o programa final.

## Como funciona

- `architecture`: lê os crates do projeto com `cargo metadata` e confere as regras de `docs/organizacao.md`. Ele verifica a pasta de cada crate, as dependências permitidas, o uso do GPUI e se existe um `README.md`.

## Decisões

- **Regras em um teste comum.** Rodam junto com `cargo test`, sem ferramenta extra para instalar.
- **`serde_json` para ler a saída do Cargo.** É a única dependência, e o formato da saída é JSON.

## Como testar

```
cargo test -p hectare-testkit
```

Se uma regra mudar em `docs/organizacao.md`, mude também `src/architecture.rs` e os casos em `src/architecture/tests.rs`.

## Limites conhecidos

- A regra do GPUI é pelo nome da dependência: vale para todo crate que começa com `gpui`.
- O gerador de árvores de teste chega na Etapa 1.
