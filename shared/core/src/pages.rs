//! Vetor guardado em blocos, que cresce sem copiar o que já tem.

use std::ops::{Index, IndexMut};

#[cfg(test)]
mod tests;

const SHIFT: u32 = 16;
/// Itens em cada bloco.
const PAGE: usize = 1 << SHIFT;

/// Lista em blocos de tamanho fixo.
///
/// Um vetor comum copia tudo para um espaço maior quando enche, e nesse
/// momento os dois existem. Aqui, só o primeiro bloco cresce assim, para que
/// uma lista pequena não reserve um bloco inteiro.
#[derive(Clone, Debug)]
pub(crate) struct Pages<T> {
    pages: Vec<Vec<T>>,
    len: usize,
}

impl<T> Default for Pages<T> {
    fn default() -> Self {
        Self {
            pages: Vec::new(),
            len: 0,
        }
    }
}

impl<T: Copy> Pages<T> {
    pub(crate) const fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn get(&self, index: usize) -> Option<&T> {
        self.pages.get(index >> SHIFT)?.get(index % PAGE)
    }

    pub(crate) fn push(&mut self, value: T) {
        if self.len.is_multiple_of(PAGE) {
            let room = if self.pages.is_empty() { 0 } else { PAGE };
            self.pages.push(Vec::with_capacity(room));
        }
        self.pages[self.len >> SHIFT].push(value);
        self.len += 1;
    }

    /// Completa com cópias de `value` até ter `len` itens. Nunca diminui.
    pub(crate) fn grow(&mut self, len: usize, value: T) {
        while self.len < len {
            self.push(value);
        }
    }

    #[cfg(test)]
    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.pages.iter().flatten()
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.pages.iter_mut().flatten()
    }

    /// Devolve o espaço reservado e não usado.
    pub(crate) fn shrink(&mut self) {
        if let Some(last) = self.pages.last_mut() {
            last.shrink_to_fit();
        }
    }

    pub(crate) fn memory(&self) -> usize {
        self.pages.capacity() * size_of::<Vec<T>>()
            + self.pages.iter().map(Vec::capacity).sum::<usize>() * size_of::<T>()
    }
}

impl<T> Index<usize> for Pages<T> {
    type Output = T;

    fn index(&self, index: usize) -> &T {
        &self.pages[index >> SHIFT][index % PAGE]
    }
}

impl<T> IndexMut<usize> for Pages<T> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        &mut self.pages[index >> SHIFT][index % PAGE]
    }
}
