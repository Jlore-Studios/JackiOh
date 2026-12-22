-- §17.10, migration 0125 (R8357000, #8357): a day and tier holds one unretired Daily puzzle, and its
-- retired ones beside it. Run after every migration; each check that could pass vacuously carries a guard,
-- and the block that writes is rolled back.

\echo '### R8357000: a slot holds one unretired daily puzzle ###'
begin;
do $$
begin
  insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                              generator_version, policy_version, position, created_at, day, daily_tier)
  values ('puzzle-r8357-a', 'daily', 'easy', '{"kind":"win"}', 's-a', 600, 350, 0.06, 'v1', 1, 'v1',
          '{"seed":"s"}', 1, '2026-12-20', 'easy');
  begin
    insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                                generator_version, policy_version, position, created_at, day, daily_tier)
    values ('puzzle-r8357-b', 'daily', 'easy', '{"kind":"win"}', 's-b', 600, 350, 0.06, 'v1', 1, 'v1',
            '{"seed":"s"}', 1, '2026-12-20', 'easy');
    raise exception 'FAIL (R8357000): a slot took a second unretired puzzle';
  exception when unique_violation then
    raise notice 'OK (R8357000): one unretired puzzle per day and tier (%)', sqlstate;
  end;
  update public.puzzles set retired_at = 2, retired_reason = 'rules_changed' where id = 'puzzle-r8357-a';
  insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                              generator_version, policy_version, position, created_at, day, daily_tier)
  values ('puzzle-r8357-b', 'daily', 'easy', '{"kind":"win"}', 's-b', 600, 350, 0.06, 'v1', 1, 'v1',
          '{"seed":"s"}', 1, '2026-12-20', 'easy');
  if (select count(*) from public.puzzles where day = '2026-12-20' and daily_tier = 'easy') <> 2 then
    raise exception 'FAIL (R8357000): the retired puzzle and its replacement are not both kept';
  end if;
  raise notice 'OK (R8357000): a retired puzzle stays beside its replacement';
end $$;
rollback;
