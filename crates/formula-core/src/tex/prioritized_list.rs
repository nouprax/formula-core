//! MathJax's `util/PrioritizedList.ts` and `util/FunctionList.ts`.

/// The priority items get unless they are given one.
pub const DEFAULT_PRIORITY: i32 = 5;

/// `PrioritizedList`: items in order of priority, lowest first; items of
/// equal priority in the order they were added.
#[derive(Clone)]
pub struct PrioritizedList<T> {
    items: Vec<(T, i32)>,
}

impl<T> Default for PrioritizedList<T> {
    fn default() -> Self {
        PrioritizedList { items: Vec::new() }
    }
}

impl<T> PrioritizedList<T> {
    pub fn add(&mut self, item: T, priority: i32) {
        let at = self
            .items
            .iter()
            .rposition(|(_, p)| priority >= *p)
            .map_or(0, |i| i + 1);
        self.items.insert(at, (item, priority));
    }

    /// Removes the last item `same` says is `item`.
    pub fn remove_by(&mut self, same: impl Fn(&T) -> bool) {
        if let Some(i) = self.items.iter().rposition(|(t, _)| same(t)) {
            self.items.remove(i);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter().map(|(t, _)| t)
    }

    pub fn iter_with_priority(&self) -> impl Iterator<Item = (&T, i32)> {
        self.items.iter().map(|(t, p)| (t, *p))
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        self.items.get(i).map(|(t, _)| t)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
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
        assert_eq!(list.iter().copied().collect::<Vec<_>>(), ["b", "e", "a", "c", "d"]);
    }
}
