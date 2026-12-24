# hectare-testkit

Ferramentas usadas só nos testes do Hectare.

## Regras

- Só aparece em `[dev-dependencies]`. Nunca vai para o programa final.

## Como funciona

- `architecture`: lê os crates do projeto com `cargo metadata` e confere as regras de `docs/organizacao.md`. Ele verifica a pasta de cada crate, as dependências permitidas, o uso do GPUI e se existe um `README.md`.
- `reference`: árvore simples e lenta, que calcula o resultado esperado. É a segunda opinião dos testes.
- `compare`: põe a árvore de verdade no formato da referência.
- `simple_scan`: varredura de pastas reais, de uma thread, para conferir a varredura de verdade.
- `generator`: árvores aleatórias pequenas e alterações, para os testes de propriedades.
- `large`: árvores de milhões de itens, geradas pasta por pasta.
- `ntfs`: bytes do NTFS montados à mão, para testar o leitor. Não usa o `hectare-ntfs`, pelo mesmo motivo da referência.
- `measure`: pico de memória do teste que está rodando.

## Decisões

- **Regras em um teste comum.** Rodam junto com `cargo test`, sem ferramenta extra para instalar.
- **`serde_json` para ler a saída do Cargo.** O formato da saída é JSON.
- **`proptest` no gerador.** Quando um caso falha, ele procura sozinho a menor árvore que ainda falha.
- **A referência não usa o `hectare-core`.** Se usasse, um erro de lá poderia aparecer igual nos dois lados. Só `compare` conhece os dois lados.

## Como testar

```
cargo test -p hectare-testkit
```

Se uma regra mudar em `docs/organizacao.md`, mude também `src/architecture.rs` e os casos em `src/architecture/tests.rs`.

## Limites conhecidos

- A regra do GPUI é pelo nome da dependência: vale para todo crate que começa com `gpui`.
- A referência percorre todas as pastas acima de cada item, então só serve para árvores pequenas.
