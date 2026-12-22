//! Regression scenarios ported from the JHeaps 0.17 `RegressionTest` suite.
//!
//! Melding a heap with itself, or using a consumed donor, is not covered here:
//! `meld` takes its donor by value, so both are compile-time errors.

use std::collections::BTreeMap;

use rheaps::array::{BinaryArrayAddressableHeap, DaryArrayAddressableHeap};
use rheaps::dag::HollowHeap;
use rheaps::error::{DecreaseKeyError, InvalidHandle};
use rheaps::monotone::{RadixDecreaseKeyError, U32RadixAddressableHeap};
use rheaps::tree::*;
use rheaps::{AddressableHeap, DecreaseKeyHeap};

struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 16) % bound as u64) as usize
    }
}

/// Instantiates a generic check for every exact addressable heap.
macro_rules! for_each_exact_heap {
    ($check:ident) => {
        for_each_exact_heap!($check:
            leftist => LeftistHeap::new(),
            skew => SkewHeap::new(),
            pairing => PairingHeap::new(),
            pure_pairing => PurePairingHeap::new(),
            costless_meld_pairing => CostlessMeldPairingHeap::new(),
            rank_pairing => RankPairingHeap::new(),
            fibonacci => FibonacciHeap::new(),
            simple_fibonacci => SimpleFibonacciHeap::new(),
            strict_fibonacci => StrictFibonacciHeap::new(),
            hollow => HollowHeap::new(),
            reflected_pairing => ReflectedPairingHeap::new(),
            reflected_fibonacci => ReflectedFibonacciHeap::new(),
            binary_tree => BinaryTreeAddressableHeap::new(),
            dary_tree_2 => DaryTreeAddressableHeap::new(2).unwrap(),
            dary_tree_4 => DaryTreeAddressableHeap::new(4).unwrap(),
            dary_tree_8 => DaryTreeAddressableHeap::new(8).unwrap(),
            binary_array => BinaryArrayAddressableHeap::new(),
            dary_array => DaryArrayAddressableHeap::new(4).unwrap(),
        );
    };
    ($check:ident: $($name:ident => $heap:expr,)*) => {
        mod $check {
            use super::*;
            $(#[test] fn $name() { super::$check(|| $heap); })*
        }
    };
}

fn delete_keeps_minimum<H: AddressableHeap<usize, usize>>(make: impl Fn() -> H) {
    for seed in 1..=500 {
        let mut rng = Rng(seed);
        let mut heap = make();
        let mut live = Vec::new();
        for id in 0..100 {
            if live.is_empty() || rng.below(3) > 0 {
                let key = rng.below(1000);
                live.push((heap.insert(key, id), key, id));
            } else {
                let (handle, key, id) = live.swap_remove(rng.below(live.len()));
                assert_eq!(heap.delete(handle), Ok((key, id)));
            }
            assert_eq!(
                heap.peek().map(|(_, key, _)| *key),
                live.iter().map(|&(_, key, _)| key).min(),
                "seed {seed}",
            );
        }
    }
}
for_each_exact_heap!(delete_keeps_minimum);

fn decrease_key_on_deleted_handle_changes_nothing<H>(make: impl Fn() -> H)
where
    H: DecreaseKeyHeap<usize, usize>,
{
    let mut heap = make();
    heap.insert(1, 0);
    let handle = heap.insert(5, 1);
    heap.insert(7, 2);
    assert_eq!(heap.delete(handle), Ok((5, 1)));
    for key in [3, 0, 5, 9] {
        assert_eq!(
            heap.decrease_key(handle, key),
            Err(DecreaseKeyError::InvalidHandle(InvalidHandle::Stale)),
        );
    }
    assert_eq!(heap.pop(), Some((1, 0)));
    assert_eq!(heap.pop(), Some((7, 2)));
    assert_eq!(heap.pop(), None);
}
for_each_exact_heap!(decrease_key_on_deleted_handle_changes_nothing);

#[test]
fn radix_decrease_key_on_deleted_handle_changes_nothing() {
    let mut heap = U32RadixAddressableHeap::new(0, 10).unwrap();
    heap.try_insert(1, 0).unwrap();
    let handle = heap.try_insert(5, 1).unwrap();
    heap.try_insert(7, 2).unwrap();
    assert_eq!(heap.delete(handle), Ok((5, 1)));
    assert_eq!(
        heap.decrease_key(handle, 3),
        Err(RadixDecreaseKeyError::InvalidHandle(InvalidHandle::Stale)),
    );
    assert_eq!(heap.pop(), Some((1, 0)));
    assert_eq!(heap.pop(), Some((7, 2)));
    assert_eq!(heap.pop(), None);
}

#[test]
fn soft_heap_delete_small() {
    let mut heap = BinaryTreeSoftAddressableHeap::new(0.01).unwrap();
    let a = heap.push(80);
    let b = heap.push(46);
    heap.push(60);
    heap.delete(a).unwrap();
    heap.delete(b).unwrap();
    assert_eq!(heap.pop(), Some(60));
    assert!(heap.is_empty());
}

#[test]
fn soft_heap_random_delete_loses_nothing() {
    for error_rate in [0.01, 0.5, 0.99] {
        for seed in 1..=100 {
            let mut rng = Rng(seed);
            let mut heap = BinaryTreeSoftAddressableHeap::new(error_rate).unwrap();
            let mut live = BTreeMap::new();
            let mut next_id = 0;
            for _ in 0..1500 {
                match rng.below(20) {
                    0..11 => {
                        let key = rng.below(1000);
                        live.insert(next_id, (heap.insert(key, next_id), key));
                        next_id += 1;
                    }
                    11..15 => {
                        let popped = heap.pop_entry();
                        assert_eq!(popped.is_none(), live.is_empty());
                        if let Some((key, id)) = popped {
                            assert_eq!(live.remove(&id).map(|entry| entry.1), Some(key));
                        }
                    }
                    15..19 if next_id > 0 => {
                        let id = rng.below(next_id);
                        if let Some((handle, key)) = live.remove(&id) {
                            assert_eq!(heap.delete(handle), Ok((key, id)));
                            assert_eq!(heap.delete(handle), Err(InvalidHandle::Stale));
                        }
                    }
                    15..19 => {}
                    _ => {
                        let mut donor = BinaryTreeSoftAddressableHeap::new(error_rate).unwrap();
                        for _ in 0..30 {
                            let key = rng.below(1000);
                            live.insert(next_id, (donor.insert(key, next_id), key));
                            next_id += 1;
                        }
                        heap.meld(donor).unwrap();
                    }
                }
                assert_eq!(heap.len(), live.len());
            }
            while let Some((key, id)) = heap.pop_entry() {
                assert_eq!(live.remove(&id).map(|entry| entry.1), Some(key));
            }
            assert!(live.is_empty());
        }
    }
}

/// Alternating a new minimum with a new maximum leaves every minimum on the
/// right spine, so the next insertion walks a path of linear length.
#[test]
fn skew_heap_handles_linear_right_spine() {
    const N: usize = 100_000;
    let mut heap = SkewHeap::new();
    for i in 0..N {
        heap.push(N - i);
        heap.push(N + 1 + i);
    }
    heap.push(2 * N + 1);
    for expected in 1..=2 * N + 1 {
        assert_eq!(heap.pop(), Some(expected));
    }
    assert!(heap.is_empty());
}

#[cfg(feature = "serde")]
mod serde_round_trips {
    use super::*;
    use serde::{Serialize, de::DeserializeOwned};

    const LARGE: usize = 100_000;

    fn round_trip<T: Serialize + DeserializeOwned>(heap: &T) -> T {
        serde_json::from_slice(&serde_json::to_vec(heap).unwrap()).unwrap()
    }

    /// Large, degenerate shapes must not make serialization recurse.
    fn large_heaps_round_trip<H>(make: impl Fn() -> H)
    where
        H: AddressableHeap<usize, usize> + Serialize + DeserializeOwned,
    {
        for descending in [false, true] {
            let mut heap = make();
            for i in 0..LARGE {
                let key = if descending { LARGE - 1 - i } else { i };
                heap.insert(key, key);
            }
            let mut copy = round_trip(&heap);
            assert_eq!(copy.len(), LARGE);
            for key in 0..LARGE {
                assert_eq!(copy.pop(), Some((key, key)));
            }
            assert!(copy.is_empty());
        }
    }
    for_each_exact_heap!(large_heaps_round_trip);

    fn restructured_heaps_round_trip<H>(make: impl Fn() -> H)
    where
        H: DecreaseKeyHeap<usize, usize> + Serialize + DeserializeOwned,
    {
        let mut rng = Rng(17);
        let mut heap = make();
        let mut handles = BTreeMap::new();
        for id in 0..2000 {
            handles.insert(id, heap.insert(1000 + rng.below(1000), id));
        }
        for _ in 0..100 {
            let (_, id) = heap.pop().unwrap();
            handles.remove(&id);
        }
        let handles = handles.into_values().collect::<Vec<_>>();
        for _ in 0..200 {
            let handle = handles[rng.below(handles.len())];
            let key = heap.key(handle).unwrap() - 100;
            heap.decrease_key(handle, key).unwrap();
        }
        let mut copy = round_trip(&heap);
        assert_eq!(copy.len(), heap.len());
        while let Some((key, _)) = heap.pop() {
            assert_eq!(copy.pop().map(|entry| entry.0), Some(key));
        }
        assert!(copy.is_empty());
    }
    for_each_exact_heap!(restructured_heaps_round_trip);

    #[test]
    fn large_radix_heap_round_trips() {
        let mut heap = U32RadixAddressableHeap::new(0, LARGE as u32).unwrap();
        for key in (0..LARGE as u32).rev() {
            heap.try_insert(key, key).unwrap();
        }
        let mut copy = round_trip(&heap);
        for key in 0..LARGE as u32 {
            assert_eq!(copy.pop(), Some((key, key)));
        }
        assert!(copy.is_empty());
    }

    #[test]
    fn large_soft_heaps_round_trip() {
        let mut soft = BinaryTreeSoftHeap::new(0.99).unwrap();
        let mut addressable = BinaryTreeSoftAddressableHeap::new(0.99).unwrap();
        for i in 0..LARGE {
            soft.push(LARGE - 1 - i);
            addressable.insert(LARGE - 1 - i, i);
        }
        let mut soft = round_trip(&soft);
        let mut addressable = round_trip(&addressable);
        let mut keys = std::iter::from_fn(|| soft.pop()).collect::<Vec<_>>();
        let mut entries = std::iter::from_fn(|| addressable.pop_entry()).collect::<Vec<_>>();
        keys.sort_unstable();
        entries.sort_unstable();
        assert!(keys.into_iter().eq(0..LARGE));
        assert!(
            entries
                .into_iter()
                .eq((0..LARGE).map(|key| (key, LARGE - 1 - key)))
        );
    }
}
