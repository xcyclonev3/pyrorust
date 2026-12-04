//! Port of pyrofork tests/test_cache.py: the cache of messages.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::cache::Cache;

fn keys(cache: &Cache<i32, i32>) -> Vec<i32> {
    cache.keys().copied().collect()
}

#[test]
fn the_cache_drops_the_oldest_half_when_full() {
    let mut cache = Cache::new(10);
    for i in 0..11 {
        cache.insert(i, i);
    }
    assert_eq!(keys(&cache), [6, 7, 8, 9, 10]);
}

#[test]
fn setting_a_value_again_makes_it_the_newest() {
    let mut cache = Cache::new(10);
    for i in 0..11 {
        cache.insert(i, i);
    }
    cache.insert(6, 60);
    assert_eq!(keys(&cache), [7, 8, 9, 10, 6]);
    assert_eq!(cache.get(&6), Some(&60));
}

#[test]
fn the_cache_keeps_working_after_many_rounds() {
    let mut cache = Cache::new(100);
    for i in 0..1000 {
        cache.insert(i, i);
        assert!(cache.len() <= 100);
    }
    assert_eq!(keys(&cache).last(), Some(&999));
    assert_eq!(cache.get(&0), None);
    assert_eq!(cache.get(&999), Some(&999));
}

#[test]
fn a_cache_without_capacity_keeps_nothing() {
    let mut cache = Cache::new(0);
    cache.insert(1, 1);
    assert_eq!(cache.len(), 0);
}
