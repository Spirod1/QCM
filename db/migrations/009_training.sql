-- Training mode tables (separate from EXAM)
BEGIN;

CREATE TABLE IF NOT EXISTS training_decks (
  deck_id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS training_questions (
  question_id TEXT PRIMARY KEY,
  deck_id TEXT NOT NULL,
  prompt TEXT NOT NULL,
  choices_json TEXT NOT NULL,
  correct_json TEXT NOT NULL,
  explanation TEXT NOT NULL,
  FOREIGN KEY(deck_id) REFERENCES training_decks(deck_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS training_sessions (
  session_id TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL,
  deck_id TEXT NOT NULL,
  seed_u64 INTEGER NOT NULL,
  created_at_ms INTEGER NOT NULL,
  mode TEXT NOT NULL, -- "all" | "mistakes"
  UNIQUE(user_id, deck_id, mode),
  FOREIGN KEY(deck_id) REFERENCES training_decks(deck_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS training_attempts (
  session_id TEXT NOT NULL,
  question_id TEXT NOT NULL,
  answered_at_ms INTEGER NOT NULL,
  answer_json TEXT NOT NULL,
  is_correct INTEGER NOT NULL,
  PRIMARY KEY(session_id, question_id, answered_at_ms),
  FOREIGN KEY(session_id) REFERENCES training_sessions(session_id) ON DELETE CASCADE,
  FOREIGN KEY(question_id) REFERENCES training_questions(question_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS training_mistakes (
  user_id INTEGER NOT NULL,
  deck_id TEXT NOT NULL,
  question_id TEXT NOT NULL,
  wrong_count INTEGER NOT NULL DEFAULT 1,
  last_wrong_at_ms INTEGER NOT NULL,
  PRIMARY KEY(user_id, deck_id, question_id),
  FOREIGN KEY(deck_id) REFERENCES training_decks(deck_id) ON DELETE CASCADE,
  FOREIGN KEY(question_id) REFERENCES training_questions(question_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS training_questions_deck ON training_questions(deck_id);
CREATE INDEX IF NOT EXISTS training_mistakes_user_deck ON training_mistakes(user_id, deck_id);
CREATE INDEX IF NOT EXISTS training_attempts_session ON training_attempts(session_id);

COMMIT;
