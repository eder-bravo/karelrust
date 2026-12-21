//! Reversible suffix shared by classroom and source execution. The byte
//! budget covers retained deque capacities and owned payloads, excluding
//! allocator bookkeeping, the current VM state and compilation artifacts.
use std::{collections::VecDeque, mem::size_of};

pub const DEFAULT_HISTORY_BYTES: usize = 8 * 1024 * 1024;

pub(crate) trait Record {
    fn saved(&self) -> usize;
    fn payload(&self) -> usize {
        0
    }
}

#[derive(Debug, Clone)]
pub(crate) struct History<E, V> {
    pub entries: VecDeque<E>,
    pub values: VecDeque<V>,
    extra: usize,
    limit: usize,
}

impl<E, V> Default for History<E, V> {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            values: VecDeque::new(),
            extra: 0,
            limit: DEFAULT_HISTORY_BYTES,
        }
    }
}

impl<E: Record, V: Copy> History<E, V> {
    pub fn bytes(&self) -> usize {
        self.entries.capacity() * size_of::<E>()
            + self.values.capacity() * size_of::<V>()
            + self.extra
    }
    pub fn limit(&self) -> usize {
        self.limit
    }
    pub fn clear(&mut self) {
        self.entries = VecDeque::new();
        self.values = VecDeque::new();
        self.extra = 0;
    }
    #[inline]
    fn evict(&mut self) {
        let old = self.entries.pop_front().expect("history is nonempty");
        self.extra -= old.payload();
        let saved = old.saved();
        if saved != 0 {
            self.values.drain(..saved);
        }
    }
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        if self.bytes() > limit {
            while self.entries.len() * size_of::<E>()
                + self.values.len() * size_of::<V>()
                + self.extra
                > limit
            {
                self.evict();
            }
            self.entries.shrink_to_fit();
            self.values.shrink_to_fit();
        }
    }
    // Grow geometrically, but never reserve past the shared cap. Only
    // compact unused capacity when the other queue actually needs it.
    #[cold]
    #[inline(never)]
    fn room(&mut self, entries: usize, values: usize, extra: usize) -> bool {
        let required = entries * size_of::<E>() + values * size_of::<V>() + extra;
        if required > self.limit {
            self.clear();
            return false;
        }
        let available = self.limit - required;
        while self.entries.len() * size_of::<E>() + self.values.len() * size_of::<V>() + self.extra
            > available
        {
            self.evict();
        }
        if entries == 0 && self.entries.is_empty() {
            return false;
        }
        let ne = self.entries.len() + entries;
        let nv = self.values.len() + values;
        let bytes = self.limit - self.extra - extra;
        if ne.max(self.entries.capacity()) * size_of::<E>()
            + nv.max(self.values.capacity()) * size_of::<V>()
            > bytes
        {
            if self.entries.capacity() > ne {
                self.entries.shrink_to_fit();
            }
            if self.values.capacity() > nv {
                self.values.shrink_to_fit();
            }
        }
        if ne > self.entries.capacity() {
            let max = (bytes - self.values.capacity() * size_of::<V>()) / size_of::<E>();
            let goal = ne.max(4).max(4 * self.entries.capacity()).min(max);
            self.entries.reserve_exact(goal - self.entries.len());
        }
        if nv > self.values.capacity() {
            let max = (bytes - self.entries.capacity() * size_of::<E>()) / size_of::<V>();
            let goal = nv.max(4).max(2 * self.values.capacity()).min(max);
            self.values.reserve_exact(goal - self.values.len());
        }
        true
    }
    #[inline(always)]
    pub fn push(&mut self, entry: E, steps: usize) {
        if steps == 0 {
            return;
        }
        if self.entries.len() == steps {
            self.evict()
        }
        let payload = entry.payload();
        if (self.entries.len() < self.entries.capacity()
            && (payload == 0 || payload <= self.limit - self.bytes()))
            || self.room(1, 0, payload)
        {
            self.extra += payload;
            self.entries.push_back(entry);
        }
    }
    #[inline]
    pub fn save(&mut self, slice: &[V]) -> bool {
        if slice.len() > self.values.capacity() - self.values.len() && !self.room(0, slice.len(), 0)
        {
            return false;
        }
        // The common case is one overwritten loop counter.
        if let [value] = slice {
            self.values.push_back(*value);
        } else {
            self.values.extend(slice.iter().rev().copied());
        }
        true
    }
    #[inline]
    pub fn pop(&mut self) -> Option<E> {
        let e = self.entries.pop_back()?;
        self.extra -= e.payload();
        Some(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Entry {
        seq: usize,
        saved: usize,
        payload: usize,
    }
    impl Record for Entry {
        fn saved(&self) -> usize {
            self.saved
        }
        fn payload(&self) -> usize {
            self.payload
        }
    }

    #[test]
    fn fixed_records_have_no_external_payload() {
        struct Fixed(u64);
        impl Record for Fixed {
            fn saved(&self) -> usize {
                0
            }
        }
        let mut h = History::<Fixed, u8>::default();
        h.set_limit(16);
        for n in 0..3 {
            h.push(Fixed(n), 5);
        }
        assert_eq!(h.bytes(), 16);
        assert_eq!(h.pop().unwrap().0, 2);
        assert_eq!(h.pop().unwrap().0, 1);
        assert!(h.pop().is_none());
    }

    #[test]
    fn byte_limit_accepts_an_exact_record_and_an_exact_value_suffix() {
        let entry = Entry {
            seq: 0,
            saved: 0,
            payload: 11,
        };
        let record_bytes = size_of::<Entry>() + entry.payload;
        let mut history = History::<Entry, u32>::default();
        history.set_limit(record_bytes);
        history.push(entry, 8);
        assert_eq!(history.bytes(), record_bytes);
        assert_eq!(history.pop(), Some(entry));

        let values = [10, 20, 30];
        let mut history = History::<Entry, u32>::default();
        history.set_limit(record_bytes + size_of_val(&values));
        history.push(entry, 8);
        assert!(history.save(&values));
        history.entries.back_mut().unwrap().saved = values.len();
        assert_eq!(history.bytes(), history.limit());
        assert_eq!(history.pop().unwrap().seq, 0);
        for value in values {
            assert_eq!(history.values.pop_back(), Some(value));
        }
    }

    #[test]
    fn capacities_and_payloads_match_independent_suffix_model() {
        let unit = size_of::<Entry>();
        for limit in [
            0,
            unit - 1,
            unit,
            unit + 4,
            unit * 2,
            unit * 4 + 12,
            500,
            2048,
        ] {
            let mut history = History::<Entry, u32>::default();
            history.set_limit(limit);
            let mut model = VecDeque::<Entry>::new();
            for seq in 0..80 {
                let entry = Entry {
                    seq,
                    saved: seq % 5,
                    payload: seq % 7,
                };
                history.push(Entry { saved: 0, ..entry }, 12);
                if !history.entries.is_empty() && history.save(&[seq as u32; 4][..entry.saved]) {
                    history.entries.back_mut().unwrap().saved = entry.saved;
                }
                model.push_back(entry);
                while model.len() > 12
                    || model
                        .iter()
                        .map(|e| unit + 4 * e.saved + e.payload)
                        .sum::<usize>()
                        > limit
                {
                    model.pop_front();
                }
                assert_eq!(history.entries, model, "limit {limit} step {seq}");
                assert_eq!(
                    history.values.iter().copied().collect::<Vec<_>>(),
                    model
                        .iter()
                        .flat_map(|e| std::iter::repeat_n(e.seq as u32, e.saved))
                        .collect::<Vec<_>>()
                );
                let payload = model.iter().map(|e| e.payload).sum::<usize>();
                assert_eq!(
                    history.bytes(),
                    history.entries.capacity() * unit + history.values.capacity() * 4 + payload
                );
                assert!(history.bytes() <= limit);
            }
            while let Some(e) = model.pop_back() {
                let before = history.bytes();
                assert_eq!(history.pop(), Some(e));
                assert_eq!(history.bytes(), before - e.payload);
                for _ in 0..e.saved {
                    assert_eq!(history.values.pop_back(), Some(e.seq as u32));
                }
            }
        }
    }
}
