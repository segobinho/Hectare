# Guia visual

Define como o Hectare se apresenta: nome, símbolo, cores, letras, componentes e textos. Foi desenhado na Etapa 8. O código é o crate `hectare-design`.

<img src="docs/simbolo.svg" alt="Símbolo do Hectare" width="96">

A direção se chama Vista aérea. O treemap lembra um terreno visto de cima, dividido em lotes. O símbolo é um H formado pelos caminhos entre eles.

As telas ficam em `features/<fatia>/docs/telas.md`. As de configurações estão no fim deste guia.

## Trocar a identidade

Nenhuma tela escreve uma cor, um tamanho ou uma letra. Ela pede pelo nome da função, e o tema responde.

1. **Tema.** Um arquivo com quatro cores principais, cores dos gráficos, letra, cantos e espaçamento, em claro e escuro.
2. **Funções.** O que falta no arquivo é calculado: painel, bordas, texto secundário, estado do mouse. O tema pode ajustar qualquer uma.
3. **Componentes.** Usam só as funções.

Um tema novo é um arquivo novo na pasta de temas. O programa aplica a mudança com a janela aberta. Se o arquivo tiver erro, o tema atual continua e a tela mostra a linha do problema.

O teste `screens` do `hectare-testkit` procura valores soltos e textos sem tradução nos crates de tela.

### Criar um tema

1. Copie um arquivo de `assets/themes/` para a pasta de temas. O caminho dela aparece em Configurações, Aparência.
2. Mude o nome do arquivo e o campo `name`. O nome do arquivo identifica o tema nas preferências.
3. Mude as cores e salve. O programa confere a pasta uma vez por segundo.

| Campo | Conteúdo |
| --- | --- |
| `name`, `name_en` | nome em português e em inglês. O segundo é opcional |
| `font` | uma das letras do programa ou uma instalada no sistema |
| `radius`, `spacing` | canto em pixels e multiplicador das distâncias |
| `light`, `dark` | as cores de cada modo |

Em cada modo, só as quatro cores principais e as dos gráficos são obrigatórias. Um arquivo com o nome de um tema do programa fica no lugar dele.

## Código

| Arquivo | Conteúdo |
| --- | --- |
| `design.rs` | `Design`: o tema em uso e as medidas, ao alcance de qualquer tela |
| `colors.rs` | as cores prontas para a tela, com as dos gráficos |
| `theme.rs`, `color.rs` | leitura do arquivo e cores calculadas |
| `library.rs`, `watch.rs` | temas do programa e da pasta |
| `format.rs` | números, tamanhos, datas e nomes dos tipos e das idades no idioma em uso |
| `assets.rs` | letras, ícones e símbolo |
| `components/` | peças que as telas usam |

## Temas

| Tema | Modo | Barra | Fundo | Texto | Destaque | Ajustes |
| --- | --- | --- | --- | --- | --- | --- |
| Vista aérea | claro | `#0E3A42` | `#FFFFFF` | `#10292E` | `#F2C14E` | painel `#F3F7F6`, pasta no gráfico `#EEF4F3`, texto secundário `#4F666B`, bordas `#718A8E`, divisórias `#DCE6E6`, seleção `#FBE9BF`, texto da seleção `#3B2C04`, barras `#2C7480` |
| Vista aérea | escuro | `#0E3A42` | `#0B2227` | `#EAF4F4` | `#F2C14E` | painel `#0E292F`, pasta no gráfico `#12313A`, texto secundário `#9DB8BC`, bordas `#5E858E`, divisórias `#1D3F46`, barras `#7FB9C2` |
| Grafite | claro | `#FFFFFF` | `#FFFFFF` | `#171717` | `#171717` | seleção `#DEDEDE`, texto da seleção `#171717` |
| Grafite | escuro | `#141414` | `#141414` | `#F0F0F0` | `#F0F0F0` | seleção `#3A3A3A`, texto da seleção `#FFFFFF` |
| Planta | claro | `#FFFFFF` | `#FFFFFF` | `#14171A` | `#C2185B` | seleção `#FBE3EC`, texto da seleção `#8E0E40` |
| Planta | escuro | `#111315` | `#111315` | `#ECEEF0` | `#FF7BAC` | nenhum |
| Alto contraste | claro | `#000000` | `#FFFFFF` | `#000000` | `#0033CC` | texto secundário `#333333`, bordas `#000000` |
| Alto contraste | escuro | `#000000` | `#000000` | `#FFFFFF` | `#FFE600` | texto secundário `#DDDDDD`, bordas `#FFFFFF` |

O que não aparece em "Ajustes" é calculado. O texto sobre uma cor cheia é preto ou branco, o que tiver mais contraste.

| Tema | Letra | Canto | Espaçamento |
| --- | --- | --- | --- |
| Vista aérea | Figtree | 3 | 1 |
| Grafite | Inter | 4 | 1 |
| Planta | IBM Plex Sans | 0 | 0,9 |
| Alto contraste | Atkinson Hyperlegible | 2 | 1,2 |

O canto é a base em pixels. Botões e janelas usam valores um pouco maiores a partir dela. O espaçamento multiplica as alturas e as distâncias.

## Cores dos tipos de arquivo

Os quatro temas usam as mesmas cores.

| Tipo | Claro | Escuro |
| --- | --- | --- |
| Vídeos | `#01435C` | `#0B80A5` |
| Imagens | `#0497B8` | `#6CE8F5` |
| Áudio | `#8A3989` | `#D697E7` |
| Documentos | `#9C871C` | `#DBF594` |
| Compactados | `#C96587` | `#FEBEA9` |
| Programas | `#692301` | `#BD5A52` |
| Código | `#0E6A07` | `#A1C565` |
| Outros | `#67645F` | `#9B9893` |

Idade e nível usam uma cor só, do mais fraco ao mais forte.

## Estados

| Estado | Claro | Escuro |
| --- | --- | --- |
| Deu certo | `#1B6B3A` | `#8FD694` |
| Atenção | `#8A4B00` | `#FFB07A` |
| Perigo | `#A5281B` | `#FF9C8F` |

Sempre vêm com ícone e texto. A cor sozinha nunca diz o que aconteceu.

## Regras de cor

- Texto com contraste de pelo menos 4,5 para 1.
- Bordas de campos e formas do gráfico com pelo menos 3 para 1.
- Tipos de arquivo diferentes entre si também nas três simulações de daltonismo.
- A cor de destaque marca a ação principal, a seleção e o foco. Só uma ação principal por tela.

## Letras e ícones

- Figtree no tema padrão. Títulos em peso 600, texto em 400, tabela em 13 pixels.
- Números alinhados à direita, com algarismos da mesma largura.
- A pessoa pode usar 90%, 100% ou 115% do tamanho.
- Ícones Lucide, de traço, com 16 pixels. Ícone sem texto só na engrenagem e no X, com nome para leitores de tela.

As quatro letras são distribuídas com a licença SIL Open Font, e os ícones com a licença ISC. Os arquivos estão em `assets/fonts`, com as licenças.

## Componentes

| Componente | Origem | Uso |
| --- | --- | --- |
| Botões | pronto no `gpui-kit` | principal, comum, discreto e perigo |
| Campos | pronto no `gpui-kit` | busca e filtros |
| Escolhas | pronto no `gpui-kit` | caixa, chave e grupo de opções |
| Menu e dica | pronto no `gpui-kit` | ações do item e detalhes ao passar o mouse |
| Confirmação | pronto no `gpui-kit` | Lixeira e exclusão |
| Tabela | adaptado do `gpui-kit` | árvore, barra de tamanho e seleção do tema |
| Caminho e abas | adaptado do `gpui-kit` | navegação |
| Avisos | adaptado do `gpui-kit` | faixa no topo e bloco com ação |
| Leitura em andamento | novo | quantidade, tamanho e cancelar |
| Cartão de disco | novo | início |
| Peças do gráfico | novo | treemap, sunburst e legenda |
| Tela vazia | novo | pasta vazia, busca sem resultado e lista vazia |

Botões, campos, escolhas e linhas têm os estados normal, mouse, foco do teclado, pressionado e desligado.

## Textos

- Diretos, na voz de quem ajuda. "Ler disco", e não "Iniciar varredura".
- Erro diz o que houve e o que fazer.
- Nunca "liberado" antes de o espaço estar livre de verdade.
- Os mesmos textos existem em português e inglês. Números e datas seguem o idioma.

## Telas de configurações

![Aparência](docs/telas/aparencia.png)

![Leitura](docs/telas/leitura.png)

![Sobre](docs/telas/sobre.png)

## O que já foi conferido

- Telas nos quatro temas, em claro e escuro, sem texto cortado em 1024 × 640.
- Protótipo no navegador em português e inglês, com letra em 115% e nomes longos.
- Tela de exploração em 1920 × 1080 e 3840 × 2160.
- Programa de teste em GPUI: tabela com 1 milhão de linhas e 10 mil retângulos com 95% dos quadros em até 7 ms, e troca de tema com a janela aberta. O sunburst com 3 mil arcos ficou em 7,6 ms.

No programa real, a Figtree aparece com os pesos certos e os algarismos alinhados.

## Cuidados no GPUI

- O texto do `gpui-kit` tem 0,875 do tamanho do tema. `Design` desconta isso.
- `TitleBar` precisa receber a cor do texto. Sem ela, os botões da janela somem no modo claro.
- Um pedido de desenhar de novo feito durante o desenho se perde. Use `window.defer`.
- `TitleBar` cresce com o conteúdo e pode tirar os botões da janela da tela. O conteúdo precisa de `flex_1` com `w_0`.
- Um botão só com ícone tem largura fixa. A folga lateral espreme o ícone, e por isso existe `bar_icon_button`.
- Tab e Shift+Tab só funcionam dentro de `Root`.
