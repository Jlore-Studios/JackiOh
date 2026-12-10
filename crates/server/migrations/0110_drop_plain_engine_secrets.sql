-- ============================================================================
-- Migration 0110: a game's seed and checkpoints are stored only sealed
-- (issue #5717, R5717000, R5717002)
-- ============================================================================
-- Serves SPEC §9.1 and §9.8.
--
-- The migration runner (src/db/migrate.rs, `seal_plain_rows`) has sealed
-- every row's plain seed and checkpoint body into 0109's columns in this
-- file's transaction, under ENGINE_SECRET_KEY. This file refuses if any row
-- is left unsealed, then drops the plain columns and gives the sealed ones
-- their names: `seed` and `body` are now `bytea`, each
-- `key id || nonce || ciphertext || tag` (src/seal.rs), or empty for an open
-- room's seed, which holds nothing yet.
--
-- 0004's app.create_room and app.start_match, which the server no longer
-- calls (src/db/pg.rs writes its rows itself), take the seed as the sealed
-- bytes they store, so nothing here writes a seed in the clear.
--
-- `drop column` only marks a column dropped, leaving its bytes in every
-- tuple, so each table is then rewritten (`cluster`, whose rewrite writes a
-- dropped column as null): no plain seed or body stays in the data files.
-- Backups and WAL taken before this ran still hold them until they expire.
--
-- Apply order: ... -> 0109 -> 0110 (this file).
-- Not safe to re-apply: the runner records it once.
-- ============================================================================

lock table public.matches, public.duos_matches, public.match_checkpoints,
  public.duos_match_checkpoints in share row exclusive mode;

do $$
begin
  if exists (select 1 from public.matches where seed_sealed is null)
     or exists (select 1 from public.duos_matches where seed_sealed is null)
     or exists (select 1 from public.match_checkpoints where body_sealed is null)
     or exists (select 1 from public.duos_match_checkpoints where body_sealed is null) then
    raise exception 'migration 0110: a seed or checkpoint is not sealed yet; apply migrations with the server''s runner (jackioh-server migrate) and ENGINE_SECRET_KEY set, which seals them first (#5717)';
  end if;
end;
$$;

alter table public.matches drop column seed;
alter table public.matches rename column seed_sealed to seed;
alter table public.matches alter column seed set not null;

alter table public.duos_matches drop column seed;
alter table public.duos_matches rename column seed_sealed to seed;
alter table public.duos_matches alter column seed set not null;

alter table public.match_checkpoints drop column body;
alter table public.match_checkpoints rename column body_sealed to body;
alter table public.match_checkpoints alter column body set not null;

alter table public.duos_match_checkpoints drop column body;
alter table public.duos_match_checkpoints rename column body_sealed to body;
alter table public.duos_match_checkpoints alter column body set not null;

cluster public.matches using matches_pkey;
alter table public.matches set without cluster;
cluster public.duos_matches using duos_matches_pkey;
alter table public.duos_matches set without cluster;
cluster public.match_checkpoints using match_checkpoints_pkey;
alter table public.match_checkpoints set without cluster;
cluster public.duos_match_checkpoints using duos_match_checkpoints_pkey;
alter table public.duos_match_checkpoints set without cluster;

comment on column public.matches.seed is
  $$SPEC §9.3: "(seed, log) reconstructs any match". Sealed (R5717000):
  AES-256-GCM under ENGINE_SECRET_KEY, `key id || nonce || ciphertext ||
  tag`, for this column and this match id only (src/seal.rs). Empty while
  the match is an open room.$$;

comment on column public.duos_matches.seed is
  $$The co-op or 2v2 match's seed, sealed as public.matches.seed is
  (R5717000).$$;

comment on column public.match_checkpoints.body is
  $$The engine state after log row `seq`, every hand and library, sealed
  as public.matches.seed is (R5717000). body_hash is the plain body's.$$;

comment on column public.duos_match_checkpoints.body is
  $$The co-op or 2v2 engine state after log row `seq`, sealed as
  public.matches.seed is (R5717000).$$;

drop function app.create_room(uuid, text, text, jsonb, text);
create function app.create_room(
  p_profile_id      uuid,
  p_room_code       text,
  p_seed            bytea,
  p_frozen_deck     jsonb,
  p_catalog_version text
) returns uuid
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_match_id uuid;
begin
  perform app.assert_catalog_version(p_catalog_version);

  insert into public.matches (
    room_code, status, seed, p1_profile_id, p1_deck, catalog_version, ceiling_at
  ) values (
    p_room_code, 'open', p_seed, p_profile_id, p_frozen_deck, p_catalog_version,
    -- Irrelevant while status = 'open'; app.join_room re-stamps it.
    'infinity'::timestamptz
  )
  returning id into v_match_id;

  update public.profiles set current_match_id = v_match_id where id = p_profile_id;

  return v_match_id;
end;
$$;

comment on function app.create_room(uuid, text, bytea, jsonb, text) is
  $$SPEC §9.5: creates an `open` room for direct challenge by room code,
  with only p1 known. Sets p1's current_match_id. Paired with
  app.join_room. p_seed is stored as given: sealed (R5717000), or empty.$$;

revoke all on function app.create_room(uuid, text, bytea, jsonb, text) from public;
grant execute on function app.create_room(uuid, text, bytea, jsonb, text) to service_role;

drop function app.start_match(uuid, uuid, jsonb, jsonb, text, text);
create function app.start_match(
  p_p1_profile_id   uuid,
  p_p2_profile_id   uuid,
  p_p1_deck         jsonb,
  p_p2_deck         jsonb,
  p_seed            bytea,
  p_catalog_version text
) returns uuid
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_match_id uuid;
begin
  perform app.assert_catalog_version(p_catalog_version);

  if p_p1_profile_id = p_p2_profile_id then
    raise exception 'app.start_match: a profile cannot be matched against itself';
  end if;

  insert into public.matches (
    status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
    catalog_version, ceiling_at, started_at
  ) values (
    -- R79: the hard 60-minute wall-clock ceiling, counted from now.
    'live', p_seed, p_p1_profile_id, p_p2_profile_id, p_p1_deck, p_p2_deck,
    p_catalog_version, now() + interval '60 minutes', now()
  )
  returning id into v_match_id;

  update public.profiles
  set current_match_id = v_match_id
  where id in (p_p1_profile_id, p_p2_profile_id);

  return v_match_id;
end;
$$;

comment on function app.start_match(uuid, uuid, jsonb, jsonb, bytea, text) is
  $$SPEC §9.5: creates a `live` match with both players and both frozen
  decks known, sets both players' current_match_id, and stamps
  ceiling_at/started_at. p_seed is stored as given: sealed (R5717000).$$;

revoke all on function app.start_match(uuid, uuid, jsonb, jsonb, bytea, text) from public;
grant execute on function app.start_match(uuid, uuid, jsonb, jsonb, bytea, text) to service_role;
