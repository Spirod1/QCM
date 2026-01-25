-- 015_accommodations.sql - User accommodations (CDC §28)
PRAGMA foreign_keys = ON;

-- Add accommodation fields to users table
ALTER TABLE users ADD COLUMN time_multiplier_x100 INTEGER NOT NULL DEFAULT 100; -- 100 = 1.0x (normal), 150 = 1.5x, 200 = 2.0x
ALTER TABLE users ADD COLUMN extra_time_ms INTEGER NOT NULL DEFAULT 0; -- Additional time in milliseconds
ALTER TABLE users ADD COLUMN large_font INTEGER NOT NULL DEFAULT 0; -- 0=no, 1=yes
ALTER TABLE users ADD COLUMN high_contrast INTEGER NOT NULL DEFAULT 0; -- 0=no, 1=yes
ALTER TABLE users ADD COLUMN screen_reader_optimized INTEGER NOT NULL DEFAULT 0; -- 0=no, 1=yes
ALTER TABLE users ADD COLUMN accommodation_notes TEXT; -- Optional notes about accommodations
