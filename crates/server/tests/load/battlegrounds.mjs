// Battlegrounds' load test (issue #9265): the release server on half a CPU, as production's container has, with live
// lobbies of people and bots beside duels, all played over the real socket on a real Postgres. It prints how long the
// people wait and what the server used. One command, from the root of the repository, after
// `cargo build --release -p jackioh-server`:
//
//   node crates/server/tests/load/battlegrounds.mjs --ranked 5 --custom 5 --duels 10
//
// Needs Node 22, Postgres 16's programs, openssl and, to cap the CPU, root on Linux. It starts its own database and
// server on `--port` and the four ports after it, and stops them. README.md, "Tests", says how to read it.

import { spawn, spawnSync } from "node:child_process";
import { createHmac, randomBytes, randomUUID } from "node:crypto";
import { existsSync, mkdtempSync, mkdirSync, readFileSync, readdirSync, rmdirSync, rmSync, writeFileSync, openSync, chmodSync, chownSync } from "node:fs";
import { createServer as createHttps } from "node:https";
import { connect, createServer as createTcp } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { performance } from "node:perf_hooks";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, "../../../..");
const { WebSocket, fetch, setTimeout } = globalThis;

/** Stands between the server and its database, holding every byte back as the network to production's does. */
function delayedTcp({ from, to, ms }) {
  createTcp((client) => {
    const server = connect(to, "127.0.0.1");
    for (const [near, far] of [[client, server], [server, client]]) {
      near.setNoDelay(true);
      near.on("data", (bytes) => setTimeout(() => far.writable && far.write(bytes), ms / 2));
      near.on("close", () => setTimeout(() => far.destroy(), ms));
      near.on("error", () => far.destroy());
    }
  }).listen(from, "127.0.0.1", () => parentPort.postMessage("listening"));
}

async function main() {
  const { values } = parseArgs({
    options: {
      ranked: { type: "string", default: "5" },
      custom: { type: "string", default: "5" },
      duels: { type: "string", default: "10" },
      flood: { type: "string", default: "0" },
      seconds: { type: "string", default: "120" },
      cpu: { type: "string", default: "0.5" },
      pace: { type: "string", default: "1" },
      strength: { type: "string", default: "3" },
      "db-ms": { type: "string", default: "3" },
      "ladder-bots": { type: "string", default: "on" },
      port: { type: "string", default: "19500" },
      server: { type: "string", default: join(ROOT, "target/release/jackioh-server") },
    },
  });
  const number = (name) => {
    const value = Number(values[name]);
    if (!Number.isFinite(value) || value < 0) throw new Error(`--${name} is no number`);
    return value;
  };
  const opts = {
    ranked: number("ranked"),
    custom: number("custom"),
    duels: number("duels"),
    flood: number("flood"),
    seconds: number("seconds"),
    cpu: number("cpu"),
    pace: number("pace"),
    strength: number("strength"),
    dbMs: number("db-ms"),
    port: number("port"),
    ladderBots: values["ladder-bots"],
    server: values.server,
  };
  if (!existsSync(opts.server)) throw new Error(`no ${opts.server}: cargo build --release -p jackioh-server`);
  const undo = [];
  const stop = async () => {
    while (undo.length > 0) await undo.pop()();
  };
  process.on("SIGINT", () => stop().then(() => process.exit(130)));
  process.on("SIGTERM", () => stop().then(() => process.exit(143)));
  try {
    await run(opts, undo);
  } finally {
    await stop();
  }
}

// ---- What it stands on ----

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

function must(command, args, options = {}) {
  const done = spawnSync(command, args, { encoding: "utf8", ...options });
  if (done.status !== 0) throw new Error(`${command} ${args[0] ?? ""}: ${done.error?.message ?? done.stderr}`);
  return done.stdout;
}

/** Ends `child` and waits for it. */
async function end(child, signal) {
  if (child.exitCode !== null || child.signalCode !== null) return;
  const gone = new Promise((done) => child.once("exit", done));
  child.kill(signal);
  await Promise.race([gone, sleep(20_000)]);
  if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL");
}

async function startPostgres(dir, port, undo) {
  const found = ["/usr/lib/postgresql/16/bin", ...(process.env.PATH ?? "").split(":")].find((at) => existsSync(join(at, "initdb")));
  if (found === undefined) throw new Error("no Postgres here: initdb is not on the PATH");
  // Postgres refuses to run as root.
  const root = process.getuid?.() === 0;
  const id = (flag) => Number(must("id", [flag, "postgres"]));
  const as = root ? { uid: id("-u"), gid: id("-g") } : {};
  const data = join(dir, "pg");
  mkdirSync(data);
  if (root) {
    chmodSync(dir, 0o711);
    chownSync(data, as.uid, as.gid);
  }
  must(join(found, "initdb"), ["-D", data, "-U", "postgres", "-A", "trust"], { ...as, cwd: data });
  // Nothing here outlives the run, so nothing waits for the disk.
  const settings = [`port=${port}`, "fsync=off", "synchronous_commit=off", "full_page_writes=off", "max_connections=100", `unix_socket_directories=${data}`];
  const postgres = spawn(join(found, "postgres"), ["-D", data, ...settings.flatMap((one) => ["-c", one])], { ...as, cwd: data, stdio: "ignore" });
  undo.push(() => end(postgres, "SIGINT"));
  const psql = (database, args, input) => must(join(found, "psql"), ["-h", "127.0.0.1", "-p", String(port), "-U", "postgres", "-v", "ON_ERROR_STOP=1", "-qAt", "-d", database, ...args], { input });
  for (let tries = 0; ; tries += 1) {
    await sleep(200);
    if (postgres.exitCode !== null) throw new Error(`Postgres did not start: is port ${port} free?`);
    try {
      psql("postgres", ["-c", "create database jackioh"]);
      break;
    } catch (error) {
      if (tries > 50) throw error;
    }
  }
  return (args, input) => psql("jackioh", args, input);
}

/** A group that may use `cpu` CPUs, by cgroup v1 or v2; `limit(null)` lifts it. */
function cpuGroup(cpu, undo) {
  const PERIOD = 100_000;
  const two = existsSync("/sys/fs/cgroup/cgroup.controllers");
  const dir = join(two ? "/sys/fs/cgroup" : "/sys/fs/cgroup/cpu", `jackioh-load-${process.pid}`);
  mkdirSync(dir);
  undo.push(() => rmdirSync(dir));
  const limit = (cpus) => {
    const quota = cpus === null ? null : Math.round(cpus * PERIOD);
    if (two) writeFileSync(join(dir, "cpu.max"), `${quota ?? "max"} ${PERIOD}`);
    else {
      writeFileSync(join(dir, "cpu.cfs_period_us"), String(PERIOD));
      writeFileSync(join(dir, "cpu.cfs_quota_us"), String(quota ?? -1));
    }
  };
  const throttled = () => {
    const stat = readFileSync(join(dir, "cpu.stat"), "utf8");
    const of = (name) => Number(new RegExp(`^${name} (\\d+)`, "mu").exec(stat)?.[1] ?? 0);
    return { periods: of("nr_periods"), throttled: of("nr_throttled") };
  };
  limit(cpu);
  return { procs: join(dir, "cgroup.procs"), limit, throttled };
}

/** The auth server's one answer the game server asks for: every account's address is confirmed. */
function startAuth(dir, port, undo) {
  const key = join(dir, "key.pem");
  const cert = join(dir, "cert.pem");
  must("openssl", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost", "-addext", "basicConstraints=critical,CA:FALSE", "-keyout", key, "-out", cert]);
  const auth = createHttps({ key: readFileSync(key), cert: readFileSync(cert) }, (request, response) => {
    const id = /\/admin\/users\/([^/?]+)/u.exec(request.url ?? "")?.[1];
    response.setHeader("content-type", "application/json");
    response.end(JSON.stringify(id === undefined ? { keys: [] } : { id, email: `${id}@example.test`, email_confirmed_at: "2026-01-01T00:00:00Z" }));
  });
  auth.listen(port, "127.0.0.1");
  undo.push(() => auth.close());
  return cert;
}

const JWT_SECRET = randomBytes(32).toString("hex");

function tokenOf(id, issuer) {
  const part = (value) => Buffer.from(JSON.stringify(value)).toString("base64url");
  const now = Math.floor(Date.now() / 1000);
  const claims = { sub: id, iss: issuer, aud: "authenticated", role: "authenticated", email: `${id}@example.test`, iat: now, exp: now + 7200 };
  const signed = `${part({ alg: "HS256", typ: "JWT" })}.${part(claims)}`;
  return `${signed}.${createHmac("sha256", JWT_SECRET).update(signed).digest("base64url")}`;
}

function usageOf(pid) {
  const [, rest] = readFileSync(`/proc/${pid}/stat`, "utf8").split(") ");
  const fields = rest.split(" ");
  const status = readFileSync(`/proc/${pid}/status`, "utf8");
  const mb = (name) => Math.round(Number(new RegExp(`${name}:\\s+(\\d+)`, "u").exec(status)?.[1] ?? 0) / 1024);
  // `utime` and `stime`, in hundredths of a second.
  return { cpu: (Number(fields[11]) + Number(fields[12])) / 100, mb: mb("VmRSS"), peakMb: mb("VmHWM") };
}

// ---- What it measures ----

const seen = new Map();
const refusals = new Map();
let measuring = false;

function took(what, ms) {
  if (!measuring) return;
  if (!seen.has(what)) seen.set(what, []);
  seen.get(what).push(ms);
}

const finished = () => Table.all.filter((table) => table.rounds !== undefined).map((table) => table.rounds);

function refused(what) {
  refusals.set(what, (refusals.get(what) ?? 0) + 1);
}

function table() {
  const rows = {};
  for (const [what, all] of [...seen].sort(([a], [b]) => a.localeCompare(b))) {
    const sorted = all.sort((a, b) => a - b);
    const at = (share) => Math.round(sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))]);
    rows[what] = { count: sorted.length, "p50 ms": at(0.5), "p95 ms": at(0.95), "p99 ms": at(0.99), "most ms": at(1) };
  }
  console.table(rows);
}

// ---- The people ----

let pace = 1;
/** Under what the server takes from one person, in a duel too (`MATCH_ACTIONS_PER_SECOND`). */
const ACTION_GAP_MS = 250;
const between = (low, high) => low + Math.random() * (high - low);

class Person {
  constructor(id, at, base, issuer) {
    this.id = id;
    this.base = base;
    this.token = tokenOf(id, issuer);
    // Production's proxy names everyone's own address, by which the server limits them.
    this.address = `10.${(at >> 16) & 255}.${(at >> 8) & 255}.${at & 255}`;
    this.nonce = 0;
  }

  async api(method, path, body) {
    const from = performance.now();
    const response = await fetch(`http://${this.base}${path}`, {
      method,
      headers: { authorization: `Bearer ${this.token}`, "x-forwarded-for": this.address, "content-type": "application/json" },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
    const text = await response.text();
    took("request", performance.now() - from);
    const answer = text === "" ? null : JSON.parse(text);
    if (!response.ok) throw Object.assign(new Error(`${method} ${path}: ${response.status} ${text}`), { status: response.status });
    return answer;
  }

  /** `onFrame` hears every frame; the answer resolves an action's `ack` or refusal. */
  open(path, hello, onFrame) {
    const protocols = ["jackioh.v1", `jackioh.bearer.${Buffer.from(this.token).toString("base64url")}`];
    const socket = new WebSocket(`ws://${this.base}${path}`, { protocols, headers: { "x-forwarded-for": this.address } });
    const waiting = new Map();
    socket.addEventListener("open", () => socket.send(JSON.stringify({ type: "hello", ...hello })));
    socket.addEventListener("message", ({ data }) => {
      const frame = JSON.parse(data);
      const from = waiting.get(frame.nonce);
      if (from !== undefined) {
        waiting.delete(frame.nonce);
        from(frame);
      }
      onFrame(frame);
    });
    socket.addEventListener("close", (event) => {
      for (const done of waiting.values()) done({ type: "closed" });
      waiting.clear();
      if (event.code !== 1000 && event.code !== 1005) refused(`${path} closed ${event.code} ${event.reason}`);
      onFrame({ type: "closed" });
    });
    socket.addEventListener("error", () => {});
    return {
      close: () => socket.close(),
      act: (what, frame) =>
        new Promise((done) => {
          if (socket.readyState !== WebSocket.OPEN) return done({ type: "closed" });
          this.nonce += 1;
          const nonce = `${this.id}-${this.nonce}`;
          const from = performance.now();
          waiting.set(nonce, (answer) => {
            if (answer.type === "ack") took(what, performance.now() - from);
            if (answer.type === "error") refused(`${what}: ${answer.message}`);
            done(answer);
          });
          socket.send(JSON.stringify(frame(nonce)));
        }),
    };
  }
}

// ---- Battlegrounds ----

/** One lobby's clock: how long after everyone's last Ready its next phase came. */
class Table {
  static all = [];

  /** `flood`: the free shop actions a second each of its people presses once it is staged, never Ready. */
  constructor(kind, rush, flood = 0) {
    this.kind = kind;
    this.rush = rush;
    this.flood = flood;
    this.playing = new Set();
    this.ready = new Map();
    Table.all.push(this);
  }

  sees(view, now) {
    const phase = `${view.round} ${view.phase}`;
    if (phase === this.phase) return null;
    const last = [...this.playing].map((seat) => this.ready.get(seat) ?? Infinity);
    this.since = Math.max(...last);
    this.phase = phase;
    this.ready.clear();
    this.playing = new Set(view.seats.filter((seat) => seat.place === null && this.people?.has(seat.seat)).map((seat) => seat.seat));
    return now;
  }
}

/** What a person does next in a shop, or null once they are done. */
function shopMove(view, tried) {
  const { own, seats, seat, round } = view;
  const once = (key, action) => {
    if (tried.has(key)) return null;
    tried.add(key);
    return action;
  };
  if (own.offer !== null) return once(`augment ${own.offer.options[0]}`, { type: "pickAugment", id: own.offer.options[0] });
  if (own.finds.length > 0) return once(`find ${own.finds[0].options[0].uid}`, { type: "pickFind", uid: own.finds[0].options[0].uid });
  const free = own.board.findIndex((card) => card === null) + 1;
  for (const card of own.hand) {
    const target = card.targets?.[0];
    const aimed = target === undefined ? {} : { target };
    // A Unit has a lane, a tavern spell has none, and a backrow card takes the place of the one in the first slot.
    for (const lane of card.health === 0 ? [undefined, 1] : free > 0 ? [free] : []) {
      const move = once(`play ${card.uid} ${lane}`, { type: "play", uid: card.uid, ...aimed, ...(lane === undefined ? {} : { lane }) });
      if (move !== null) return move;
    }
  }
  const tier = seats[seat].tier;
  if (own.shop.tierUpPrice !== undefined && own.shop.tierUpPrice <= own.gold && round % 2 === 0) {
    const move = once("tier", { type: "tierUp", tier: tier + 1 });
    if (move !== null) return move;
  }
  const card = own.shop.units.find((one) => one !== null && one.gold <= own.gold && !tried.has(`buy ${one.uid}`));
  if (card !== undefined && own.hand.length < 5) {
    if (free === 0) {
      const worst = own.board.reduce((low, one) => (one.attack + one.health < low.attack + low.health ? one : low));
      const sold = once(`sell ${round}`, { type: "sell", uid: worst.uid });
      if (sold !== null) return sold;
    }
    return once(`buy ${card.uid}`, { type: "buy", uid: card.uid });
  }
  if (own.gold > own.shop.refreshPrice) return once(`refresh ${own.actions}`, { type: "refresh", round });
  return null;
}

/** Plays `person`'s seat of a game to its end. Until the table's round `rush` they do everything at once. */
function playGame(person, gameId, table) {
  const { rush } = table;
  return new Promise((done) => {
    let view = null;
    let doing = "";
    /** The plays refused already, which are not tried in every shop again. */
    const stuck = new Set();
    const act = (action) => socket.act("lobby action", (nonce) => ({ type: "action", nonce, action }));
    const wait = (low, high) => (view.round < rush ? 0 : between(low, high) / pace);

    async function phase(key) {
      // Whoever is out has nothing more to do in the phase they went out in.
      const here = () => doing === key && view.seats[view.seat].place === null;
      const ready = async () => {
        if (!here()) return;
        const { round, phase: name } = view;
        table.ready.set(view.seat, performance.now());
        if ((await act({ type: "ready", round, phase: name })).type !== "error") return;
        table.ready.delete(view.seat);
        await sleep(ACTION_GAP_MS);
        await ready();
      };
      if (table.flood > 0 && view.round >= rush) {
        for (let on = true; here(); on = !on) {
          socket.act("flood action", (nonce) => ({ type: "action", nonce, action: { type: "freeze", on } }));
          await sleep(1_000 / table.flood);
        }
        return;
      }
      if (view.phase === "hero") {
        await sleep(wait(3_000, 10_000));
        await act({ type: "pickHero", id: view.own.heroOffer[0] });
        return ready();
      }
      if (view.phase === "combat") {
        await sleep(wait(8_000, 18_000));
        return ready();
      }
      const until = performance.now() + wait(20_000, 45_000);
      const tried = new Set(stuck);
      for (let moves = 0; here() && moves < (view.round < rush ? 6 : 25); moves += 1) {
        const move = shopMove(view, tried);
        if (move === null) break;
        const { type } = await act(move);
        if (type === "error" && move.type === "play") stuck.add(`play ${move.uid} ${move.lane}`);
        await sleep(Math.max(ACTION_GAP_MS, Math.min(wait(1_000, 3_000), until - performance.now())));
      }
      await sleep(Math.max(0, until - performance.now()));
      return ready();
    }

    const socket = person.open("/ws/battlegrounds", { gameId }, (frame) => {
      if (frame.type === "closed") return done();
      dressed(frame);
      if (frame.type !== "view") return;
      const now = performance.now();
      const was = view;
      view = frame.view;
      table.people ??= new Set();
      table.people.add(view.seat);
      table.sees(view, now);
      const key = `${view.round} ${view.phase}`;
      if (was === null) table.playing.add(view.seat);
      else if (key !== `${was.round} ${was.phase}` && Number.isFinite(table.since) && was.seats[was.seat].place === null) {
        const what = { combat: "fights", over: `end of a ${table.kind} game` }[view.phase] ?? "next shop";
        took(what, now - table.since);
      }
      if (view.round >= rush || view.phase === "over") table.staged = true;
      if (view.phase === "over") {
        table.rounds = view.round;
        socket.close();
        return;
      }
      if (key === doing || view.seats[view.seat].place !== null) return;
      doing = key;
      phase(key).catch((error) => refused(`a person: ${error.message}`));
    });
  });
}

async function rankedTable(people, rush, on) {
  for (let first = true; on(); first = false) {
    await Promise.all(
      people.map(async (person) => {
        let game = null;
        try {
          game = (await person.api("POST", "/api/battlegrounds/queue")).gameId;
        } catch (error) {
          if (error.status !== 409) refused(error.message);
        }
        while (game === null && on()) {
          await sleep(3_000);
          game = (await person.api("GET", "/api/auth/me")).currentBattlegroundsGameId;
        }
        if (game !== null) await playGame(person, game, tableOf(game, first ? rush : 0));
      }),
    );
  }
}

/** The queue seats people as it likes, so a game's clock is found by its id. */
const tables = new Map();
function tableOf(game, rush) {
  if (!tables.has(game)) tables.set(game, new Table("ranked", rush));
  return tables.get(game);
}

async function customTable(person, strength, rush, on) {
  const { code } = await person.api("POST", "/api/battlegrounds/lobbies", { seats: 8 });
  const at = `/api/battlegrounds/lobbies/${code}`;
  const { seats } = await person.api("GET", at);
  for (const [seat, held] of seats.entries()) {
    if (held.profileId === undefined) await person.api("POST", `${at}/bot`, { seat, strength });
  }
  for (let first = true; on(); first = false) {
    await person.api("POST", `${at}/ready`, { ready: true });
    const { gameId } = await person.api("POST", `${at}/start`);
    await playGame(person, gameId, new Table("custom", first ? rush : 0));
    await sleep(2_000);
  }
}

/** One lobby of eight people who press as fast as `flood` a second (R9265002). */
async function floodedTable(people, flood, rush) {
  const [host] = people;
  const { code } = await host.api("POST", "/api/battlegrounds/lobbies", { seats: 8 });
  const at = `/api/battlegrounds/lobbies/${code}`;
  for (const person of people.slice(1)) await person.api("POST", `${at}/join`);
  for (const person of people) await person.api("POST", `${at}/ready`, { ready: true });
  const { gameId } = await host.api("POST", `${at}/start`);
  const table = new Table("flooded", rush, flood);
  await Promise.all(people.map((person) => playGame(person, gameId, table)));
}

// ---- Duels ----

function playDuel(person, matchId) {
  return new Promise((done) => {
    let last = null;
    let acting = false;
    async function move() {
      if (acting) return;
      acting = true;
      await sleep(between(2_000, 6_000));
      const { view, legal } = last;
      const wanted = legal.filter(({ type }) => !["concede", "offerDraw", "setAutoEndTurn", "sandbox", "emote"].includes(type));
      if (view.result === null && wanted.length > 0) {
        const body = wanted[Math.floor(Math.random() * wanted.length)];
        await socket.act("duel action", (nonce) => ({ type: "action", action: { playerId: view.viewer, ...body, nonce } }));
      }
      acting = false;
      if (last.legal.some(({ type }) => type !== "concede" && type !== "offerDraw")) move();
    }
    const socket = person.open(`/ws/match?matchId=${matchId}`, { matchId }, (frame) => {
      if (frame.type === "closed") return done();
      if (frame.type !== "view") return;
      last = frame;
      if (frame.view.result !== null && frame.view.result !== undefined) return socket.close();
      move();
    });
  });
}

async function dueler(person, on) {
  while (on()) {
    let match = null;
    try {
      match = (await person.api("POST", "/api/queue", { mode: "random" })).matchId;
    } catch (error) {
      if (error.status !== 409) refused(error.message);
    }
    while (match === null && on()) {
      await sleep(2_000);
      match = (await person.api("GET", "/api/auth/me")).currentMatchId;
    }
    if (match !== null) await playDuel(person, match);
    await sleep(1_000);
  }
}

// ---- What they wear (R9962000) ----

/** The frames that named a seat in cosmetics of its own, and those that named a card's. */
const worn = { seats: 0, cards: 0 };

function dressed(frame) {
  if (frame.type === "cardLoadouts") worn.cards += 1;
  if (frame.type === "loadouts" && frame.seats.some((seat) => seat.table === WORN.table && seat.starshipHull === WORN.starshipHull)) worn.seats += 1;
}

const WORN = { table: "table-astral", field: "field-aurora", cardBack: "card-back-nebula", starshipHull: "starship-hull-ark" };
const CARD_WEARS = { foil: "foil-galaxy", finish: "finish-starlit", border: "border-celestial" };

/** Every card of the mode, by the card its picks are held under (`look_of`). */
function cardsOfTheMode() {
  const read = (path) => JSON.parse(readFileSync(join(ROOT, path), "utf8"));
  const content = "crates/run/src/battlegrounds/content";
  const units = readdirSync(join(ROOT, content, "units")).map((file) => `${content}/units/${file}`);
  const defs = [`${content}/spells.json`, `${content}/backrow.json`, ...units].flatMap((path) => read(path).map((entry) => entry.def));
  const catalog = read("crates/cards/catalog.json");
  return [...new Set(defs.map((def) => catalog[def]?.lookOf ?? def))];
}

/** Everyone in `ids` owns and wears a cosmetic of every slot, on the account and on each card, and so does every ladder bot. */
function dressAll(psql, ids) {
  const list = (all) => `unnest('{${all.join(",")}}'::text[])`;
  const people = `unnest('{${ids.join(",")}}'::uuid[])`;
  const cards = cardsOfTheMode();
  // The mode's own cards, in no collection, nobody can own a cosmetic of.
  const ownable = `(select id from public.cards where id = any('{${cards.join(",")}}'::text[])) as held (card)`;
  const bot = {
    wardrobe: { account: Object.values(WORN), cards: cards.flatMap((cardId) => Object.values(CARD_WEARS).map((cosmeticId) => ({ cardId, cosmeticId }))) },
    account: { picks: WORN, fullArt: true },
    cards: cards.map((cardId) => ({ cardId, ...CARD_WEARS })),
    drawnAt: Date.now(),
  };
  psql([], `
    insert into public.account_cosmetics (profile_id, cosmetic_id)
      select who, what from ${people} as who, ${list(Object.values(WORN))} as what;
    insert into public.card_cosmetics (profile_id, card_id, cosmetic_id)
      select who, card, what from ${people} as who, ${ownable}, ${list(Object.values(CARD_WEARS))} as what;
    insert into public.card_cosmetic_picks (profile_id, card_id, foil, finish, border)
      select who, card, '${CARD_WEARS.foil}', '${CARD_WEARS.finish}', '${CARD_WEARS.border}' from ${people} as who, ${ownable};
    insert into public.player_settings (profile_id, groups)
      select who, '${JSON.stringify({ cosmetics: { at: 1, values: WORN } })}'::jsonb from ${people} as who;
    update public.bots set cosmetics = '${JSON.stringify(bot)}'::jsonb;
  `);
}

// ---- The run ----

/** Rounds the first games are rushed through before the measuring, so that the lobbies are at every stage of a game. */
const STAGES = [0, 2, 4, 6, 8, 10, 12];
/** By then boards are full, and nobody is out. */
const FLOODED_FROM = 8;

async function run(opts, undo) {
  const dir = mkdtempSync(join(tmpdir(), "jackioh-load-"));
  undo.push(() => rmSync(dir, { recursive: true, force: true }));
  const [http, database, delayed, auth] = [0, 1, 2, 3].map((at) => opts.port + at);
  const psql = await startPostgres(dir, database, undo);
  psql(["-f", join(ROOT, "crates/server/tests/db/bootstrap.sql")]);
  const proxy = new Worker(fileURLToPath(import.meta.url), { workerData: { from: delayed, to: database, ms: opts.dbMs } });
  undo.push(() => proxy.terminate());
  await new Promise((done) => proxy.once("message", done));
  const supabase = `https://localhost:${auth}`;
  const cert = startAuth(dir, auth, undo);

  const group = opts.cpu > 0 ? cpuGroup(opts.cpu, undo) : null;
  const log = join(dir, "server.log");
  const out = openSync(log, "w");
  const env = {
    PATH: process.env.PATH,
    // The database's delay as the server measures it, `db.round_trip`, is the one line of these it is asked for.
    RUST_LOG: "warn,jackioh_server::db::pg=info",
    PORT: String(http),
    DATABASE_URL: `postgres://postgres:postgres@127.0.0.1:${delayed}/jackioh`,
    SUPABASE_URL: supabase,
    SUPABASE_SECRET_KEY: "load-test",
    SUPABASE_JWT_SECRET: JWT_SECRET,
    SSL_CERT_FILE: cert,
    CODE_PEPPER: randomBytes(32).toString("hex"),
    ENGINE_SECRET_KEY: randomBytes(32).toString("base64"),
    PUBLIC_ORIGINS: "http://localhost",
    TRUSTED_PROXY_HOPS: "1",
    BATTLEGROUNDS: "on",
    LADDER_BOTS: opts.ladderBots,
    NODE_ENV: "production",
  };
  const enter = group === null ? "" : `echo $$ > ${group.procs}; `;
  const server = spawn("/bin/sh", ["-c", `${enter}exec "$0" release`, opts.server], { env, stdio: ["ignore", out, out] });
  undo.push(() => end(server, "SIGTERM"));
  const base = `127.0.0.1:${http}`;
  for (let tries = 0; ; tries += 1) {
    if (server.exitCode !== null || tries > 600) throw new Error(`the server did not start: ${readFileSync(log, "utf8").slice(-2000)}`);
    if (await fetch(`http://${base}/healthz`).then((answer) => answer.ok, () => false)) break;
    await sleep(500);
    // It has counted its CPUs by now, by which it chooses its threads.
    group?.limit(null);
  }
  psql(["-f", join(ROOT, "crates/server/tests/db/grants.sql")]);

  // A new database makes the day's three puzzles first, which a server in use has long done (R9092000).
  const dailies = () => Number(psql(["-c", "select count(*) from public.puzzles where kind = 'daily'"]));
  for (const until = Date.now() + 180_000; dailies() < 3 && Date.now() < until; ) await sleep(1_000);

  const flooders = opts.flood > 0 ? 8 : 0;
  const count = flooders + opts.ranked * 8 + opts.custom + opts.duels * 2;
  const ids = Array.from({ length: count }, () => randomUUID());
  const terms = /TERMS_VERSION: &str = "([^"]+)"/u.exec(readFileSync(join(ROOT, "crates/server/src/config.rs"), "utf8"))[1];
  const listed = `(select unnest('{${ids.join(",")}}'::uuid[]) as id) as people`;
  psql([], `
    insert into auth.users (id, email, email_confirmed_at) select id, id || '@example.test', now() from ${listed};
    insert into public.profiles (id, status) select id, 'pending' from ${listed} on conflict do nothing;
    insert into public.age_checks (profile_id, min_age) select id, 18 from ${listed};
    insert into public.terms_acceptances (profile_id, terms_version, source) select id, '${terms}', 'signup' from ${listed};
    update public.profiles set status = 'active' where id in (select id from ${listed});
  `);
  dressAll(psql, ids);
  const people = ids.map((id, at) => new Person(id, at + 1, base, `${supabase}/auth/v1`));

  let on = true;
  const going = () => on;
  const failed = (error) => refused(error.message);
  const rushTo = (at) => STAGES[at % STAGES.length];
  if (flooders > 0) floodedTable(people.splice(0, flooders), opts.flood, FLOODED_FROM).catch(failed);
  for (let at = 0; at < opts.ranked; at += 1) {
    rankedTable(people.splice(0, 8), rushTo(at), going).catch(failed);
    // So that the eight meet each other.
    await sleep(400);
  }
  for (let at = 0; at < opts.custom; at += 1) customTable(people.shift(), opts.strength, rushTo(at + 3), going).catch(failed);
  for (const person of people) dueler(person, going).catch(failed);

  const lobbies = opts.ranked + opts.custom + (flooders > 0 ? 1 : 0);
  const staged = () => Table.all.filter((table) => table.staged).length;
  for (const until = Date.now() + 150_000; staged() < lobbies && Date.now() < until; ) await sleep(500);
  if (lobbies === 0) await sleep(15_000);
  // A puzzle the server was making for its pool as the first game started is made to its end (R9576000).
  for (let tries = 0, last = usageOf(server.pid).cpu; tries < 30; tries += 1) {
    await sleep(2_000);
    const { cpu: at } = usageOf(server.pid);
    if (at - last < 1) break;
    last = at;
  }
  pace = opts.pace;
  group?.limit(opts.cpu);
  // The first moments under the cap still work off what the warm-up left.
  await sleep(5_000);
  const [from, cpu, held] = [performance.now(), usageOf(server.pid), group?.throttled()];
  const [started, ended] = [Table.all.length, finished().length];
  measuring = true;
  const shares = [];
  for (let last = cpu.cpu, left = opts.seconds; left > 0; left -= 10) {
    await sleep(Math.min(left, 10) * 1000);
    const { cpu: at } = usageOf(server.pid);
    shares.push(((at - last) / Math.min(left, 10)).toFixed(2));
    last = at;
  }
  measuring = false;
  const [spent, used, now] = [(performance.now() - from) / 1000, usageOf(server.pid), group?.throttled()];
  const live = psql(["-c", "select count(*) from public.battlegrounds_games where ended_at is null"]).trim();
  on = false;
  const rounds = finished();

  console.log(`\n${opts.ranked} ranked lobbies of 8 people, ${opts.custom} custom ones of 1 and 7 bots, ${opts.duels} duels, ${opts.flood > 0 ? `one lobby of 8 people pressing ${opts.flood} a second each, ` : ""}pace ${opts.pace}, ${Math.round(spent)} s`);
  console.log(`server: ${((used.cpu - cpu.cpu) / spent).toFixed(3)} CPU of ${opts.cpu || "all"}, ${used.mb} MB (most ${used.peakMb} MB); games live at the end: ${live}`);
  console.log(`CPU of each 10 s: ${shares.join(" ")}`);
  console.log(`games started ${Table.all.length - started}, ended ${rounds.length - ended}, of ${Math.round(rounds.reduce((sum, one) => sum + one, 0) / Math.max(1, rounds.length))} rounds on average`);
  if (group !== null) console.log(`held back in ${now.throttled - held.throttled} of ${now.periods - held.periods} periods of 100 ms`);
  table();
  if (refusals.size > 0) console.table(Object.fromEntries([...refusals].sort(([, a], [, b]) => b - a).slice(0, 15).map(([what, times]) => [what.slice(0, 140), { times }])));
  const lines = readFileSync(log, "utf8").split("\n");
  const delay = /"medianMs":([\d.]+)/u.exec(lines.find((line) => line.includes("db.round_trip")) ?? "")?.[1];
  console.log(`database: ${opts.dbMs} ms away and back, ${delay === undefined ? "not measured by the server" : `${Number(delay).toFixed(1)} ms by the server's own count`}`);
  const errors = lines.filter((line) => /"?level"?.*(ERROR|WARN)/u.test(line) || / (ERROR|WARN) /u.test(line));
  const kinds = new Map();
  for (const line of errors) {
    const event = /event"?[:=]\s*"?([\w.]+)/u.exec(line)?.[1] ?? line.slice(0, 120);
    kinds.set(event, (kinds.get(event) ?? 0) + 1);
  }
  if (kinds.size > 0) console.log("server log:", Object.fromEntries(kinds));
  console.log(`cosmetics: ${worn.seats} frames of the seats, ${worn.cards} of cards`);
  if (lobbies > 0 && (worn.seats === 0 || worn.cards === 0)) throw new Error("nobody was seen in the cosmetics they wear, so the run says nothing of them");
}

if (isMainThread) {
  main().then(
    () => process.exit(0),
    (error) => {
      console.error(error);
      process.exit(1);
    },
  );
} else {
  delayedTcp(workerData);
}
