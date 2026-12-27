# Decisões

Aqui ficam as decisões que afetam o projeto inteiro. As que valem para um só crate ou fatia ficam no `README.md` dele. O contexto das primeiras 16 está em [docs/planejamento](../planejamento/hectare-planejamento.md).

Para mudar uma decisão aceita, crie um arquivo novo que explique o motivo e marque a antiga como substituída.

| Nº | Decisão |
| --- | --- |
| [0001](0001-plataformas.md) | Windows primeiro, com Linux e macOS pelo motor comum |
| [0002](0002-licenca.md) | Licença MIT ou Apache-2.0, sem copiar código das referências |
| [0003](0003-leitor-ntfs-proprio.md) | Leitor de NTFS próprio |
| [0004](0004-varredura-propria.md) | Varredura própria |
| [0005](0005-uma-thread-dona-da-arvore.md) | Uma thread dona da árvore, com lotes por canal |
| [0006](0006-vetores-continuos.md) | Vetores contínuos com índices `u32` |
| [0007](0007-tamanho-em-disco.md) | Tamanho em disco como padrão, com o lógico ao lado |
| [0008](0008-processo-auxiliar-mft.md) | Processo auxiliar para a MFT |
| [0009](0009-snapshot-explicito.md) | Snapshot explícito |
| [0010](0010-gpui-kit-versao-fixa.md) | `gpui-kit` com versão fixa |
| [0011](0011-treemap-squarified.md) | Treemap squarified como padrão |
| [0012](0012-threads-do-sistema.md) | Threads do sistema na varredura |
| [0013](0013-crates-por-etapa.md) | Crates criados só na etapa que os usa |
| [0014](0014-fatias-verticais.md) | Pastas em fatias verticais, com testes e documentação em cada fatia |
| [0015](0015-logica-e-tela-separadas.md) | Lógica e tela de cada fatia em crates vizinhos |
| [0016](0016-visual-antes-do-codigo.md) | Visual aprovado em protótipos antes do código de tela |
| [0017](0017-temas-sem-valores-soltos.md) | Toda aparência vem do tema |
| [0018](0018-lixeira-propria.md) | Lixeira própria e segundo lugar com `unsafe` |
| [0019](0019-arvore-regravada.md) | A árvore é regravada a cada atualização |
