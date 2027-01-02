-- §18.15, migration 0156 (R9975001, #9975): a puzzle of Battlegrounds' Hall of Fame is solved once by an account, no
-- client role reaches the table, and a solve goes with its profile.
\set ON_ERROR_STOP on

\echo '### R9975001: the solves of Battlegrounds'' Puzzle Hall of Fame ###'
begin;
insert into public.profiles (id, kind, status) values ('09975000-0000-4000-8000-000000000001', 'device', 'pending');
insert into public.battlegrounds_puzzle_hall_solves (profile_id, puzzle_id, solved_at)
values ('09975000-0000-4000-8000-000000000001', 'bg-hof-01', 10),
       ('09975000-0000-4000-8000-000000000001', 'bg-hof-02', 11);
do $$
declare
  r text;
begin
  begin
    insert into public.battlegrounds_puzzle_hall_solves (profile_id, puzzle_id, solved_at)
    values ('09975000-0000-4000-8000-000000000001', 'bg-hof-01', 12);
    raise exception 'FAIL (R9975001): a puzzle was solved twice';
  exception when unique_violation then null;
  end;
  begin
    update public.battlegrounds_puzzle_hall_solves set puzzle_id = '' where puzzle_id = 'bg-hof-02';
    raise exception 'FAIL (R9975001): a solve of no puzzle was stored';
  exception when check_violation then null;
  end;

  foreach r in array array['anon', 'authenticated'] loop
    if has_table_privilege(r, 'public.battlegrounds_puzzle_hall_solves', 'select, insert, update, delete') then
      raise exception 'FAIL (R9975001): % can reach battlegrounds_puzzle_hall_solves', r;
    end if;
  end loop;

  delete from public.profiles where id = '09975000-0000-4000-8000-000000000001';
  if exists (select 1 from public.battlegrounds_puzzle_hall_solves) then
    raise exception 'FAIL (R9975001): a deleted profile leaves its solves';
  end if;
  raise notice 'OK (R9975001): one solve a puzzle, server-only and gone with its profile';
end $$;
rollback;
