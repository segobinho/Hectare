# Aplicativo

O Hectare com janela. Você escolhe um disco ou uma pasta, acompanha a leitura e navega pelo resultado.

```
cargo run --release -p hectare-app
```

## Regras

- Não tem regra própria sobre arquivos nem sobre leitura. Só junta as telas das fatias.
- A janela nunca espera o disco. Leitura, ordenação e gravação das preferências rodam fora dela.
- Tudo funciona por mouse e por teclado.

## Como funciona

1. `main.rs` chama `run_helper` antes de tudo: na leitura rápida, o Windows abre este mesmo programa como administrador, e nesse caso não há janela.
2. `preferences.rs` lê as escolhas da pessoa, e o `hectare-design` aplica o tema e o idioma.
3. `window.rs` monta as abas e a tela de cada momento, e `window/bar.rs`, a barra do topo. `window/tabs.rs` tem as abas, e `window/readings.rs` liga as leituras salvas às outras telas.
4. `settings.rs` tem as páginas de aparência, idioma e sobre. As opções de leitura vêm da fatia de varredura.

| Atalho | Ação |
| --- | --- |
| F5 | ler de novo |
| Shift+F5 | cancelar a leitura |
| Ctrl+F | buscar |
| Ctrl+, | configurações |
| Esc | sair das configurações e das leituras salvas |

Os atalhos da tabela e do gráfico estão no README da exploração, e os da lista de resultados, no da análise.

## Preferências

Ficam em `preferences.json`, na pasta de configuração do usuário:

| Sistema | Pasta |
| --- | --- |
| Windows | `%APPDATA%\Hectare` |
| Linux | `$XDG_CONFIG_HOME/Hectare` ou `~/.config/Hectare` |
| macOS | `~/Library/Application Support/Hectare` |

Os temas da pessoa ficam em `themes`, dentro dela. O formato está no guia visual.

## Decisões

- **Um campo ausente ou desconhecido não estraga o arquivo.** Versões diferentes do programa podem ler as mesmas preferências.
- **Um arquivo danificado vira uma cópia.** O programa abre com os valores padrão, avisa e guarda o antigo como `preferences-damaged.json`.
- **A gravação usa um arquivo novo, trocado no fim.** Uma queda de energia não deixa o arquivo pela metade.
- **A pasta de configuração é achada com três variáveis de ambiente.** São poucas linhas, e dispensam mais uma dependência direta.
- **As animações seguem a opção do Windows até a pessoa escolher.** O GPUI não consulta essa opção, então `animations.rs` pergunta ao Windows com o crate `windows`, que o GPUI já traz.
- **As análises esperam a leitura terminar.** Uma resposta pela metade enganaria. As abas delas ficam desligadas até lá.
- **O campo Buscar da barra é um botão.** Ele abre a tela em que estão os filtros, com o cursor no nome.
- **A leitura continua ao voltar ao início.** A barra mostra um botão para retornar a ela.
- **A limpeza ocupa a janela inteira.** Enquanto algo está sendo apagado, não dá para ler de novo nem mudar de tela, porque a árvore mudaria no meio.
- **A pasta das preferências entra na proteção.** Só o programa sabe onde ela está.
- **Uma leitura antiga usa as mesmas telas.** A data fica no topo e em uma faixa, e tudo o que apaga ou relê sai da tela e do teclado.
- **As leituras salvas ficam fora da pasta de preferências.** Elas são só deste computador, e a pasta de preferências pode ser sincronizada pelo Windows.
- **Abas e botões de funções futuras não aparecem.** Nada na tela deixa de funcionar.

## Como testar

```
cargo test -p hectare-app
```

Os testes abrem a janela inteira em um ambiente simulado, com pastas temporárias, cliques e teclas.

## Limites conhecidos

- O tamanho e a posição da janela não são lembrados.
- "Licenças" abre a página do projeto. Os textos completos entram junto com o instalador.
