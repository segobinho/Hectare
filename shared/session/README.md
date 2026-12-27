# hectare-session

O que está aberto agora: o lugar, a árvore, a pasta atual, a seleção, a ordem e a lista de limpeza. As telas de todas as fatias leem e mudam o mesmo estado, sem se conhecerem.

## Regras

- Não lê disco. Quem lê entrega o resultado com o número da leitura.
- Um resultado atrasado, de uma leitura já trocada por outra, é descartado.
- Os itens são guardados pelo caminho, e não pelo número na árvore, que muda a cada leitura.
- A lista de limpeza só guarda. Quem decide o que entra nela e quem apaga é a fatia de limpeza.
- Nenhum item da lista fica dentro de outro, e trocar de lugar esvazia a lista.
- A pasta atual sempre existe. Se ela sumir, a mais próxima que existe toma o lugar.

## Como funciona

1. `start` abre um lugar e devolve o número da leitura.
2. `show_preview` mostra o que já foi lido, e `show_tree` mostra o resultado.
3. `set_disk` informa o espaço, se o lugar for um disco inteiro.
4. As telas observam a `Session` e se atualizam quando ela muda.

`show_saved` abre uma leitura salva. `taken` devolve então a data dela, e `current_tree`, que só vale para o que foi lido agora, nada devolve. Com uma leitura salva, `can_clean` responde que não, e a lista de limpeza não aceita itens.

`show_cancelled` mostra uma leitura que não foi até o fim, e então `can_clean` responde que não. Depois de uma limpeza, ou quando o disco muda, `update_tree` troca a árvore por uma mais nova sem fechar nada.

## Decisões

- **Ler o mesmo lugar de novo mantém o que está na tela.** O resultado antigo só sai quando chega o primeiro número novo. Sem isso, a tabela piscava em leituras rápidas.
- **Selecionar abre as pastas acima do item.** Assim, a seleção feita em outra tela sempre aparece na tabela.
- **Um modelo só, em vez de mensagens entre telas.** Com mensagens, cada tela nova precisaria conhecer as outras.

## Como testar

```
cargo test -p hectare-session
```
