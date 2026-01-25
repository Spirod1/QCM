-- 015_media.sql - Media storage table
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS media (
  media_id TEXT PRIMARY KEY,
  filename TEXT NOT NULL,
  media_type TEXT NOT NULL CHECK(media_type IN ('image','video','audio')),
  content_type TEXT NOT NULL,
  size INTEGER NOT NULL,
  path TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  created_by_user_id INTEGER,
  FOREIGN KEY(created_by_user_id) REFERENCES users(user_id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_media_created_by ON media(created_by_user_id);
CREATE INDEX IF NOT EXISTS idx_media_created_at ON media(created_at_ms);
