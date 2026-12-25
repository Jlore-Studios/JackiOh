-- The Hard puzzles generated before version 6 (migration 0131, SPEC §17.8; R9269005; issue #9269). Runs after
-- 76_token_seats_ai.sql. 0131 is a data migration, so it is applied again here over rows of each kind.
\set ON_ERROR_STOP on

\echo '### R9269005: 0131 retires the generated Hard puzzles older than version 6 and nothing else ###'
begin;
insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                            generator_version, policy_version, position, created_at, day, daily_tier)
values
  ('r9269-old', 'generated', 'hard', '{"kind":"mirror"}', 's1', 1800, 350, 0.06, 'v1', 5, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9269-new', 'generated', 'hard', '{"kind":"lethal"}', 's2', 1800, 350, 0.06, 'v1', 6, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9269-medium', 'generated', 'medium', '{"kind":"mirror"}', 's3', 1200, 350, 0.06, 'v1', 4, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9269-daily', 'daily', 'hard', '{"kind":"mirror"}', 's4', 1800, 350, 0.06, 'v1', 4, 'v1', '{"seed":"s"}', 1, '2026-12-20', 'hard'),
  ('r9269-gone', 'generated', 'hard', '{"kind":"mirror"}', 's5', 1800, 350, 0.06, 'v1', 4, 'v1', '{"seed":"s"}', 1, null, null);
update public.puzzles set retired_at = 7, retired_reason = 'earlier_patch' where id = 'r9269-gone';
\i /tmp/0131_retire_old_hard_puzzles.sql
\i /tmp/0131_retire_old_hard_puzzles.sql
do $$
declare
  got text;
begin
  select string_agg(id || ' ' || coalesce(retired_reason, 'served'), ', ' order by id) into got
    from public.puzzles where id like 'r9269-%';
  if got is distinct from 'r9269-daily served, r9269-gone earlier_patch, r9269-medium served, r9269-new served, r9269-old rules_changed' then
    raise exception 'FAIL (R9269005): 0131 left [%]', got;
  end if;
  if (select retired_at from public.puzzles where id = 'r9269-gone') <> 7 then
    raise exception 'FAIL (R9269005): 0131 retired a retired puzzle again';
  end if;
  raise notice 'OK (R9269005): 0131 retires the generated Hard puzzles older than version 6, once, and leaves the rest';
end $$;
rollback;
