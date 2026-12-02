# Security policy

JackiOh is a card game played at [jackioh.com](https://jackioh.com). This page says how to tell us about a
security problem in it. `/.well-known/security.txt` on each site links here (its `Policy` field, #2629).

## Reporting a problem

Email the address in [security.txt](https://jackioh.com/.well-known/security.txt), or open a private report
under this repository's **Security** tab (**Report a vulnerability**). Please don't open a public issue or pull
request for it, and don't post it anywhere else until it is fixed.

Say what you found, where, and how to reproduce it. A short proof is enough: you don't need to show how far it
goes.

## What is in scope

- `jackioh.com` and `staging.jackioh.com`: the site, its `/api` and its sockets.
- The code in this repository: the engine, the server, the site Worker and the web client.

Out of scope: denial of service by volume, spam, social engineering, physical attacks, and findings in
Cloudflare, Supabase, GitHub or Google themselves (report those to them).

## Testing

- Use your own accounts. Don't read, change or delete another player's data; if you reach some by accident,
  stop there and tell us.
- Prefer `staging.jackioh.com`, and keep automated scans slow.
- Don't use what you find beyond what shows the problem.

We won't take action against research that keeps to this page. We'll reply, keep you told as we fix it, and
credit you when it is fixed if you'd like.
