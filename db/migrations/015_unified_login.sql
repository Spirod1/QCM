-- 015_unified_login.sql - Add email and student_id for unified login
PRAGMA foreign_keys = ON;

-- Add email column (nullable for existing users)
ALTER TABLE users ADD COLUMN email TEXT;

-- Add student_id column (nullable for existing users)
ALTER TABLE users ADD COLUMN student_id TEXT;

-- Create unique index on email (only for non-null values)
CREATE UNIQUE INDEX IF NOT EXISTS ux_users_email ON users(email) WHERE email IS NOT NULL;

-- Create unique index on student_id (only for non-null values)
CREATE UNIQUE INDEX IF NOT EXISTS ux_users_student_id ON users(student_id) WHERE student_id IS NOT NULL;
