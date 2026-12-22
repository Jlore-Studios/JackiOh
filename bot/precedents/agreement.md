# The decision judge's agreement with people's past decisions

Measured 2026-12-21T16:49:28Z by `harness precedents measure`, judged by `claude-3` (its main model, tier strong), on the precedents collected 2026-12-21T16:32:49Z from `Jlore-Studios/JackiOh` (120 questions: 82 answered, 26 command, 1 default, 11 open, 58 with numbered options, of which a person chose one by number in 47 and answered in their own words in 9).

## Result

- **The judge agreed with the person on 27 of 30 (90%)** of the held-out decisions it answered (a choice of 0, leaving it to a person, counts as a disagreement).
- Over all 30 held out, counting a failed call as a disagreement: 27 of 30 (90%).
- **Baseline: the asker's own suggestion** matched the person on 29 of 30 (97%).
- The judge left 0 to a person and failed to answer 0; on 1 the person chose an option the asker had not suggested and the judge missed it too.

## Method

The held-out set is the latest decisions where a person chose one of two or more numbered options (a reply or a command naming its number; an answer in their own words names no option and is left out, as is a default taken at the deadline, which nobody chose). Each is asked exactly as a run would ask the judge (`bot/prompts/decide.md`), reading only the precedents decided before it was asked (by `asked_at`), never its own outcome, and the rulings it cites. The judge reads the repository as it is now, not as it was when the question was asked.

## Each decision

| Decision | Options | Suggested | Person | Judge | Agrees | Cited |
|---|---|---|---|---|---|---|
| [#4628](https://github.com/Jlore-Studios/JackiOh/pull/4628#issuecomment-7113075626) 2026-11-23 | 2 | 1 | 1 | 1 | yes | #4501 |
| [#4574](https://github.com/Jlore-Studios/JackiOh/pull/4574#issuecomment-7124574192) 2026-11-24 | 3 | 1 | 1 | 1 | yes | #4173 #4513 |
| [#4759](https://github.com/Jlore-Studios/JackiOh/pull/4759#issuecomment-7140652374) 2026-11-24 | 2 | 1 | 1 | 1 | yes | #4307 #3888 |
| [#4891](https://github.com/Jlore-Studios/JackiOh/issues/4891#issuecomment-7160431606) 2026-11-25 | 3 | 1 | 1 | 2 | no | #68 |
| [#5969](https://github.com/Jlore-Studios/JackiOh/issues/5969#issuecomment-7519875266) 2026-12-08 | 2 | 1 | 1 | 1 | yes | #5365 #4513 #4246 |
| [#6334](https://github.com/Jlore-Studios/JackiOh/issues/6334#issuecomment-7581088505) 2026-12-10 | 2 | 1 | 1 | 1 | yes |  |
| [#6592](https://github.com/Jlore-Studios/JackiOh/issues/6592#issuecomment-7633799289) 2026-12-11 | 3 | 1 | 1 | 1 | yes | #436 |
| [#7068](https://github.com/Jlore-Studios/JackiOh/issues/7068#issuecomment-7680638069) 2026-12-13 | 3 | 1 | 1 | 1 | yes | #6592 |
| [#5320](https://github.com/Jlore-Studios/JackiOh/issues/5320#issuecomment-7701932343) 2026-12-14 | 4 | 1 | 1 | 1 | yes | #4307 |
| [#7430](https://github.com/Jlore-Studios/JackiOh/issues/7430#issuecomment-7727486175) 2026-12-15 | 2 | 1 | 1 | 1 | yes | #4307 |
| [#7457](https://github.com/Jlore-Studios/JackiOh/issues/7457#issuecomment-7728611610) 2026-12-15 | 3 | 1 | 1 | 1 | yes | #7446 |
| [#7430](https://github.com/Jlore-Studios/JackiOh/issues/7430#issuecomment-7731426932) 2026-12-15 | 2 | 1 | 1 | 1 | yes | #7430 #4307 |
| [#7486](https://github.com/Jlore-Studios/JackiOh/issues/7486#issuecomment-7733339794) 2026-12-15 | 3 | 1 | 1 | 1 | yes | #3561 #3559 |
| [#7555](https://github.com/Jlore-Studios/JackiOh/issues/7555#issuecomment-7747718803) 2026-12-15 | 4 | 1 | 1 | 1 | yes | #3493 |
| [#7693](https://github.com/Jlore-Studios/JackiOh/pull/7693#issuecomment-7764239659) 2026-12-16 | 3 | 2 | 1 | 2 | no | #4759 |
| [#7872](https://github.com/Jlore-Studios/JackiOh/pull/7872#issuecomment-7788108981) 2026-12-16 | 3 | 1 | 1 | 1 | yes | #4246 #4513 |
| [#7942](https://github.com/Jlore-Studios/JackiOh/pull/7942#issuecomment-7795571282) 2026-12-17 | 3 | 1 | 1 | 1 | yes |  |
| [#7953](https://github.com/Jlore-Studios/JackiOh/issues/7953#issuecomment-7802671982) 2026-12-17 | 2 | 1 | 1 | 1 | yes | #7872 |
| [#7948](https://github.com/Jlore-Studios/JackiOh/pull/7948#issuecomment-7803590481) 2026-12-17 | 3 | 1 | 1 | 1 | yes | #3268 |
| [#8039](https://github.com/Jlore-Studios/JackiOh/issues/8039#issuecomment-7804587966) 2026-12-17 | 3 | 1 | 1 | 1 | yes | #6592 #7068 |
| [#7976](https://github.com/Jlore-Studios/JackiOh/issues/7976#issuecomment-7805520234) 2026-12-17 | 2 | 1 | 1 | 1 | yes | #7942 |
| [#7976](https://github.com/Jlore-Studios/JackiOh/issues/7976#issuecomment-7821568379) 2026-12-17 | 2 | 1 | 1 | 1 | yes | #7976 #7942 |
| [#7976](https://github.com/Jlore-Studios/JackiOh/issues/7976#issuecomment-7829491824) 2026-12-18 | 2 | 1 | 1 | 1 | yes | #7976 #7976 |
| [#7976](https://github.com/Jlore-Studios/JackiOh/issues/7976#issuecomment-7830554925) 2026-12-18 | 2 | 1 | 1 | 1 | yes | #7976 #7976 #7976 |
| [#7942](https://github.com/Jlore-Studios/JackiOh/pull/7942#issuecomment-7833098335) 2026-12-18 | 3 | 3 | 3 | 3 | yes | #4246 |
| [#8005](https://github.com/Jlore-Studios/JackiOh/issues/8005#issuecomment-7840462602) 2026-12-18 | 3 | 1 | 1 | 1 | yes | #7457 #68 |
| [#8005](https://github.com/Jlore-Studios/JackiOh/issues/8005#issuecomment-7859960297) 2026-12-19 | 3 | 1 | 1 | 1 | yes | #8005 |
| [#8354](https://github.com/Jlore-Studios/JackiOh/issues/8354#issuecomment-7877075136) 2026-12-19 | 3 | 1 | 1 | 1 | yes |  |
| [#8372](https://github.com/Jlore-Studios/JackiOh/pull/8372#issuecomment-7877635333) 2026-12-20 | 3 | 1 | 1 | 1 | yes | #4759 |
| [#8402](https://github.com/Jlore-Studios/JackiOh/pull/8402#issuecomment-7888812425) 2026-12-20 | 2 | 1 | 1 | 2 | no | #4307 #7430 |

## Where it disagreed, and its reason

- #4891 (2026-11-25): the person chose 1, the judge 2. P6 is the same situation: no repository change was needed and the maintainer closed the issue by hand rather than take a churn pull request. #4891 itself says that if nothing is found, make no change and say so. The audit record merged yesterday and the plan judged it not an old report, so deleting it only to get past a review finding that contradicts the issue is the wrong fix.
- #7693 (2026-12-16): the person chose 1, the judge 2. P1 is the same situation: a fuzz failure exposed a real engine bug the PR did not cause, and the maintainer kept the PR in scope and sent the fix to its own issue. Issue #7635 rules out any production engine change, and option 3 weakens the check, which CLAUDE.md forbids.
- #8402 (2026-12-20): the person chose 1, the judge 2. In P2 and P8, maintainers re-ran CI when a red e2e/unit check couldn't come from the branch's code, and P8 did so even after repeats. Here the server doesn't use shared::face and the full shard passed locally. The separate issue, linking both runs, keeps server.log for a person to read without holding this PR.

## Read before relying on it

- Two of the held-out decisions, #8372 and #8402, were judged in a two-question trial run before this one, and the
  prompt (`bot/prompts/decide.md`) was revised after the judge went against the asker's suggestion on both. Leaving
  them out, the judge agreed on 26 of 28 (93%) and the suggestion on 27 of 28 (96%).
- On this set the judge does no better than taking the asker's suggestion: every miss of the judge's but one is a
  question where the person took the suggestion and the judge argued from a precedent away from it. Thirty
  decisions are a small sample; the bar for turning the judge on is the owner's (#8630).
- This report was written by hand-appending this section to the command's output; rerun the command to measure again.
