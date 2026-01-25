# Analytics Module Documentation

## Overview

The Analytics module provides comprehensive statistical analysis and visualization for exam performance, question difficulty, and student behavior.

## Features

### 1. Exam Analytics

Provides overall statistics for exam versions:

- **Participation Metrics**
  - Total attempts (all states)
  - Completed attempts (sealed/auto-sealed)
  - Completion rate
  
- **Score Statistics**
  - Average score
  - Median score
  - Standard deviation
  - Min/Max scores
  - Score distribution histogram (5 buckets: 0-20%, 20-40%, 40-60%, 60-80%, 80-100%)
  
- **Performance Metrics**
  - Average exam duration
  - Violation statistics

### 2. Question Analytics

Detailed analysis for individual questions:

- **Response Statistics**
  - Total attempts
  - Correct count
  - Incorrect count
  - Skip count
  - Success rate (0.0 - 1.0)
  
- **Difficulty Metrics**
  - Difficulty score (1.0 - success_rate)
  - Discrimination index (correlation with total score)
  
- **Time Analysis**
  - Average response time
  - Median response time
  - 95th percentile (P95)
  - 99th percentile (P99)
  
- **Choice Distribution**
  - Number of times each choice was selected

### 3. Violation Statistics

Tracks integrity violations:

- Total violations across all attempts
- Average violations per attempt
- Breakdown by type:
  - Focus loss count
  - Fullscreen exit count
  - Copy/paste attempts
  - Multi-tab detection

### 4. Question Heatmap

Visual representation of question difficulty:

- Color-coded grid (green = easy, red = hard)
- Success rate per question
- Average time per question
- Click to view detailed analytics

### 5. Dashboard

Global overview:

- Total number of exams
- Total attempts across all exams
- Total students in system
- Recent exams with quick analytics access

## API Endpoints

All endpoints require admin authentication and CSRF token.

### Get Question Analytics

```
GET /admin/analytics/question/:question_id
```

**Response:**
```json
{
  "question_id": "q_...",
  "total_attempts": 150,
  "correct_count": 120,
  "incorrect_count": 25,
  "skip_count": 5,
  "success_rate": 0.80,
  "difficulty_score": 0.20,
  "discrimination_index": 0.35,
  "choice_distribution": {
    "c_abc123": 120,
    "c_def456": 25,
    "c_ghi789": 5
  },
  "avg_response_time_ms": 45000,
  "median_response_time_ms": 42000,
  "p95_response_time_ms": 65000,
  "p99_response_time_ms": 80000
}
```

### Get Exam Analytics

```
GET /admin/analytics/exam/:exam_version_id
```

**Response:**
```json
{
  "exam_version_id": "ev_...",
  "total_attempts": 200,
  "completed_attempts": 180,
  "sealed_attempts": 180,
  "avg_score": 75.5,
  "median_score": 78.0,
  "std_deviation": 12.3,
  "min_score": 40.0,
  "max_score": 100.0,
  "score_distribution": [
    {"min_score": 0.0, "max_score": 20.0, "count": 2},
    {"min_score": 20.0, "max_score": 40.0, "count": 8},
    {"min_score": 40.0, "max_score": 60.0, "count": 30},
    {"min_score": 60.0, "max_score": 80.0, "count": 70},
    {"min_score": 80.0, "max_score": 100.0, "count": 70}
  ],
  "avg_duration_ms": 2700000,
  "completion_rate": 0.90,
  "violation_stats": {
    "total_violations": 45,
    "focus_loss_count": 20,
    "fullscreen_exit_count": 15,
    "copy_paste_count": 5,
    "multi_tab_count": 5,
    "avg_violations_per_attempt": 0.25
  }
}
```

### Get Run Analytics

```
GET /admin/analytics/run/:run_id
```

Returns same structure as exam analytics, but filtered for specific exam run.

### Get Heatmap

```
GET /admin/analytics/exam/:exam_version_id/heatmap
```

**Response:**
```json
{
  "exam_version_id": "ev_...",
  "questions": [
    {
      "question_id": "q_...",
      "position": 0,
      "success_rate": 0.85,
      "avg_time_ms": 45000,
      "color": "#2aff00"
    }
  ]
}
```

### Get Time Analysis

```
GET /admin/analytics/exam/:exam_version_id/time-analysis
```

**Response:**
```json
[
  {
    "question_id": "q_...",
    "time_spent_distribution": [
      {"min_time_ms": 0, "max_time_ms": 30000, "count": 50},
      {"min_time_ms": 30000, "max_time_ms": 60000, "count": 80},
      {"min_time_ms": 60000, "max_time_ms": 120000, "count": 20},
      {"min_time_ms": 120000, "max_time_ms": 9223372036854775807, "count": 0}
    ],
    "correlation_with_correctness": 0.3
  }
]
```

### Get Score Distribution

```
GET /admin/analytics/exam/:exam_version_id/score-distribution
```

Returns just the score distribution array (same as in exam analytics).

### Export Analytics

```
GET /admin/analytics/exam/:exam_version_id/export?format=csv
```

Downloads CSV file with exam analytics data.

### Get Dashboard

```
GET /admin/analytics/dashboard
```

**Response:**
```json
{
  "total_exams": 15,
  "total_attempts": 2500,
  "total_students": 500,
  "recent_exams": [
    {
      "exam_version_id": "ev_...",
      "title": "Midterm Exam",
      "state": "CLOSED",
      "total_attempts": 180,
      "avg_score": 75.5
    }
  ]
}
```

## Metrics Interpretation

### Success Rate

```
success_rate = correct_count / total_attempts
```

- Close to 1.0: Easy question (most students answered correctly)
- Close to 0.0: Hard question (most students answered incorrectly)

### Difficulty Score

```
difficulty_score = 1.0 - success_rate
```

- 0.0: Very easy
- 0.5: Medium difficulty
- 1.0: Very difficult

### Discrimination Index

Measures how well a question differentiates between high and low performers:

```
discrimination_index = success_rate_top_quartile - success_rate_bottom_quartile
```

**Interpretation:**
- **> 0.3**: Excellent discrimination
- **0.2 - 0.3**: Good discrimination
- **0.1 - 0.2**: Fair discrimination
- **< 0.1**: Poor discrimination (question may need revision)
- **Negative**: Question may be flawed (low performers do better than high performers)

**What it tells you:**
- High discrimination: Question effectively separates strong from weak students
- Low discrimination: Question doesn't differentiate well (too easy, too hard, or ambiguous)
- Negative discrimination: Question may be confusing or have wrong answer key

### Percentiles (P95, P99)

- **P95**: 95% of students completed the question faster than this time
- **P99**: 99% of students completed the question faster than this time

High percentile times may indicate:
- Question is difficult
- Question has excessive reading
- Some students are stuck or confused

## Frontend Integration

Include the analytics JavaScript file in your admin panel:

```html
<script src="/static/js/admin-analytics.js"></script>
```

### Required HTML Structure

```html
<!-- Dashboard view -->
<div id="analytics-dashboard"></div>

<!-- Exam analytics view -->
<div id="exam-analytics"></div>

<!-- Question modal (created dynamically) -->
<!-- Analytics.loadQuestionDetails() will create this -->
```

### Programmatic Usage

```javascript
// Load dashboard
Analytics.loadDashboard();

// Load exam analytics
Analytics.loadExamAnalytics('exam_version_id_here');

// Load question details (opens modal)
Analytics.loadQuestionDetails('question_id_here');

// Export to CSV
Analytics.exportAnalytics('exam_version_id_here');
```

## Caching

The analytics module includes a caching layer for expensive computations:

- **Cache Table**: `analytics_cache`
- **TTL**: Set via `expires_at_ms` field
- **Cache Key**: Based on endpoint and parameters

To clear cache manually:

```sql
DELETE FROM analytics_cache WHERE expires_at_ms < (strftime('%s', 'now') * 1000);
```

## Performance Considerations

1. **Large Datasets**: Analytics calculations can be expensive for exams with many attempts
2. **Real-time Updates**: Cache may show slightly stale data during active exams
3. **Database Views**: `question_stats` view provides pre-aggregated data

## Future Enhancements

Potential improvements:

1. **Time-series Analysis**: Track performance trends over time
2. **Comparative Analytics**: Compare across cohorts or exam runs
3. **Predictive Analytics**: Identify at-risk students early
4. **Real-time Dashboard**: WebSocket updates during active exams
5. **Enhanced Visualizations**: Interactive charts using Chart.js or D3.js
6. **Report Generation**: Automated PDF reports for stakeholders

## Troubleshooting

### No Data Showing

- Verify exam has sealed attempts
- Check that questions have recorded answers
- Ensure attempt_events table has timing data

### Slow Performance

- Check database indexes on:
  - `attempts.exam_version_id`
  - `attempt_answers.attempt_id`
  - `attempt_grades.attempt_id`
- Consider implementing cache warming for popular exams

### Incorrect Statistics

- Verify answer keys are correct in questions table
- Check that grading has been run (`current_grade_revision` matches)
- Ensure attempt states are properly sealed

## Security

All analytics endpoints:

- Require admin authentication
- Require CSRF token
- Never expose student identifying information in aggregated views
- Use anonymized candidate numbers in exports

## Related Documentation

- [Grading System](./grader-analytics.md)
- [Exam Runs](./EXAM_RUNS.md)
- [Admin UI](./ADMIN_UI_COMPLETE.md)
