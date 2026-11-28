//! MathJax's `util/PrioritizedList.ts` and `util/FunctionList.ts`.

/// The priority items get unless they are given one.
pub(crate) const DEFAULT_PRIORITY: i32 = 5;

/// `PrioritizedList`: items in order of priority, lowest first; items of
/// equal priority in the order they were added.
#[derive(Clone)]
pub(crate) struct PrioritizedList<T> {
    items: Vec<(T, i32)>,
}

impl<T> Default for PrioritizedList<T> {
    fn default() -> Self {
        PrioritizedList { items: Vec::new() }
    }
}

impl<T> PrioritizedList<T> {
    pub(crate) fn add(&mut self, item: T, priority: i32) {
        let at = self
            .items
            .iter()
            .rposition(|(_, p)| priority >= *p)
            .map_or(0, |i| i + 1);
        self.items.insert(at, (item, priority));
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter().map(|(t, _)| t)
    }

    pub(crate) fn iter_with_priority(&self) -> impl Iterator<Item = (&T, i32)> {
        self.items.iter().map(|(t, p)| (t, *p))
    }

    pub(crate) fn get(&self, i: usize) -> Option<&T> {
        self.items.get(i).map(|(t, _)| t)
    }

    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    /// `remove(item)`: takes out the items `is` says are it.
    pub(crate) fn remove(&mut self, is: impl Fn(&T) -> bool) {
        self.items.retain(|(t, _)| !is(t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lower_priorities_come_first_and_ties_keep_their_order() {
        let mut list = PrioritizedList::default();
        list.add("a", 5);
        list.add("b", 3);
        list.add("c", 5);
        list.add("d", 10);
        list.add("e", 3);
        assert_eq!(
            list.iter().copied().collect::<Vec<_>>(),
            ["b", "e", "a", "c", "d"]
        );
    }
}
