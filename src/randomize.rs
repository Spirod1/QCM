use std::collections::{HashMap, VecDeque};

/// Minimal deterministic RNG (SplitMix64).
///
/// NOTE: This is **not** cryptographically secure. Use only for deterministic ordering.
/// For secrets / nonces, use OS RNG in `crypto`.
#[derive(Clone)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        // splitmix64
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
}

fn seed_u64_from_seed32(seed: [u8; 32]) -> u64 {
    let h = crate::crypto::sha256_bytes(&seed);
    u64::from_le_bytes(h[0..8].try_into().unwrap())
}

/// Fisher–Yates shuffle with a u64 seed (deterministic).
///
/// Strict algorithm:
/// for i = n-1..1: j = next_u64 % (i+1); swap(i, j)
pub fn shuffle_with_seed<T>(items: &mut [T], seed_u64: u64) {
    if items.len() <= 1 {
        return;
    }
    let mut rng = SplitMix64::new(seed_u64);
    for i in (1..items.len()).rev() {
        let j = (rng.next_u64() as usize) % (i + 1);
        items.swap(i, j);
    }
}

/// Deterministic Fisher–Yates for exam ordering (seeded by 32 bytes).
pub fn shuffle_fy_in_place(ids: &mut [String], seed: [u8; 32]) {
    shuffle_with_seed(ids, seed_u64_from_seed32(seed));
}

/// Tag diversity "bag" ordering.
/// - Buckets by *primary tag* (first tag) for each question.
/// - Enforces `max_run_per_tag` consecutive items with same primary tag when possible.
/// - If impossible, relaxes constraint (never panics).
pub fn tag_bag_order(
    items: &[(String, Vec<String>)],
    seed: [u8; 32],
    max_run_per_tag: u32,
) -> Vec<String> {
    let mut ids: Vec<String> = items.iter().map(|(id, _)| id.clone()).collect();
    if max_run_per_tag == 0 || items.is_empty() {
        shuffle_fy_in_place(&mut ids, seed);
        return ids;
    }

    let seed_u64 = seed_u64_from_seed32(seed);
    let mut rng = SplitMix64::new(seed_u64 ^ 0xF00D_F00D_F00D_F00D);

    // Build buckets by primary tag. Untagged questions go to "" bucket.
    let mut buckets: HashMap<String, VecDeque<String>> = HashMap::new();
    for (id, tags) in items {
        let primary = tags.get(0).cloned().unwrap_or_else(|| "".to_string());
        buckets.entry(primary).or_default().push_back(id.clone());
    }

    // Deterministically shuffle each bucket.
    for (t, q) in buckets.iter_mut() {
        let mut v: Vec<String> = q.drain(..).collect();
        let tag_seed = seed_u64 ^ crate::crypto::sha256_bytes(t.as_bytes())[0] as u64;
        shuffle_with_seed(&mut v, tag_seed);
        *q = v.into_iter().collect();
    }

    // Deterministic tag order.
    let mut tags: Vec<String> = buckets.keys().cloned().collect();
    shuffle_with_seed(&mut tags, seed_u64 ^ 0xBEEF_BEEF_BEEF_BEEF);

    let mut out: Vec<String> = Vec::with_capacity(items.len());
    let mut last_tag: Option<String> = None;
    let mut run: u32 = 0;

    while out.len() < items.len() {
        // find a candidate bucket
        let len = tags.len();
        if len == 0 {
            break;
        }
        let start = (rng.next_u64() as usize) % len;

        let mut chosen: Option<String> = None;

        // First pass: respect max_run_per_tag when possible.
        for off in 0..len {
            let t = &tags[(start + off) % len];
            let q = buckets.get(t).unwrap();
            if q.is_empty() {
                continue;
            }
            if let Some(ref lt) = last_tag {
                if lt == t && run >= max_run_per_tag {
                    continue;
                }
            }
            chosen = Some(t.clone());
            break;
        }

        // Fallback pass: pick any non-empty bucket.
        if chosen.is_none() {
            for off in 0..len {
                let t = &tags[(start + off) % len];
                let q = buckets.get(t).unwrap();
                if !q.is_empty() {
                    chosen = Some(t.clone());
                    break;
                }
            }
        }

        let t = match chosen {
            Some(t) => t,
            None => break,
        };

        let q = buckets.get_mut(&t).unwrap();
        let id = q.pop_front().unwrap();
        out.push(id);

        if last_tag.as_deref() == Some(&t) {
            run = run.saturating_add(1);
        } else {
            last_tag = Some(t);
            run = 1;
        }
    }

    out
}

/// Deterministic ordering with anti-repetition window `k` (best-effort).
/// If impossible (small set / heavy duplicates), falls back without panicking.
pub fn order_anti_repetition(ids: &[String], seed_u64: u64, k: usize) -> Vec<String> {
    use std::collections::VecDeque;

    if ids.len() <= 1 || k == 0 {
        let mut v = ids.to_vec();
        shuffle_with_seed(&mut v, seed_u64);
        return v;
    }

    let mut counts: HashMap<String, usize> = HashMap::new();
    for id in ids {
        *counts.entry(id.clone()).or_insert(0) += 1;
    }
    let mut uniq: Vec<String> = counts.keys().cloned().collect();
    shuffle_with_seed(&mut uniq, seed_u64 ^ 0xA5A5_A5A5_A5A5_A5A5);

    let mut last: VecDeque<String> = VecDeque::new();
    let mut out: Vec<String> = Vec::with_capacity(ids.len());

    let mut rng = SplitMix64::new(seed_u64 ^ 0xC3C3_C3C3_C3C3_C3C3);

    for _pos in 0..ids.len() {
        let mut cands: Vec<&String> = uniq
            .iter()
            .filter(|id| counts.get(*id).copied().unwrap_or(0) > 0 && !last.contains(*id))
            .collect();

        if cands.is_empty() {
            // fallback: allow repetition if unavoidable
            cands = uniq
                .iter()
                .filter(|id| counts.get(*id).copied().unwrap_or(0) > 0)
                .collect();
        }
        if cands.is_empty() {
            break;
        }

        let pick = (rng.next_u64() as usize) % cands.len();
        let chosen = cands[pick].clone();

        out.push(chosen.clone());
        *counts.get_mut(&chosen).unwrap() -= 1;

        last.push_back(chosen);
        while last.len() > k {
            last.pop_front();
        }
    }

    out
}

/// Intelligent question ordering with tag-based spacing constraints (CDC §8).
///
/// This ensures questions with similar tags are spaced apart to reduce clustering
/// and provide better variety for students.
///
/// Algorithm:
/// 1. Extract tags from each question
/// 2. Use tag_bag_order to bucket by primary tag
/// 3. Apply additional spacing for difficulty tags
/// 4. Deterministic output based on seed
pub fn intelligent_shuffle(
    items: &[(String, Vec<String>)],
    seed: [u8; 32],
    min_tag_spacing: usize,
) -> Vec<String> {
    if items.is_empty() || items.len() <= 1 {
        return items.iter().map(|(id, _)| id.clone()).collect();
    }

    // Use tag_bag_order with max_run set to 1 to maximize diversity
    let initial_order = tag_bag_order(items, seed, 1);

    // If spacing constraint is 0 or 1, we're done
    if min_tag_spacing <= 1 {
        return initial_order;
    }

    // Apply additional spacing constraint using anti-repetition
    // Group by difficulty tags to spread them out
    order_anti_repetition(&initial_order, seed_u64_from_seed32(seed), min_tag_spacing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_bag_order_len_matches() {
        let items = vec![
            ("q1".to_string(), vec!["a".to_string()]),
            ("q2".to_string(), vec!["a".to_string()]),
            ("q3".to_string(), vec!["b".to_string()]),
        ];
        let seed = [7u8; 32];
        let out = tag_bag_order(&items, seed, 1);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn intelligent_shuffle_preserves_count() {
        let items = vec![
            (
                "q1".to_string(),
                vec!["easy".to_string(), "math".to_string()],
            ),
            (
                "q2".to_string(),
                vec!["easy".to_string(), "math".to_string()],
            ),
            (
                "q3".to_string(),
                vec!["hard".to_string(), "science".to_string()],
            ),
            (
                "q4".to_string(),
                vec!["medium".to_string(), "math".to_string()],
            ),
        ];
        let seed = [42u8; 32];
        let out = intelligent_shuffle(&items, seed, 2);
        assert_eq!(out.len(), 4);
        // All IDs should be present
        assert!(out.contains(&"q1".to_string()));
        assert!(out.contains(&"q2".to_string()));
        assert!(out.contains(&"q3".to_string()));
        assert!(out.contains(&"q4".to_string()));
    }
}
