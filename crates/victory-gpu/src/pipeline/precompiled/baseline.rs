//! What the first description of a run holds where the layer does not understand it.
//!
//! A description has words, and bits of words, whose meaning is not known. A state the
//! layer does not decode (a depth bias, alpha to coverage, a fill mode) is in one of
//! them. So every description must hold there what the first one of the run held, or it
//! is refused by the place that differs: a pipeline is never made from a description
//! that says something more than the ones understood.
//!
//! The values themselves are the title's. None of them is in this source: they are
//! learned while the title runs, and gone when it ends.
//!
//! shortcut: the first description is taken on trust. If it says something the layer
//! does not decode, those that say it too are made without it and every other one is
//! refused. The first of a run was a plain blit in the runs probed; the log names what
//! was learned by a short hash, so that two runs can be told to have learned the same.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

/// The words of one place, as the first description to get there had them.
pub(crate) struct Learned(OnceLock<Vec<u32>>);

impl Learned {
    pub(crate) const fn new() -> Learned {
        Learned(OnceLock::new())
    }

    /// Which of `now` is not what the first description had there: the number of the
    /// first word that differs. Words given before any were learned are the first
    /// description's, and learned.
    pub(crate) fn differs(&self, now: &[u32]) -> Option<usize> {
        let first = self.0.get_or_init(|| now.to_vec());
        if first.len() != now.len() {
            return Some(first.len().min(now.len()));
        }
        first.iter().zip(now).position(|(a, b)| a != b)
    }

    fn words(&self) -> Option<&[u32]> {
        self.0.get().map(Vec::as_slice)
    }
}

/// The words of one place by a key: each key's as the first description with that key
/// had them.
pub(crate) struct Keyed(Mutex<BTreeMap<Vec<u8>, Learned>>);

impl Keyed {
    pub(crate) const fn new() -> Keyed {
        Keyed(Mutex::new(BTreeMap::new()))
    }

    /// As [`Learned::differs`], against the first description with `key`.
    pub(crate) fn differs(&self, key: &[u8], now: &[u32]) -> Option<usize> {
        let mut keys = self.0.lock().unwrap_or_else(|e| e.into_inner());
        keys.entry(key.to_vec())
            .or_insert_with(Learned::new)
            .differs(now)
    }

    /// Each key learned, in order, with its words.
    fn learned(&self) -> Vec<(Vec<u8>, Vec<u32>)> {
        let keys = self.0.lock().unwrap_or_else(|e| e.into_inner());
        keys.iter()
            .filter_map(|(k, l)| Some((k.clone(), l.words()?.to_vec())))
            .collect()
    }
}

/// Everything learned of a run's first descriptions.
pub(crate) struct Baseline {
    /// The register block's bits that are not understood, by whether the description
    /// has a pixel stage (several words differ with it).
    pub(crate) registers: [Learned; 2],
    /// The pipeline metadata's, likewise.
    pub(crate) pipeline: [Learned; 2],
    /// The header of a program's metadata, by stage: vertex, pixel.
    pub(crate) programs: [Learned; 2],
    /// The tail of a register block with a pixel stage, by the render targets (their
    /// count and formats): it was seen to follow them (`super::state`).
    pub(crate) tails: Keyed,
}

impl Baseline {
    pub(crate) const fn new() -> Baseline {
        Baseline {
            registers: [Learned::new(), Learned::new()],
            pipeline: [Learned::new(), Learned::new()],
            programs: [Learned::new(), Learned::new()],
            tails: Keyed::new(),
        }
    }

    fn parts(&self) -> impl Iterator<Item = &Learned> {
        self.registers
            .iter()
            .chain(&self.pipeline)
            .chain(&self.programs)
    }

    /// How many of its parts have been learned (a key of the tails is a part).
    pub(crate) fn learned(&self) -> usize {
        self.parts().filter(|p| p.words().is_some()).count() + self.tails.learned().len()
    }

    /// Everything learned so far as words, each part after its number and length, then
    /// each key of the tails after its bytes: what a hash of the baseline is taken over.
    pub(crate) fn words(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut n = 0;
        for part in self.parts() {
            if let Some(words) = part.words() {
                out.extend([n, words.len() as u32]);
                out.extend(words);
            }
            n += 1;
        }
        for (key, words) in self.tails.learned() {
            out.extend([n, key.len() as u32]);
            out.extend(key.iter().map(|&b| u32::from(b)));
            out.push(words.len() as u32);
            out.extend(words);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_words_are_learned_and_the_rest_held_to_them() {
        let first = Learned::new();
        assert_eq!(first.differs(&[7, 0, 9]), None);
        assert_eq!(first.differs(&[7, 0, 9]), None);
        assert_eq!(first.differs(&[7, 1, 8]), Some(1));
        assert_eq!(first.differs(&[7, 0, 8]), Some(2));
        // What differed was not learned in its place.
        assert_eq!(first.differs(&[7, 0, 9]), None);
        // Another count of words: the first past the shorter.
        assert_eq!(first.differs(&[7, 0]), Some(2));
        assert_eq!(first.differs(&[7, 0, 9, 4]), Some(3));
    }

    #[test]
    fn a_baseline_tells_what_it_has_learned() {
        let b = Baseline::new();
        assert_eq!((b.learned(), b.words()), (0, vec![]));
        assert_eq!(b.registers[1].differs(&[5, 6]), None);
        assert_eq!(b.programs[0].differs(&[3]), None);
        assert_eq!(b.learned(), 2);
        // The parts in their order: the register block with a pixel stage is part 1,
        // the vertex program's header part 4.
        assert_eq!(b.words(), [1, 2, 5, 6, 4, 1, 3]);
        // Each part is held to its own.
        assert_eq!(b.registers[0].differs(&[9, 9]), None);
        assert_eq!(b.registers[1].differs(&[9, 9]), Some(0));
        // A key of the tails is a part, after the others.
        assert_eq!(b.tails.differs(&[2, 7], &[8]), None);
        assert_eq!(b.learned(), 4);
        assert_eq!(b.words()[11..], [6, 2, 2, 7, 1, 8]);
    }

    #[test]
    fn keyed_words_are_held_to_the_first_with_the_key() {
        let k = Keyed::new();
        assert_eq!(k.differs(b"a", &[1, 2]), None);
        assert_eq!(k.differs(b"b", &[3, 4]), None);
        assert_eq!(k.differs(b"a", &[1, 2]), None);
        assert_eq!(k.differs(b"a", &[3, 4]), Some(0));
        assert_eq!(k.differs(b"b", &[3, 5]), Some(1));
        assert_eq!(
            k.learned(),
            [(b"a".to_vec(), vec![1, 2]), (b"b".to_vec(), vec![3, 4])]
        );
    }
}
