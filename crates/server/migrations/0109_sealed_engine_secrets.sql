-- ============================================================================
-- Migration 0109: room for a game's seed and checkpoints sealed at rest
-- (issue #5717, R5717000)
-- ============================================================================
-- Serves SPEC §9.1 and §9.8 (R5717000, R5717002).
--
-- A game's seed decides every draw, shuffle and random pick, and its
-- checkpoint holds both hands and the library order; both were plain text
-- here, so whoever read the database, its link or a backup knew a live
-- game's hidden state. The server now seals each with AES-256-GCM under
-- ENGINE_SECRET_KEY (crates/server/src/seal.rs) before it writes it.
--
-- This file only adds the sealed columns, empty. Postgres cannot seal (no
-- AES-GCM), so the migration runner (src/db/migrate.rs, `seal_plain_rows`)
-- seals every row's plain value into them, in 0110's transaction and before
-- its statements, and 0110 then drops the plain columns. Applied by hand,
-- without the runner, 0110 refuses while a row is left unsealed.
--
-- Apply order: ... -> 0108 -> 0109 (this file) -> 0110.
-- Safe to re-apply: add-column-if-not-exists.
-- ============================================================================

alter table public.matches add column if not exists seed_sealed bytea;
alter table public.duos_matches add column if not exists seed_sealed bytea;
alter table public.match_checkpoints add column if not exists body_sealed bytea;
alter table public.duos_match_checkpoints add column if not exists body_sealed bytea;
