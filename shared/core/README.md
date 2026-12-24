# hectare-core

Modelo de dados do Hectare. Todas as outras partes do projeto usam este crate.

## Regras

- Não acessa disco, sistema operacional nem interface.
- Nenhuma soma estoura em silêncio: o resultado que não cabe em 64 bits vira `None`.

## Como funciona

Por enquanto há um tipo:

- `ByteSize`: quantidade de bytes, com soma verificada e texto legível.

## Decisões

- **Múltiplos de 1024 com os símbolos KB, MB e GB.** É o que o Windows Explorer mostra, então os números podem ser comparados. Os símbolos KiB e MiB seriam mais exatos, mas pouca gente os reconhece.
- **Uma casa decimal, arredondada para o mais próximo.** O Explorer mostra três algarismos significativos e corta o resto, então a última casa pode diferir.
- **Aritmética só com inteiros.** Ponto flutuante perde exatidão em valores grandes.
- **O separador decimal fica para a interface.** `HumanSize` entrega as partes separadas, e cada idioma monta o texto.

## Como testar

```
cargo test -p hectare-core
```

As propriedades rodam com 1.000 casos aleatórios. Para fechar uma etapa, use 100 mil, com a variável `PROPTEST_CASES=100000`.

## Limites conhecidos

A árvore de arquivos chega na Etapa 1.
