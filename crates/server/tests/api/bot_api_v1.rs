//! The Bot API's v1 contract (SPEC §9.14, The v1 surface; #7864, R7864000): the JSON Schema of every
//! `/api/bot/v1` route's request and answer and of every frame a bot's match socket carries, written to
//! `crates/server/tests/bot_api_v1.schema.json`. The facade's own types are read from the TypeScript ts-rs
//! writes for them (`apps/web/src/wire/generated/`, which CI's V20 step holds to the Rust); the engine's and the
//! server's types a frame carries (`PlayerView`, `ActionBody`, ...) are named, not spelled out: their shape is
//! their own contract (R7864000). The routes are held to `app::ROUTES`, and a change to the snapshot that is
//! not purely additive fails here, saying to add `/api/bot/v2` instead. `cargo jackioh bot-api openapi` writes
//! `apps/web/public/bot-api/v1/openapi.json` from this file.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use jackioh_server::api::http::AuthLevel;
use jackioh_server::app::ROUTES;

/// The snapshot, beside this binary's sources.
const SNAPSHOT: &str = "tests/bot_api_v1.schema.json";
/// Where ts-rs writes the shared crate's types.
const GENERATED: &str = "../../apps/web/src/wire/generated";
/// The version this snapshot promises.
const VERSION: &str = "v1";
/// The facade's prefix.
const PREFIX: &str = "/api/bot/v1/";

/// The types a route or frame names whose shape is another contract's (R7864000), each with whose.
const OPAQUE: &[(&str, &str)] = &[
    ("PlayerView", "The engine's `PlayerView` (SPEC §10.8): the seat's view, its own contract (SURFACE)."),
    ("ActionBody", "The engine's action union (SPEC §10.2); a bot sends one of `legal` back as it came."),
    ("CombatForecast", "The engine's combat forecast (R3477000)."),
    ("Aim", "The engine's aim (R738)."),
    ("MatchClocks", "The match's clocks (SPEC §9.5), as a person's client reads them."),
    ("SeatLoadout", "One seat's frozen loadout (R1834002), as a person's client reads it."),
    ("CardPicks", "One card's picks (R1834003), as a person's client reads them."),
    ("CardStamp", "One card's stamp (R3013002), as a person's client reads it."),
    ("GameEconomy", "What a result paid (#1657); never a bot's."),
    ("SeriesView", "A Conquest series as the person's `GET /api/series/:id` answers it (SPEC §9.5)."),
    ("ChallengeAnswer", "A challenge as the person's `POST /api/challenges` answers it (SPEC §9.5)."),
    ("QueueRequest", "The person's `POST /api/queue` body (SPEC §9.5)."),
    ("SeriesPick", "The person's `POST /api/series/:id/pick` body (SPEC §9.5)."),
    ("DeckInput", "The person's `PUT /api/decks/:id` body (SPEC §9.5), under the same deck rules."),
    ("TrioInput", "The person's `PUT /api/trios/:id` body (SPEC §9.5)."),
];

/// One route of the contract: its request body and its answer, each a TypeScript type the facade's types
/// spell, and its query's fields.
struct RouteSpec {
    method: &'static str,
    path: &'static str,
    query: &'static [(&'static str, &'static str)],
    request: Option<&'static str>,
    response: &'static str,
}

const fn route(
    method: &'static str,
    path: &'static str,
    request: Option<&'static str>,
    response: &'static str,
) -> RouteSpec {
    RouteSpec { method, path, query: &[], request, response }
}

const DECK_ID: Option<&str> = Some("{ deckId: string }");
const MATCH_OF: &str = "{ matchId: string | null, seriesId: string | null }";

/// Every route of the facade, and the public leaderboard a bot reads its place on.
const ROUTE_SPECS: &[RouteSpec] = &[
    route("GET", "/api/bot/v1/me", None, "BotApiMe"),
    route("GET", "/api/bot/v1/standing", None, "BotApiStanding"),
    route("GET", "/api/bot/v1/collection", None, "BotApiCollection"),
    route("GET", "/api/bot/v1/wallet", None, "BotApiWallet"),
    route("GET", "/api/bot/v1/quests", None, "BotApiQuests"),
    route("POST", "/api/bot/v1/quests/:questId/replace", None, "BotApiQuests"),
    route("GET", "/api/bot/v1/decks", None, "BotApiDecks"),
    route("PUT", "/api/bot/v1/decks/:id", Some("DeckInput"), "BotApiDeck"),
    route("GET", "/api/bot/v1/trios", None, "BotApiTrios"),
    route("PUT", "/api/bot/v1/trios/:id", Some("TrioInput"), "BotApiTrio"),
    route("POST", "/api/bot/v1/packs/open", Some("{ pack: string }"), "BotApiOpenedPack"),
    route("POST", "/api/bot/v1/qualify", DECK_ID, "BotApiQualifierMatch"),
    route("GET", "/api/bot/v1/qualify", None, "BotApiQualifier"),
    route("POST", "/api/bot/v1/arena/queue", DECK_ID, "BotApiArenaTicket"),
    route("GET", "/api/bot/v1/arena/queue", None, "BotApiArenaTicket"),
    route("DELETE", "/api/bot/v1/arena/queue", None, "BotApiArenaTicket"),
    route("GET", "/api/bot/v1/arena/rating", None, "BotApiArenaRating"),
    route("POST", "/api/bot/v1/ranked/queue", Some("QueueRequest"), "BotApiPeopleTicket"),
    route("DELETE", "/api/bot/v1/ranked/queue", None, "BotApiPeopleTicket"),
    route("POST", "/api/bot/v1/casual/queue", Some("QueueRequest"), "BotApiPeopleTicket"),
    route("DELETE", "/api/bot/v1/casual/queue", None, "BotApiPeopleTicket"),
    route("GET", "/api/bot/v1/queue", None, "BotApiPeopleTicket"),
    route("GET", "/api/bot/v1/match", None, MATCH_OF),
    RouteSpec {
        method: "GET",
        path: "/api/bot/v1/ranked",
        query: &[("ladder", "Ladder")],
        request: None,
        response: "BotApiRank",
    },
    route("GET", "/api/bot/v1/series/:id", None, "SeriesView"),
    route("POST", "/api/bot/v1/series/:id/pick", Some("SeriesPick"), "SeriesView"),
    route("POST", "/api/bot/v1/challenges", Some("{ friendId: string, mode: string }"), "ChallengeAnswer"),
    route("GET", "/api/arena/leaderboard", None, "ArenaLeaderboard"),
];

/// The public routes the contract holds beside the facade's.
const PUBLIC_ROUTES: &[&str] = &["/api/arena/leaderboard"];

/// Every frame the match socket sends a bot (`actor::protocol::ServerMessage`, `watchers` and the post-game
/// `PostGameFrame`s), by `type`.
const SERVER_FRAMES: &[(&str, &str)] = &[
    (
        "view",
        "{ view: PlayerView, legal: Array<ActionBody>, forecast?: CombatForecast, jloreCapped?: boolean, economy?: GameEconomy }",
    ),
    ("legal", "{ actions: Array<ActionBody> }"),
    ("ack", "{ nonce: string, seq: number }"),
    (
        "error",
        r#"{ code: "malformed" | "illegal_action" | "forbidden" | "rate_limited" | "match_over" | "internal", message: string, nonce?: string }"#,
    ),
    (
        "prompt",
        "{ forYou: boolean, pendingFor: PlayerId, choiceId?: string, kind?: PromptKind, deadline: number | null }",
    ),
    ("clock", "{ now: number, clocks: MatchClocks }"),
    (
        "portraits",
        "{ p1: PortraitId, p2: PortraitId, emotes: Array<EmoteId>, format: FormatPick, automated?: PerPlayer<boolean> }",
    ),
    ("loadouts", "{ p1: SeatLoadout, p2: SeatLoadout, automated?: PerPlayer<boolean> }"),
    ("cardLoadouts", "{ seat: PlayerId, cards: Array<CardPicks>, stamps?: Array<CardStamp> }"),
    ("emote", "{ from: PlayerId, emote: EmoteId }"),
    ("aim", "{ from: PlayerId, aim: Aim | null }"),
    ("choiceHover", "{ from: PlayerId, index: number | null }"),
    ("spectatorHand", "{ emotes: Array<EmoteId> }"),
    ("spectatorEmote", "{ watcher: string, emote: EmoteId }"),
    ("watchers", "{ count: number }"),
    (
        "rematch",
        "{ v: number, youOffered: number | null, opponentOffer: number | null, opponentHere: boolean, matchId: string | null, mode: RematchMode }",
    ),
    ("series", "{ v: number, series: SeriesView }"),
];

/// Every frame a bot may send (`actor::protocol::ClientMessage`), by `type`.
const CLIENT_FRAMES: &[(&str, &str)] = &[
    ("hello", "{ }"),
    ("action", "{ action: { nonce: string } & ActionBody }"),
    ("emote", "{ emote: EmoteId }"),
];

// ---- A reader for the TypeScript ts-rs writes ----

#[derive(Clone, Debug, PartialEq)]
enum Ty {
    Prim(&'static str),
    Str(String),
    Num(f64),
    Bool(bool),
    Obj(Vec<(String, bool, Ty)>),
    Mapped(Box<Ty>),
    Tuple(Vec<Ty>),
    Union(Vec<Ty>),
    Inter(Vec<Ty>),
    Ref(String, Vec<Ty>),
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Num(f64),
    P(char),
}

fn lex(src: &str) -> Vec<Tok> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
        } else if c == '/' && chars.get(at + 1) == Some(&'/') {
            while at < chars.len() && chars[at] != '\n' {
                at += 1;
            }
        } else if c == '/' && chars.get(at + 1) == Some(&'*') {
            at += 2;
            while at + 1 < chars.len() && !(chars[at] == '*' && chars[at + 1] == '/') {
                at += 1;
            }
            at += 2;
        } else if c == '"' {
            let mut text = String::new();
            at += 1;
            while at < chars.len() && chars[at] != '"' {
                if chars[at] == '\\' {
                    at += 1;
                }
                text.push(chars[at]);
                at += 1;
            }
            at += 1;
            out.push(Tok::Str(text));
        } else if c.is_ascii_digit() || (c == '-' && chars.get(at + 1).is_some_and(char::is_ascii_digit)) {
            let start = at;
            at += 1;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            let text: String = chars[start..at].iter().collect();
            out.push(Tok::Num(text.parse().unwrap_or_else(|_| panic!("a number: {text}"))));
        } else if c.is_alphanumeric() || c == '_' || c == '$' {
            let start = at;
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_' || chars[at] == '$') {
                at += 1;
            }
            out.push(Tok::Ident(chars[start..at].iter().collect()));
        } else {
            out.push(Tok::P(c));
            at += 1;
        }
    }
    out
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn new(src: &str) -> Self {
        Parser { toks: lex(src), at: 0 }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn next(&mut self) -> Tok {
        let tok = self.toks.get(self.at).cloned().unwrap_or_else(|| panic!("the type ended early"));
        self.at += 1;
        tok
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(&Tok::P(c)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, c: char) {
        let tok = self.next();
        assert_eq!(tok, Tok::P(c), "expected {c:?}");
    }

    fn ident(&mut self) -> String {
        match self.next() {
            Tok::Ident(name) => name,
            Tok::Str(name) => name,
            other => panic!("expected a name, found {other:?}"),
        }
    }

    fn ty(&mut self) -> Ty {
        self.eat('|');
        let mut alts = vec![self.inter()];
        while self.eat('|') {
            alts.push(self.inter());
        }
        if alts.len() == 1 { alts.remove(0) } else { Ty::Union(alts) }
    }

    fn inter(&mut self) -> Ty {
        let mut parts = vec![self.postfix()];
        while self.eat('&') {
            parts.push(self.postfix());
        }
        if parts.len() == 1 { parts.remove(0) } else { Ty::Inter(parts) }
    }

    fn postfix(&mut self) -> Ty {
        let mut ty = self.primary();
        while self.peek() == Some(&Tok::P('[')) && self.toks.get(self.at + 1) == Some(&Tok::P(']')) {
            self.at += 2;
            ty = Ty::Ref("Array".to_string(), vec![ty]);
        }
        ty
    }

    fn primary(&mut self) -> Ty {
        match self.next() {
            Tok::Str(text) => Ty::Str(text),
            Tok::Num(n) => Ty::Num(n),
            Tok::P('(') => {
                let ty = self.ty();
                self.expect(')');
                ty
            }
            Tok::P('[') => {
                let mut items = Vec::new();
                while !self.eat(']') {
                    items.push(self.ty());
                    self.eat(',');
                }
                Ty::Tuple(items)
            }
            Tok::P('{') => self.object(),
            Tok::Ident(name) => match name.as_str() {
                "string" => Ty::Prim("string"),
                "number" | "bigint" => Ty::Prim("number"),
                "boolean" => Ty::Prim("boolean"),
                "null" => Ty::Prim("null"),
                "unknown" | "any" => Ty::Prim("any"),
                "true" => Ty::Bool(true),
                "false" => Ty::Bool(false),
                _ => {
                    let mut args = Vec::new();
                    if self.eat('<') {
                        while !self.eat('>') {
                            args.push(self.ty());
                            self.eat(',');
                        }
                    }
                    Ty::Ref(name, args)
                }
            },
            other => panic!("unexpected {other:?}"),
        }
    }

    fn object(&mut self) -> Ty {
        let mut fields = Vec::new();
        loop {
            if self.eat('}') {
                return Ty::Obj(fields);
            }
            if self.eat('[') {
                // `{ [key in K]?: V }`, ts-rs's map.
                self.ident();
                self.ident();
                self.ty();
                self.expect(']');
                self.eat('?');
                self.expect(':');
                let value = self.ty();
                self.eat(',');
                self.eat(';');
                self.expect('}');
                return Ty::Mapped(Box::new(value));
            }
            let name = self.ident();
            let optional = self.eat('?');
            self.expect(':');
            fields.push((name, !optional, self.ty()));
            if !self.eat(',') {
                self.eat(';');
            }
        }
    }
}

/// One generated declaration: its generic parameters and its type.
fn declaration(name: &str) -> (Vec<String>, Ty) {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(GENERATED).join(format!("{name}.ts"));
    let src = fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let start = src
        .find(&format!("export type {name}"))
        .unwrap_or_else(|| panic!("{} declares no type {name}", file.display()));
    let mut parser = Parser::new(&src[start + "export type ".len()..]);
    assert_eq!(parser.ident(), name);
    let mut params = Vec::new();
    if parser.eat('<') {
        while !parser.eat('>') {
            params.push(parser.ident());
            parser.eat(',');
        }
    }
    parser.expect('=');
    (params, parser.ty())
}

/// Writes the schemas of what the contract names, collecting each named type once in `defs`.
struct Schemas {
    defs: Map<String, Value>,
}

impl Schemas {
    fn of_source(&mut self, src: &str) -> Value {
        let ty = Parser::new(src).ty();
        self.of(&ty, &[])
    }

    fn of(&mut self, ty: &Ty, bound: &[(String, Value)]) -> Value {
        match ty {
            Ty::Prim("any") => json!({}),
            Ty::Prim(kind) => json!({ "type": kind }),
            Ty::Str(text) => json!({ "const": text }),
            Ty::Num(n) => json!({ "const": n }),
            Ty::Bool(b) => json!({ "const": b }),
            Ty::Obj(fields) => {
                let mut properties = Map::new();
                let mut required = Vec::new();
                for (name, needed, field) in fields {
                    properties.insert(name.clone(), self.of(field, bound));
                    if *needed {
                        required.push(Value::String(name.clone()));
                    }
                }
                json!({ "type": "object", "properties": properties, "required": required })
            }
            Ty::Mapped(value) => json!({ "type": "object", "additionalProperties": self.of(value, bound) }),
            Ty::Tuple(items) => {
                let items: Vec<Value> = items.iter().map(|item| self.of(item, bound)).collect();
                json!({ "type": "array", "prefixItems": items, "minItems": items.len(), "maxItems": items.len() })
            }
            Ty::Union(alts) => {
                let alts: Vec<Value> = alts.iter().map(|alt| self.of(alt, bound)).collect();
                if alts.iter().all(|alt| alt.get("const").is_some_and(Value::is_string)) {
                    let values: Vec<Value> = alts.iter().map(|alt| alt["const"].clone()).collect();
                    json!({ "enum": values })
                } else {
                    json!({ "anyOf": alts })
                }
            }
            Ty::Inter(parts) => {
                let parts: Vec<Value> = parts.iter().map(|part| self.of(part, bound)).collect();
                json!({ "allOf": parts })
            }
            Ty::Ref(name, args) => self.reference(name, args, bound),
        }
    }

    fn reference(&mut self, name: &str, args: &[Ty], bound: &[(String, Value)]) -> Value {
        if let Some((_, schema)) = bound.iter().find(|(param, _)| param == name) {
            return schema.clone();
        }
        if name == "Array" {
            return json!({ "type": "array", "items": self.of(&args[0], bound) });
        }
        if name == "Record" {
            return json!({ "type": "object", "additionalProperties": self.of(&args[1], bound) });
        }
        let pointer = json!({ "$ref": format!("#/definitions/{name}") });
        if let Some((_, whose)) = OPAQUE.iter().find(|(opaque, _)| *opaque == name) {
            self.defs.insert(name.to_string(), json!({ "description": whose, "x-jackioh-opaque": true }));
            return pointer;
        }
        if self.defs.contains_key(name) {
            return pointer;
        }
        let (params, ty) = declaration(name);
        if !params.is_empty() {
            // A generic type is spelled out where it is used.
            let bound: Vec<(String, Value)> =
                params.into_iter().zip(args.iter().map(|arg| self.of(arg, bound))).collect();
            return self.of(&ty, &bound);
        }
        self.defs.insert(name.to_string(), json!({}));
        let schema = self.of(&ty, &[]);
        self.defs.insert(name.to_string(), schema);
        pointer
    }
}

fn scope_of(level: &AuthLevel) -> Option<&'static str> {
    match level {
        AuthLevel::Bot(scope) => Some(scope.as_str()),
        _ => None,
    }
}

/// The contract as the code stands.
fn build() -> Value {
    let mut schemas = Schemas { defs: Map::new() };
    let mut routes = Vec::new();
    for spec in ROUTE_SPECS {
        let level = ROUTES
            .iter()
            .find(|(method, path, _, _)| *method == spec.method && *path == spec.path)
            .map(|(_, _, level, _)| level)
            .unwrap_or_else(|| panic!("{} {} is no route of app::ROUTES", spec.method, spec.path));
        let mut query = Map::new();
        for (name, ty) in spec.query {
            query.insert((*name).to_string(), schemas.of_source(ty));
        }
        routes.push(json!({
            "method": spec.method,
            "path": spec.path,
            "scope": scope_of(level),
            "query": query,
            "request": spec.request.map(|ty| schemas.of_source(ty)),
            "response": schemas.of_source(spec.response),
        }));
    }
    let mut frames = |table: &[(&str, &str)]| -> Value {
        let mut out = Map::new();
        for (kind, ty) in table {
            out.insert((*kind).to_string(), schemas.of_source(ty));
        }
        Value::Object(out)
    };
    let server = frames(SERVER_FRAMES);
    let client = frames(CLIENT_FRAMES);
    json!({
        "version": VERSION,
        "socket": { "path": "/ws/match?matchId=<id>", "subprotocols": ["jackioh.v1", "jackioh.bot.v1.<the token in base64url>"] },
        "routes": routes,
        "frames": { "server": server, "client": client },
        "definitions": schemas.defs,
    })
}

// ---- The checker: does the new contract keep every promise the old one made ----

/// Which way a schema's values travel, which decides whether a new required field breaks a bot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// The server writes it, a bot reads it: a field may be added.
    ToBot,
    /// A bot writes it: only an optional field may be added.
    FromBot,
}

struct Pair<'a> {
    old: &'a Value,
    new: &'a Value,
}

fn resolve<'a>(schema: &'a Value, doc: &'a Value) -> (&'a Value, Option<String>) {
    let mut schema = schema;
    let mut name = None;
    while let Some(pointer) = schema.get("$ref").and_then(Value::as_str) {
        let key = pointer.trim_start_matches("#/definitions/");
        name = Some(key.to_string());
        schema = doc.get("definitions").and_then(|defs| defs.get(key)).unwrap_or(&Value::Null);
    }
    (schema, name)
}

/// The alternatives a schema accepts, flattened out of `anyOf` and `enum`.
fn alternatives<'a>(schema: &'a Value, doc: &'a Value) -> Vec<Value> {
    let (schema, _) = resolve(schema, doc);
    if let Some(alts) = schema.get("anyOf").and_then(Value::as_array) {
        return alts.iter().flat_map(|alt| alternatives(alt, doc)).collect();
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        return values.iter().map(|value| json!({ "const": value })).collect();
    }
    vec![schema.clone()]
}

fn kind_of(schema: &Value) -> Option<&str> {
    if let Some(value) = schema.get("const") {
        return Some(match value {
            Value::String(_) => "string",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            _ => "null",
        });
    }
    schema.get("type").and_then(Value::as_str)
}

struct Checker<'a> {
    docs: Pair<'a>,
    seen: BTreeSet<(String, bool)>,
    errors: Vec<String>,
}

impl Checker<'_> {
    fn check(&mut self, at: &str, old: &Value, new: &Value, way: Way) {
        let (old_resolved, old_name) = resolve(old, self.docs.old);
        let (new_resolved, new_name) = resolve(new, self.docs.new);
        if let Some(name) = &old_name {
            if !self.seen.insert((name.clone(), way == Way::ToBot)) {
                return;
            }
        }
        if old_resolved.get("x-jackioh-opaque").is_some() {
            if old_name != new_name || new_resolved.get("x-jackioh-opaque").is_none() {
                self.errors.push(format!(
                    "{at}: was {old_name:?}, another contract's type, and is now something else"
                ));
            }
            return;
        }
        if old_resolved.as_object().is_some_and(Map::is_empty) {
            return;
        }
        if let Some(parts) = old_resolved.get("allOf").and_then(Value::as_array) {
            let Some(new_parts) = new_resolved.get("allOf").and_then(Value::as_array) else {
                self.errors.push(format!("{at}: is no longer the same intersection"));
                return;
            };
            if parts.len() != new_parts.len() {
                self.errors.push(format!("{at}: is no longer the same intersection"));
                return;
            }
            for (index, (old_part, new_part)) in parts.iter().zip(new_parts).enumerate() {
                self.check(&format!("{at}&{index}"), old_part, new_part, way);
            }
            return;
        }
        let old_alts = alternatives(old_resolved, self.docs.old);
        let new_alts = alternatives(new_resolved, self.docs.new);
        if old_alts.len() == 1 && new_alts.len() == 1 {
            self.same_kind(at, &old_alts[0], &new_alts[0], way);
            return;
        }
        // Each value the old schema took, the new one still takes: widening keeps the promise.
        for old_alt in &old_alts {
            if old_alt.get("const").is_some() {
                let kept = new_alts.iter().any(|new_alt| {
                    new_alt.get("const") == old_alt.get("const")
                        || (new_alt.get("const").is_none() && kind_of(new_alt) == kind_of(old_alt))
                });
                if !kept {
                    self.errors.push(format!("{at}: no longer takes {}", describe(old_alt)));
                }
                continue;
            }
            let candidates: Vec<&Value> = new_alts
                .iter()
                .filter(|new_alt| new_alt.get("const").is_none() && kind_of(new_alt) == kind_of(old_alt))
                .collect();
            // A tagged union's variant is held to the new variant that keeps it, if one does, else to the
            // nearest one: each tried on its own, so one variant's fields are never held to another's.
            let mut best: Option<Checker<'_>> = None;
            for new_alt in candidates {
                let mut trial = Checker {
                    docs: Pair { old: self.docs.old, new: self.docs.new },
                    seen: self.seen.clone(),
                    errors: Vec::new(),
                };
                trial.same_kind(at, old_alt, new_alt, way);
                let better = best.as_ref().is_none_or(|kept| trial.errors.len() < kept.errors.len());
                if better {
                    let done = trial.errors.is_empty();
                    best = Some(trial);
                    if done {
                        break;
                    }
                }
            }
            match best {
                Some(trial) => {
                    self.seen = trial.seen;
                    self.errors.extend(trial.errors);
                }
                None => self.errors.push(format!("{at}: no longer takes {}", describe(old_alt))),
            }
        }
    }

    fn same_kind(&mut self, at: &str, old: &Value, new: &Value, way: Way) {
        let (old, _) = resolve(old, self.docs.old);
        let (new, _) = resolve(new, self.docs.new);
        if old.get("const").is_some() {
            if new.get("const") != old.get("const")
                && (new.get("const").is_some() || kind_of(new) != kind_of(old))
            {
                self.errors.push(format!("{at}: no longer takes {}", describe(old)));
            }
            return;
        }
        if kind_of(old) != kind_of(new) {
            self.errors.push(format!("{at}: was {}, now {}", describe(old), describe(new)));
            return;
        }
        match kind_of(old) {
            Some("object") => self.object(at, old, new, way),
            Some("array") => {
                if let (Some(old_items), Some(new_items)) = (old.get("items"), new.get("items")) {
                    self.check(&format!("{at}[]"), old_items, new_items, way);
                }
                if let (Some(old_items), Some(new_items)) = (
                    old.get("prefixItems").and_then(Value::as_array),
                    new.get("prefixItems").and_then(Value::as_array),
                ) {
                    if old_items.len() != new_items.len() {
                        self.errors.push(format!("{at}: a tuple changed its length"));
                    }
                    for (index, (o, n)) in old_items.iter().zip(new_items).enumerate() {
                        self.check(&format!("{at}[{index}]"), o, n, way);
                    }
                }
            }
            _ => {}
        }
    }

    fn object(&mut self, at: &str, old: &Value, new: &Value, way: Way) {
        if let (Some(o), Some(n)) = (old.get("additionalProperties"), new.get("additionalProperties")) {
            self.check(&format!("{at}{{*}}"), o, n, way);
        } else if old.get("additionalProperties").is_some() != new.get("additionalProperties").is_some() {
            self.errors.push(format!("{at}: changed between a map and a record"));
        }
        let empty = Map::new();
        let old_props = old.get("properties").and_then(Value::as_object).unwrap_or(&empty);
        let new_props = new.get("properties").and_then(Value::as_object).unwrap_or(&empty);
        let required = |schema: &Value, key: &str| {
            schema
                .get("required")
                .and_then(Value::as_array)
                .is_some_and(|list| list.iter().any(|item| item == key))
        };
        for (key, old_field) in old_props {
            let field = format!("{at}.{key}");
            let Some(new_field) = new_props.get(key) else {
                self.errors.push(format!("{field}: removed"));
                continue;
            };
            match way {
                Way::ToBot if required(old, key) && !required(new, key) => {
                    self.errors.push(format!("{field}: was always sent and now may be left out"));
                }
                Way::FromBot if !required(old, key) && required(new, key) => {
                    self.errors.push(format!("{field}: was optional for a bot to send and is now required"));
                }
                _ => {}
            }
            self.check(&field, old_field, new_field, way);
        }
        for key in new_props.keys().filter(|key| !old_props.contains_key(*key)) {
            if way == Way::FromBot && required(new, key) {
                self.errors.push(format!("{at}.{key}: a new field a bot must send"));
            }
        }
    }
}

fn describe(schema: &Value) -> String {
    if let Some(value) = schema.get("const") {
        return value.to_string();
    }
    kind_of(schema).unwrap_or("something").to_string()
}

/// Every promise `old` made that `new` breaks; none when the change only adds.
fn breaks(old: &Value, new: &Value) -> Vec<String> {
    let mut checker = Checker { docs: Pair { old, new }, seen: BTreeSet::new(), errors: Vec::new() };
    let empty = Vec::new();
    let new_routes = new["routes"].as_array().unwrap_or(&empty);
    for old_route in old["routes"].as_array().unwrap_or(&empty) {
        let name = format!(
            "{} {}",
            old_route["method"].as_str().unwrap_or(""),
            old_route["path"].as_str().unwrap_or("")
        );
        let Some(new_route) = new_routes
            .iter()
            .find(|route| route["method"] == old_route["method"] && route["path"] == old_route["path"])
        else {
            checker.errors.push(format!("{name}: removed"));
            continue;
        };
        if old_route["scope"] != new_route["scope"] {
            checker.errors.push(format!("{name}: its scope changed"));
        }
        if !old_route["request"].is_null() {
            if new_route["request"].is_null() {
                checker.errors.push(format!("{name}: no longer takes a body"));
            } else {
                checker.check(
                    &format!("{name} request"),
                    &old_route["request"],
                    &new_route["request"],
                    Way::FromBot,
                );
            }
        } else if !new_route["request"].is_null() {
            checker.errors.push(format!("{name}: now needs a body"));
        }
        checker.check(
            &format!("{name} response"),
            &old_route["response"],
            &new_route["response"],
            Way::ToBot,
        );
        let empty_map = Map::new();
        let new_query = new_route["query"].as_object().unwrap_or(&empty_map);
        for (key, old_field) in old_route["query"].as_object().unwrap_or(&empty_map) {
            match new_query.get(key) {
                Some(new_field) => {
                    checker.check(&format!("{name} ?{key}"), old_field, new_field, Way::FromBot)
                }
                None => checker.errors.push(format!("{name} ?{key}: removed")),
            }
        }
    }
    for (side, way) in [("server", Way::ToBot), ("client", Way::FromBot)] {
        let empty_map = Map::new();
        let new_frames = new["frames"][side].as_object().unwrap_or(&empty_map);
        for (kind, old_frame) in old["frames"][side].as_object().unwrap_or(&empty_map) {
            match new_frames.get(kind) {
                Some(new_frame) => checker.check(&format!("{side} frame {kind}"), old_frame, new_frame, way),
                None => checker.errors.push(format!("{side} frame {kind}: removed")),
            }
        }
    }
    if old["socket"] != new["socket"] {
        checker.errors.push("the socket's path or subprotocols changed".to_string());
    }
    checker.errors
}

/// The failure a breaking change gets (tracker #7857: "A breaking change becomes `/v2`").
fn breaking_message(errors: &[String]) -> String {
    format!(
        "this change to the Bot API's v1 contract is not purely additive:\n  - {}\nA breaking change becomes /api/bot/v2 \
         (SPEC §9.14, R7864000): add the v2 routes beside v1 and leave {SNAPSHOT} as v1 promised it, rather than \
         rewriting it. Adding a route, an optional field or a value only grows the snapshot.",
        errors.join("\n  - ")
    )
}

// ---- A validator, for the end-to-end tests' frames and answers ----

/// Whether `value` fits `schema` in `doc`; an opaque type takes anything.
pub fn fits(doc: &Value, schema: &Value, value: &Value) -> Result<(), String> {
    let (schema, name) = resolve(schema, doc);
    if schema.get("x-jackioh-opaque").is_some() {
        return Ok(());
    }
    if let Some(parts) = schema.get("allOf").and_then(Value::as_array) {
        return parts.iter().try_for_each(|part| fits(doc, part, value));
    }
    if let Some(alts) = schema.get("anyOf").and_then(Value::as_array) {
        return if alts.iter().any(|alt| fits(doc, alt, value).is_ok()) {
            Ok(())
        } else {
            Err(format!("{value} fits none of {name:?}'s alternatives"))
        };
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        return if values.contains(value) { Ok(()) } else { Err(format!("{value} is none of {values:?}")) };
    }
    if let Some(want) = schema.get("const") {
        return if want == value { Ok(()) } else { Err(format!("{value} is not {want}")) };
    }
    match (schema.get("type").and_then(Value::as_str), value) {
        (None, _) => Ok(()),
        (Some("string"), Value::String(_))
        | (Some("number"), Value::Number(_))
        | (Some("boolean"), Value::Bool(_))
        | (Some("null"), Value::Null) => Ok(()),
        (Some("array"), Value::Array(items)) => {
            if let Some(item) = schema.get("items") {
                for each in items {
                    fits(doc, item, each)?;
                }
            }
            Ok(())
        }
        (Some("object"), Value::Object(fields)) => {
            for key in schema.get("required").and_then(Value::as_array).into_iter().flatten() {
                let key = key.as_str().unwrap_or_default();
                if !fields.contains_key(key) {
                    return Err(format!("{name:?} lacks {key}: {value}"));
                }
            }
            let empty = Map::new();
            let props = schema.get("properties").and_then(Value::as_object).unwrap_or(&empty);
            for (key, field) in fields {
                if let Some(field_schema) = props.get(key).or_else(|| schema.get("additionalProperties")) {
                    fits(doc, field_schema, field).map_err(|error| format!("{key}: {error}"))?;
                }
            }
            Ok(())
        }
        (Some(want), _) => Err(format!("{value} is no {want} ({name:?})")),
    }
}

/// The committed snapshot.
pub fn snapshot() -> Value {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(SNAPSHOT);
    serde_json::from_str(
        &fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display())),
    )
    .expect("the snapshot is JSON")
}

#[test]
fn r7864000_the_v1_snapshot_only_grows_and_says_to_add_v2_otherwise() {
    let now = build();
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(SNAPSHOT);
    let written = format!("{}\n", serde_json::to_string_pretty(&now).expect("the snapshot serializes"));
    let Ok(committed) = fs::read_to_string(&file) else {
        fs::write(&file, &written).expect("the snapshot is written");
        panic!("wrote {SNAPSHOT}, the first v1 snapshot: commit it");
    };
    let old: Value = serde_json::from_str(&committed).expect("the committed snapshot is JSON");
    let errors = breaks(&old, &now);
    assert!(errors.is_empty(), "{}", breaking_message(&errors));
    if committed != written {
        fs::write(&file, &written).expect("the snapshot is written");
        panic!("the v1 contract grew, purely additively: rewrote {SNAPSHOT}; commit it");
    }
}

#[test]
fn r7864000_the_snapshot_names_every_route_of_the_facade_with_its_scope() {
    let facade: BTreeSet<(String, String, Option<&str>)> = ROUTES
        .iter()
        .filter(|(_, path, _, _)| path.starts_with(PREFIX) || PUBLIC_ROUTES.contains(path))
        .map(|(method, path, level, _)| ((*method).to_string(), (*path).to_string(), scope_of(level)))
        .collect();
    let snap = build();
    let listed: BTreeSet<(String, String, Option<&str>)> = snap["routes"]
        .as_array()
        .expect("routes")
        .iter()
        .map(|route| {
            (
                route["method"].as_str().unwrap_or_default().to_string(),
                route["path"].as_str().unwrap_or_default().to_string(),
                route["scope"].as_str().and_then(|scope| {
                    jackioh_shared::bot_api::BotScope::ALL
                        .iter()
                        .map(|known| known.as_str())
                        .find(|known| *known == scope)
                }),
            )
        })
        .collect();
    assert_eq!(
        listed, facade,
        "ROUTE_SPECS lists every /api/bot/v1 route of app::ROUTES, with its scope, and no other"
    );
    for (_, path, scope) in &listed {
        assert_eq!(
            scope.is_none(),
            PUBLIC_ROUTES.contains(&path.as_str()),
            "{path}: a facade route has a scope"
        );
    }
}

/// A one-route contract whose answer is `response` (TypeScript over the definitions given), for the checker's tests.
fn tiny(response: &str, request: Option<&str>, defs: &[(&str, Value)]) -> Value {
    let mut schemas = Schemas { defs: Map::new() };
    for (name, schema) in defs {
        schemas.defs.insert((*name).to_string(), schema.clone());
    }
    let route = json!({
        "method": "GET",
        "path": "/api/bot/v1/thing",
        "scope": "account:read",
        "query": {},
        "request": request.map(|ty| schemas.of_source(ty)),
        "response": schemas.of_source(response),
    });
    json!({ "version": VERSION, "routes": [route], "frames": { "server": {}, "client": {} }, "definitions": schemas.defs })
}

#[test]
fn r7864000_the_checker_fails_a_removed_field_and_says_to_add_v2() {
    let old = tiny("{ id: string, name: string }", None, &[]);
    let new = tiny("{ id: string }", None, &[]);
    let errors = breaks(&old, &new);
    assert_eq!(errors, vec!["GET /api/bot/v1/thing response.name: removed".to_string()]);
    assert!(breaking_message(&errors).contains("/api/bot/v2"), "{}", breaking_message(&errors));
    // Renamed is removed and added.
    let renamed = tiny("{ id: string, title: string }", None, &[]);
    assert_eq!(breaks(&old, &renamed), vec!["GET /api/bot/v1/thing response.name: removed".to_string()]);
}

#[test]
fn r7864000_the_checker_passes_an_added_optional_field_and_an_added_answer_field() {
    let old = tiny("{ id: string }", Some("{ deckId: string }"), &[]);
    let added =
        tiny("{ id: string, note?: string, games: number }", Some("{ deckId: string, seed?: number }"), &[]);
    assert_eq!(breaks(&old, &added), Vec::<String>::new());
    // A bot must never be made to send a field it did not know.
    let demanded = tiny("{ id: string }", Some("{ deckId: string, seed: number }"), &[]);
    assert_eq!(
        breaks(&old, &demanded),
        vec!["GET /api/bot/v1/thing request.seed: a new field a bot must send".to_string()]
    );
}

#[test]
fn r7864000_the_checker_fails_a_narrowed_enum_a_changed_type_and_a_dropped_route_and_takes_a_widened_one() {
    let old = tiny(r#"{ standing: "good" | "watch", count: number, at: number | null }"#, None, &[]);
    let narrowed = tiny(r#"{ standing: "good", count: number, at: number | null }"#, None, &[]);
    assert_eq!(
        breaks(&old, &narrowed),
        vec![r#"GET /api/bot/v1/thing response.standing: no longer takes "watch""#.to_string()]
    );
    let retyped = tiny(r#"{ standing: "good" | "watch", count: string, at: number | null }"#, None, &[]);
    assert_eq!(
        breaks(&old, &retyped),
        vec!["GET /api/bot/v1/thing response.count: was number, now string".to_string()]
    );
    let nulled = tiny(r#"{ standing: "good" | "watch", count: number, at: number }"#, None, &[]);
    assert_eq!(
        breaks(&old, &nulled),
        vec!["GET /api/bot/v1/thing response.at: no longer takes null".to_string()]
    );
    let widened =
        tiny(r#"{ standing: "good" | "watch" | "throttled", count: number, at: number | null }"#, None, &[]);
    assert_eq!(breaks(&old, &widened), Vec::<String>::new());
    let mut dropped = old.clone();
    dropped["routes"] = json!([]);
    assert_eq!(breaks(&old, &dropped), vec!["GET /api/bot/v1/thing: removed".to_string()]);
}

#[test]
fn r7864000_the_checker_holds_each_variant_of_a_tagged_union_to_its_own() {
    let old = tiny(
        r#"{ grant: { kind: "card" } | { kind: "bars", rarity: string } | { kind: "cosmetic", id: string, below?: string } }"#,
        None,
        &[],
    );
    let reordered = tiny(
        r#"{ grant: { kind: "cosmetic", id: string, below?: string, at?: number } | { kind: "card" } | { kind: "bars", rarity: string } | { kind: "dust" } }"#,
        None,
        &[],
    );
    assert_eq!(breaks(&old, &reordered), Vec::<String>::new());
    let thinned = tiny(
        r#"{ grant: { kind: "card" } | { kind: "bars", rarity: string } | { kind: "cosmetic", below?: string } }"#,
        None,
        &[],
    );
    assert_eq!(breaks(&old, &thinned), vec!["GET /api/bot/v1/thing response.grant.id: removed".to_string()]);
}

#[test]
fn r7864000_the_checker_follows_named_types_and_holds_an_opaque_one_by_name() {
    let thing = |fields: &str| json!({ "type": "object", "properties": serde_json::from_str::<Value>(fields).expect("json"), "required": ["id"] });
    let opaque = json!({ "description": "the engine's", "x-jackioh-opaque": true });
    let old = tiny(
        "{ thing: Thing, view: PlayerView }",
        None,
        &[
            ("Thing", thing(r#"{"id":{"type":"string"},"n":{"type":"number"}}"#)),
            ("PlayerView", opaque.clone()),
        ],
    );
    let lost = tiny(
        "{ thing: Thing, view: PlayerView }",
        None,
        &[("Thing", thing(r#"{"id":{"type":"string"}}"#)), ("PlayerView", opaque)],
    );
    assert_eq!(breaks(&old, &lost), vec!["GET /api/bot/v1/thing response.thing.n: removed".to_string()]);
    let unwrapped = tiny(
        "{ thing: Thing, view: string }",
        None,
        &[("Thing", thing(r#"{"id":{"type":"string"},"n":{"type":"number"}}"#))],
    );
    assert_eq!(breaks(&old, &unwrapped).len(), 1, "{:?}", breaks(&old, &unwrapped));
}

#[test]
fn r7864000_the_validator_holds_a_frame_to_its_schema() {
    let snap = build();
    let ack = &snap["frames"]["server"]["ack"];
    assert_eq!(fits(&snap, ack, &json!({ "type": "ack", "nonce": "n1", "seq": 3 })), Ok(()));
    assert!(fits(&snap, ack, &json!({ "type": "ack", "seq": 3 })).is_err());
    let error = &snap["frames"]["server"]["error"];
    assert_eq!(fits(&snap, error, &json!({ "code": "rate_limited", "message": "slow down" })), Ok(()));
    assert!(fits(&snap, error, &json!({ "code": "slow", "message": "slow down" })).is_err());
}
