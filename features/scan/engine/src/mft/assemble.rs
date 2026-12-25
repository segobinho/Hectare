//! Agrupa os itens por pasta e os entrega a partir da raiz.

use super::{
    FIRST_DIR, Leaf, MftError, ROOT, Request, Sink,
    pipeline::{Item, Marks, Place, Read},
};
use crate::Control;
use std::{
    ops::Range,
    time::{Duration, Instant},
};

/// Os registros antes deste são do próprio NTFS, menos o da raiz.
const FIRST_COMMON: u64 = 24;
/// Pasta em que o NTFS guarda outros arquivos dele.
const EXTEND: u64 = 11;
/// Grupo dos itens cuja pasta não existe mais. O Windows não aceita `<` em
/// nomes, então nenhum item de verdade se chama assim.
pub(super) const ORPHANS: &str = "<órfãos>";

/// Depois de um cancelamento, quanto tempo há para montar o que foi lido.
const GRACE: Duration = Duration::from_millis(50);

/// Entrega tudo que foi lido.
pub(super) fn assemble(
    read: &Read,
    records: u64,
    request: &Request,
    control: &Control,
    sink: &mut impl Sink,
) -> Result<(), MftError> {
    let mut groups = Groups::new(read, records);
    let root = groups.find(request.dir.index());
    let root = root.filter(|&root| groups.dirs[root].sequence == request.dir.sequence());
    // Se a leitura foi interrompida, a pasta só não apareceu ainda.
    if root.is_none() && !control.is_cancelled() {
        return Err(MftError::Inconsistent);
    }
    // Uma parte pequena da tabela deixa quase tudo sem pasta.
    let wants_orphans = request.dir.index() == ROOT && !control.is_cancelled();
    let mut with_group = wants_orphans && !groups.range(groups.orphans).is_empty();
    loop {
        let mut builder = Builder {
            read,
            groups: &mut groups,
            control,
            sink,
            pending: Vec::new(),
            cancelled_at: None,
        };
        let finished = builder.run(root, with_group)?;
        // Pastas que só levam umas às outras não são alcançadas pela raiz. É
        // raro, e só depois de tudo dá para saber.
        if wants_orphans && finished && !with_group && builder.has_unreached() {
            sink.restart()?;
            groups = Groups::new(read, records);
            with_group = true;
            continue;
        }
        return Ok(());
    }
}

/// Os itens de cada pasta.
///
/// Só um registro em cada dez, mais ou menos, é de uma pasta. Por isso as
/// pastas têm uma numeração própria, e só `numbers` tem o tamanho da MFT.
struct Groups {
    /// Número de cada pasta, pelo registro. [`NOT_A_DIR`] nos outros.
    numbers: Vec<u32>,
    dirs: Vec<Dir>,
    /// Os itens, com os de cada pasta juntos.
    order: Vec<Place>,
    /// Número do grupo dos itens sem pasta, o último de `dirs`.
    orphans: usize,
}

const NOT_A_DIR: u32 = u32::MAX;

struct Dir {
    /// Onde os itens dela começam em `order`.
    start: u32,
    sequence: u16,
    visited: bool,
}

impl Groups {
    fn new(read: &Read, records: u64) -> Self {
        // `read` já conferiu que a quantidade cabe em 32 bits.
        let mut numbers = vec![NOT_A_DIR; records as usize];
        let mut dirs = Vec::new();
        let dir = |sequence| Dir {
            start: 0,
            sequence,
            visited: false,
        };
        for (_, item) in read.items() {
            let number = &mut numbers[item.record as usize];
            if let Some(sequence) = item.sequence
                && *number == NOT_A_DIR
            {
                *number = dirs.len() as u32;
                dirs.push(dir(sequence));
            }
        }
        let orphans = dirs.len();
        dirs.push(dir(0));

        // Conta quantos itens cada pasta tem, e depois põe cada um no lugar.
        let group = |dirs: &[Dir], item: &Item<'_>| {
            let number = numbers.get(item.parent as usize).copied();
            let parent = number.and_then(|number| Some((number, dirs.get(number as usize)?)));
            match parent {
                Some((number, dir)) if dir.sequence == item.parent_sequence => number as usize,
                _ => orphans,
            }
        };
        let is_common = |(_, item): &(Place, Item<'_>)| u64::from(item.record) >= FIRST_COMMON;
        for (_, item) in read.items().filter(is_common) {
            let group = group(&dirs, &item);
            dirs[group].start += 1;
        }
        let mut total = 0;
        for dir in &mut dirs {
            total += dir.start;
            dir.start = total;
        }
        // Cada início está no fim do grupo, e volta uma posição por item.
        let mut order = vec![Place::default(); total as usize];
        for (place, item) in read.items().filter(is_common) {
            let group = group(&dirs, &item);
            dirs[group].start -= 1;
            order[dirs[group].start as usize] = place;
        }
        Self {
            numbers,
            dirs,
            order,
            orphans,
        }
    }

    /// Posições dos itens de um grupo em `order`.
    fn range(&self, group: usize) -> Range<usize> {
        let end = self.dirs.get(group + 1);
        let end = end.map_or(self.order.len(), |dir| dir.start as usize);
        self.dirs[group].start as usize..end
    }

    fn find(&self, record: u64) -> Option<usize> {
        let number = self.numbers.get(usize::try_from(record).ok()?)?;
        (*number != NOT_A_DIR).then_some(*number as usize)
    }

    /// Visita a pasta deste item, se for uma. Devolve o grupo dela na primeira
    /// vez.
    fn visit(&mut self, item: &Item<'_>) -> Option<usize> {
        let group = self.find(item.record.into())?;
        let visited = std::mem::replace(&mut self.dirs[group].visited, true);
        (!visited).then_some(group)
    }

    /// Visita todas as pastas abaixo destes grupos.
    fn visit_all(&mut self, read: &Read, mut pending: Vec<usize>) {
        while let Some(group) = pending.pop() {
            for index in self.range(group) {
                let item = read.item(self.order[index]);
                pending.extend(self.visit(&item));
            }
        }
    }

    /// Uma pasta de cada conjunto que só leva a ele mesmo.
    fn loops(&mut self, read: &Read) -> Vec<Place> {
        let visited: Vec<bool> = self.dirs.iter().map(|dir| dir.visited).collect();
        self.visit_all(read, vec![self.orphans]);
        let mut loops = Vec::new();
        for (place, item) in read.items() {
            if u64::from(item.record) >= FIRST_COMMON
                && let Some(group) = self.visit(&item)
            {
                loops.push(place);
                self.visit_all(read, vec![group]);
            }
        }
        for (dir, visited) in self.dirs.iter_mut().zip(visited) {
            dir.visited = visited;
        }
        loops
    }
}

struct Builder<'a, S> {
    read: &'a Read,
    groups: &'a mut Groups,
    control: &'a Control,
    sink: &'a mut S,
    /// Pastas já entregues cujo conteúdo falta entregar.
    pending: Vec<(usize, u32)>,
    cancelled_at: Option<Instant>,
}

impl<S: Sink> Builder<'_, S> {
    /// Entrega tudo a partir de `root`. Devolve `false` se foi interrompida.
    fn run(&mut self, root: Option<usize>, with_group: bool) -> Result<bool, MftError> {
        let Some(root) = root else {
            // A leitura foi cancelada antes de chegar à pasta. A árvore fica
            // vazia e marcada como incompleta.
            return Ok(false);
        };
        self.groups.dirs[root].visited = true;
        let incomplete = self.read.damaged > 0 || self.control.is_cancelled();
        self.sink.open(FIRST_DIR, incomplete)?;
        let orphans = if with_group {
            Some(self.sink.dir(ORPHANS.as_bytes())?)
        } else {
            None
        };
        self.deliver(root, &[])?;
        if !self.drain()? {
            return Ok(false);
        }
        // O que está em `$Extend` é do NTFS, e não um órfão.
        let extend = self.groups.find(EXTEND);
        self.groups
            .visit_all(self.read, extend.into_iter().collect());
        if let Some(dir) = orphans {
            let loops = self.groups.loops(self.read);
            self.sink.open(dir, false)?;
            self.deliver(self.groups.orphans, &loops)?;
            return self.drain();
        }
        Ok(true)
    }

    fn drain(&mut self) -> Result<bool, MftError> {
        while let Some((group, dir)) = self.pending.pop() {
            if self.control.is_cancelled() {
                let since = self.cancelled_at.get_or_insert_with(Instant::now);
                if since.elapsed() > GRACE {
                    return Ok(false);
                }
            }
            self.sink.open(dir, false)?;
            self.deliver(group, &[])?;
        }
        Ok(true)
    }

    /// Entrega os itens de um grupo, que vão para a pasta aberta.
    fn deliver(&mut self, group: usize, more: &[Place]) -> Result<(), MftError> {
        let own = self.groups.range(group).map(Err);
        for next in own.chain(more.iter().copied().map(Ok)) {
            let place = next.unwrap_or_else(|index| self.groups.order[index]);
            let item = self.read.item(place);
            if item.marks.has(Marks::DIR) {
                // Cada pasta aparece uma vez só, mesmo em uma tabela estragada.
                if let Some(group) = self.groups.visit(&item) {
                    self.pending.push((group, self.sink.dir(item.name)?));
                }
            } else {
                let leaf = Leaf {
                    marks: item.marks,
                    record: item.record,
                    modified: item.modified,
                    disk: item.disk,
                    logical: item.logical,
                };
                self.sink.leaf(item.name, &leaf)?;
            }
        }
        Ok(())
    }

    fn has_unreached(&self) -> bool {
        // Os arquivos do próprio NTFS não são alcançados mesmo.
        let common = self.groups.numbers.iter().skip(FIRST_COMMON as usize);
        let mut dirs = common.filter_map(|&number| self.groups.dirs.get(number as usize));
        dirs.any(|dir| !dir.visited)
    }
}
