# Segurança do processo auxiliar

Ler a MFT exige administrador. Em vez de dar esse poder ao Hectare inteiro, `hectare scan --elevate` abre um segundo processo, que é o único a recebê-lo. Este documento diz o que ele pode fazer, o que foi considerado e o que fica de fora.

## O que o auxiliar faz

1. Conecta-se ao canal cujo nome recebeu e confere quem o criou.
2. Recebe um único pedido: a letra de um volume, o número da pasta por onde começar e quantas threads usar.
3. Lê a MFT desse volume e envia o nome, a pasta, os tamanhos, a data e as marcas de cada item.
4. Termina.

Ele não escreve no disco, não apaga e não abre arquivos. O pedido não tem nenhum caminho.

## Ameaças e proteções

| Ameaça | Proteção | Onde é testada |
| --- | --- | --- |
| Usar o auxiliar para mexer no disco | só existe o pedido de leitura da MFT, e o volume é aberto só para leitura | `protocol.rs` só tem duas ordens |
| Usar o auxiliar para ler o conteúdo de arquivos | ele não passa adiante o acesso ao disco nem os bytes lidos, só nomes e números | formato de `Items` |
| Outra conta entrar no canal | só quem criou o canal e os administradores têm acesso | `another_account_cannot_connect` |
| Alguém entrar pela rede | o canal recusa conexões de fora | opção `PIPE_REJECT_REMOTE_CLIENTS` |
| Outro programa criar o canal antes | nome com 128 bits aleatórios, e a criação falha se o nome já existir | opção `FILE_FLAG_FIRST_PIPE_INSTANCE` |
| Outro programa da mesma conta entrar no lugar do auxiliar | o canal aceita uma conexão só, e o número do processo é conferido | `whoever_connects_first_must_be_the_helper` |
| Fazer o auxiliar abrir outro arquivo ou um endereço da rede, no lugar do canal | o nome só pode ter 32 letras e números | `a_pipe_takes_a_single_visitor_and_no_strange_name` |
| O lado comum agir com a identidade do auxiliar | a conexão usa o nível que só permite identificar | opção `SECURITY_IDENTIFICATION` |
| Mensagens estragadas ou maliciosas | versão, limite de 256 KB e conferência de cada campo, nos dois lados | `helper/tests.rs` e fuzzing |
| Tamanhos falsos que esgotem a memória | nada é reservado além da mensagem que chega, e a árvore só cresce com os itens recebidos | fuzzing |
| O auxiliar ficar aberto | uma thread dele só espera o canal fechar, e então encerra o processo, mesmo com uma leitura presa | `cancelling_answers_fast_and_the_helper_leaves` |
| O auxiliar esperar para sempre por um pedido | ele desiste em 30 segundos | |

O número do processo é uma proteção a mais, e não a principal, porque [pode ser enganado](https://projectzero.google/2019/09/windows-exploitation-tricks-spoofing.html).

## O que fica sem proteção

- **Um programa malicioso que já roda na sua conta.** Ele pode trocar o arquivo do Hectare, ou uma biblioteca na pasta dele, antes de você permitir. Também pode abrir o Hectare por conta própria e, se você permitir, receber a lista de arquivos. A resposta é instalar em uma pasta protegida e assinar o programa, o que fica para a distribuição.
- **Nomes de arquivos de outras contas.** Quem recebe a permissão vê os nomes e os tamanhos de todos os arquivos do volume.
- **Uma pergunta que ficou aberta.** Se a varredura for cancelada antes da resposta, a pergunta do Windows continua na tela. Se for aceita depois, o auxiliar não acha o canal e termina.

## Regras para mudanças

- O auxiliar nunca ganha uma ordem que escreva, apague ou abra um caminho.
- Um campo novo precisa ser conferido na chegada, ter teste com valor errado e mudar `VERSION`.
- Antes de fechar uma mudança nas mensagens, o fuzzing roda por uma hora.
