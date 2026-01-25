use qcm_server::randomize::{order_anti_repetition, shuffle_with_seed};

#[test]
fn training_shuffle_deterministic_same_seed() {
    let mut a = vec!["q1".to_string(), "q2".to_string(), "q3".to_string(), "q4".to_string()];
    let mut b = a.clone();

    shuffle_with_seed(&mut a, 123);
    shuffle_with_seed(&mut b, 123);

    assert_eq!(a, b);
}

#[test]
fn training_shuffle_different_seed_diff_order() {
    let mut a = vec!["q1".to_string(), "q2".to_string(), "q3".to_string(), "q4".to_string(), "q5".to_string(), "q6".to_string()];
    let mut b = a.clone();

    shuffle_with_seed(&mut a, 123);
    shuffle_with_seed(&mut b, 456);

    assert_ne!(a, b);
}

#[test]
fn training_anti_repetition_respects_k_when_possible() {
    // 30 unique ids repeated twice => can separate repeats by at least 30 positions.
    let mut ids: Vec<String> = (0..30).map(|i| format!("q{}", i)).collect();
    let mut ids2 = ids.clone();
    ids.append(&mut ids2);

    let k = 10usize;
    let out = order_anti_repetition(&ids, 999, k);

    // For each position, same id must not appear in previous k.
    for i in 0..out.len() {
        let start = i.saturating_sub(k);
        for j in start..i {
            assert_ne!(out[i], out[j], "repeat within K at i={} j={}", i, j);
        }
    }
}
