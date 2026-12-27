# Limpeza

Libera espaço sem apagar o que não devia. A pessoa junta itens em uma lista, confere, confirma, e só então algo sai do disco.

- `logic/` (`hectare-ops`) confere e apaga, sem tela.
- `ui/` (`hectare-ops-ui`) tem a lista, a confirmação, o andamento, o resultado e os botões que as outras telas mostram.

As telas aprovadas estão em [docs/telas.md](docs/telas.md), e a lista do que nunca sai, em [docs/caminhos-protegidos.md](docs/caminhos-protegidos.md).

## Regras

- Só o `Cleaner`, da tela de limpeza, chama o `hectare-ops`, e sempre depois de perguntar.
- A Lixeira é o caminho padrão. Excluir de vez exige marcar que não dá para restaurar.
- Cada item é conferido duas vezes no disco: antes da pergunta e na hora de sair.
- Um arquivo que mudou depois da leitura fica. Uma pasta que mudou aparece na pergunta com a contagem nova.
- O que for criado em uma pasta depois da pergunta fica.
- Um link sai sozinho. O destino dele nunca é tocado.
- O que não cabe na Lixeira fica. Nada é excluído de vez sem a pessoa pedir isso.
- O Hectare nunca pede permissão de administrador para apagar.
- Uma leitura cancelada ou em andamento não permite limpeza, porque não mostra tudo que há em uma pasta.

## Como funciona

1. A tela pede para adicionar itens. O `Guard` barra os protegidos, e a `Session` guarda os outros.
2. `prepare` compara cada item com o disco e devolve um `Plan`: o que sai, o que mudou e o que foi recusado. De cada pasta, guarda uma marca por arquivo.
3. A pessoa confirma.
4. `run` abre a pasta que contém o item e a prende, confere de novo e apaga. Presa, ela não pode ser trocada por um link no meio do caminho.
5. Cada item volta como `Outcome`: o que saiu e, se algo ficou, por quê.
6. A tela tira da árvore só o que saiu. O disco não é lido de novo.

| Arquivo de `logic/` | Conteúdo |
| --- | --- |
| `target.rs` | um item da árvore com o que se sabe dele |
| `protect.rs`, `protect/` | lugares protegidos de cada sistema |
| `plan.rs`, `contents.rs` | conferência e a marca do que há em uma pasta |
| `run.rs` | execução do plano |
| `delete.rs` | exclusão, pasta por pasta, sem recursão |
| `trash.rs` | Lixeira |
| `reason.rs`, `progress.rs` | por que um item ficou; andamento e parada |
| `sys/` | o que muda entre os sistemas |

| Arquivo de `ui/` | Conteúdo |
| --- | --- |
| `cleaner.rs`, `cleaner/adding.rs` | os pontos da limpeza e o que entra na lista |
| `check.rs` | conferência e limpeza fora da thread da tela |
| `confirm.rs` | a pergunta |
| `page.rs`, `report.rs` | desenho de cada ponto e o resultado |
| `table.rs`, `table/items.rs`, `rows.rs` | tabela da lista e do que ficou |
| `buttons.rs` | botões no rodapé das outras telas |
| `actions.rs` | atalhos |

| Tecla | Ação |
| --- | --- |
| Delete em outra tela | põe o item na lista, ou o tira |
| Espaço na lista | marca ou desmarca |
| Delete na lista | tira da lista, sem apagar nada |
| Esc | fecha a pergunta ou volta para a tela anterior |

## Decisões

- **Lixeira própria, sem o crate `trash`.** Ele apaga de vez, sem avisar, o que não cabe na Lixeira. O motivo completo está em [docs/decisoes/0018](../../docs/decisoes/0018-lixeira-propria.md).
- **O que vale é o disco, e não a resposta do sistema.** Depois de cada item, o Hectare olha se ele ainda existe.
- **A pasta é presa enquanto é esvaziada.** Sem isso, outro programa poderia trocá-la por um link para outro lugar entre a conferência e a exclusão.
- **Uma marca de 64 bits por arquivo, e não a lista de nomes.** Uma pasta com muitos arquivos não ocupa a memória com os caminhos deles. A chave é sorteada a cada limpeza.
- **`dirs` para as pastas da pessoa.** Documentos e Downloads podem ter mudado de lugar, e só o sistema sabe onde estão.
- **`winapi-util` para a identidade do arquivo.** O GPUI já o traz, e ele evita código `unsafe` aqui.
- **Até 10 mil resultados da busca de uma vez.** Uma lista maior ninguém confere.
- **O espaço da Lixeira aparece como "pronto para liberar".** Ele só fica livre quando a pessoa a esvazia.
- **No Linux, a Lixeira é a do `gio`.** Sem ele, só há a exclusão de vez.

## Como testar

```
cargo test -p hectare-ops -p hectare-ops-ui
```

Os testes apagam só arquivos inventados, em pastas temporárias. Dois deles, que mexem com a Lixeira e com um disco de verdade, ficam de fora da execução comum. O GitHub os executa. Para executá-los aqui, sabendo que alguns arquivos inventados vão para a sua Lixeira:

```
cargo test -p hectare-ops -- --ignored
```

## Medições

Ryzen 5 5600X, Windows 11, SSD, programa final.

| Medida | Resultado | Meta |
| --- | --- | --- |
| Excluir 100 mil arquivos | 25 s | |
| Maior espera da janela enquanto isso | 1,7 ms | 100 ms |
| Parar no meio | menos de 0,2 s | 0,2 s |
| Tirar cem pastas de uma árvore com 1 milhão de itens | 27 ms | |

A espera da janela é o tempo que ela leva para responder a outro programa, medido 17 mil vezes durante a exclusão. Tirar os itens da árvore e desenhar o gráfico acontecem fora da janela. O desenho está medido em `features/explore`.

## Limites conhecidos

- Esvaziar a Lixeira e restaurar itens é com o sistema.
- Um arquivo com outro nome fora da lista não libera espaço. A pergunta avisa.
- A conferência compara data e tamanho, e não o conteúdo. O conteúdo dos arquivos nunca é lido.
- Uma pasta com outro disco montado dentro não vai para a Lixeira. Excluída de vez, ela perde o resto, e o disco fica.
- Enquanto uma pasta vai para a Lixeira, o Windows não permite prendê-la por dentro. Um arquivo criado nela nesse instante vai junto, e pode ser restaurado.
