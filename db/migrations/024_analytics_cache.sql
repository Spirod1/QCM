-- 024_analytics_cache.sql - Analytics caching and quick stats

-- Cache table for expensive analytics computations
CREATE TABLE IF NOT EXISTS analytics_cache (
    cache_key TEXT PRIMARY KEY,
    cache_data TEXT NOT NULL,  -- JSON
    computed_at_ms INTEGER NOT NULL,
    expires_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_analytics_expires ON analytics_cache(expires_at_ms);

-- View for quick question statistics
-- Note: Since we store answers in attempt_answers table (not attempt_responses),
-- we need to join with questions and compute correctness at query time
CREATE VIEW IF NOT EXISTS question_stats AS
SELECT 
    q.question_id,
    COUNT(DISTINCT aa.attempt_id) as total_responses,
    -- We can't compute correctness without implementing grading logic in SQL,
    -- so we'll calculate these in Rust
    0 as correct_count,
    0.0 as success_rate,
    AVG(CAST(
        json_extract(ae.meta_json, '$.time_spent_ms')
        AS REAL
    )) as avg_time_ms
FROM questions q
LEFT JOIN attempt_answers aa ON aa.attempt_id IN (
    SELECT a.attempt_id 
    FROM attempts a 
    WHERE a.exam_version_id = q.exam_version_id
)
LEFT JOIN attempt_events ae ON ae.attempt_id = aa.attempt_id 
    AND ae.type = 'question_submit'
    AND json_extract(ae.meta_json, '$.question_index') = aa.question_index
GROUP BY q.question_id;
