//! `scripts/battlegrounds-daily.py`, which `.github/workflows/battlegrounds.yml` runs (#9956), on what a stand-in for
//! `gh` answers: which days it adds up, and what it does to its one issue.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json};

const HERE: &str = env!("CARGO_MANIFEST_DIR");
const BOT: &str = "github-actions[bot]";

struct World(PathBuf);

impl World {
    fn new(tag: &str, world: &Value) -> World {
        let dir = std::env::temp_dir().join(format!("jackioh-battlegrounds-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch dir");
        fs::write(dir.join("world.json"), world.to_string()).expect("the world");
        let gh = dir.join("gh");
        fs::copy(format!("{HERE}/tests/fixtures/battlegrounds-gh.py"), &gh).expect("a stand-in for gh");
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("it runs");
        World(dir)
    }

    fn run(&self, args: &[&str]) -> String {
        let path = std::env::var("PATH").unwrap_or_default();
        let run = Command::new("python3")
            .arg(format!("{HERE}/../../scripts/battlegrounds-daily.py"))
            .args(args)
            .env("PATH", format!("{}:{path}", self.0.display()))
            .env("GH_WORLD", &self.0)
            .output()
            .expect("python3 must be on PATH");
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        String::from_utf8(run.stdout).expect("text")
    }

    fn asked(&self) -> Vec<String> {
        let asked = fs::read_to_string(self.0.join("asked")).unwrap_or_default();
        asked.lines().map(String::from).collect()
    }
}

fn run(number: u32, day: &str, event: &str, repo: &str) -> Value {
    json!({
        "id": 1000 + number, "run_number": number, "created_at": format!("{day}T03:07:00Z"), "event": event,
        "head_branch": "main", "head_repository": { "full_name": repo },
    })
}

/// Run 9 and the runs before it, the newest first as GitHub lists them.
fn days() -> Value {
    json!({
        "runs": [
            run(9, "2026-12-30", "schedule", "o/r"),
            run(10, "2026-12-31", "schedule", "o/r"),
            run(8, "2026-12-29", "workflow_dispatch", "o/r"),
            run(7, "2026-12-29", "schedule", "O/R"),
            run(6, "2026-12-28", "pull_request", "o/r"),
            run(5, "2026-12-28", "schedule", "fork/r"),
            run(4, "2026-12-27", "schedule", "o/r"),
            run(3, "2026-12-26", "schedule", "o/r"),
            run(2, "2026-12-25", "schedule", "o/r"),
        ],
        "artifacts": {
            "1009": ["battlegrounds-tool", "battlegrounds-games-own", "battlegrounds-games-dealt"],
            "1010": ["battlegrounds-games-own", "battlegrounds-figures"],
            "1008": ["battlegrounds-trial-own", "battlegrounds-measured"],
            "1007": ["battlegrounds-games-own"],
            "1006": ["battlegrounds-games-own", "battlegrounds-figures"],
            "1005": ["battlegrounds-games-own", "battlegrounds-figures"],
            "1004": ["gone battlegrounds-games-own", "battlegrounds-figures"],
            "1003": ["battlegrounds-games-own", "battlegrounds-figures"],
            "1002": ["battlegrounds-games-own"],
        },
    })
}

#[test]
fn the_newest_days_of_main_are_added_and_the_oldest_left() {
    let world = World::new("days", &days());
    let out = world.0.join("held");
    let args = ["days", "--repo", "o/r", "--run", "1009", "--keep", "3", "--out"];
    world.run(&[&args[..], &[&out.display().to_string()]].concat());
    assert_eq!(
        world.asked(),
        [
            "download 1009 battlegrounds-games-own",
            "download 1009 battlegrounds-games-dealt",
            "download 1007 battlegrounds-games-own",
            "download 1004 battlegrounds-figures",
            "download 1003 battlegrounds-games-own",
        ]
    );
    let mut folders: Vec<_> = fs::read_dir(out.join("days"))
        .expect("the days")
        .map(|day| day.expect("a day").file_name().into_string().expect("text"))
        .collect();
    folders.sort();
    assert_eq!(folders, ["2026-12-26-3", "2026-12-29-7", "2026-12-30-9"]);
}

#[test]
fn a_measured_branch_takes_its_own_games_and_mains_figures() {
    let mut world = days();
    world["artifacts"]["1009"] = json!(["battlegrounds-trial-own"]);
    let world = World::new("trial", &world);
    let out = world.0.join("held").display().to_string();
    world.run(&[
        "days", "--repo", "o/r", "--run", "1009", "--keep", "3", "--trial", "--out", &out,
    ]);
    assert_eq!(
        world.asked(),
        [
            "download 1009 battlegrounds-trial-own",
            "download 1004 battlegrounds-figures"
        ]
    );
}

fn issue(state: &str, body: &str, closed_by: &str) -> Value {
    json!({
        "number": 7, "state": state, "body": body, "user": { "login": BOT }, "closed_by": { "login": closed_by },
    })
}

/// What the script says and asks for on `issues` when `outside` is out of line.
fn keep(tag: &str, issues: &[Value], outside: &[&str]) -> (String, Vec<String>) {
    let world = World::new(tag, &json!({ "issues": issues }));
    let [figures, text] = ["figures.json", "issue.md"].map(|name| world.0.join(name));
    let outside: Vec<Value> = outside.iter().map(|what| json!({ "what": what })).collect();
    fs::write(&figures, json!({ "outside": outside }).to_string()).expect("figures");
    fs::write(&text, "The day's text: $(touch hacked) `id`\n").expect("text");
    let [figures, text] = [figures, text].map(|path| path.display().to_string());
    let said = world.run(&["issue", "--repo", "o/r", "--figures", &figures, "--text", &text]);
    (said.trim().to_string(), world.asked())
}

/// The body the script writes for what is `outside`, as it asks GitHub for it.
fn body(outside: &str) -> String {
    json!(format!(
        "The day's text: $(touch hacked) `id`\n\n<!-- battlegrounds-daily: {outside} -->\n"
    ))
    .to_string()
}

#[test]
fn an_issue_is_opened_only_when_something_is_outside() {
    let (said, asked) = keep("clear", &[], &[]);
    assert!(
        said.starts_with("Nothing is outside") && asked.is_empty(),
        "{said} {asked:?}"
    );
    // Another's issue with the mark, and a workflow's without it, are not this one.
    let mut other = issue("open", "<!-- battlegrounds-daily: [] -->", BOT);
    other["user"]["login"] = json!("someone");
    let (said, asked) = keep("first", &[other, issue("open", "", BOT)], &["Unit --> A"]);
    assert_eq!(said, "Opened #9.");
    let [one] = asked.as_slice() else {
        panic!("{asked:?}")
    };
    let made: Value =
        serde_json::from_str(one.strip_prefix("POST issues ").expect("a new issue")).expect("JSON");
    assert_eq!(made["labels"], json!(["patch", "tracking"]));
    assert_eq!(made["body"].to_string(), body(r#"["Unit \u002d\u002d> A"]"#));
}

#[test]
fn the_one_issue_is_rewritten_closed_and_opened_again() {
    let open = issue("open", r#"<!-- battlegrounds-daily: ["Unit A"] -->"#, "");
    let patch = |rest: &str, outside: &str| format!(r#"PATCH issues/7 {{"body": {}{rest}}}"#, body(outside));
    let (said, asked) = keep("rewrite", std::slice::from_ref(&open), &["Unit B", "Unit A"]);
    assert_eq!(
        (said.as_str(), asked),
        ("Rewrote #7.", vec![patch("", r#"["Unit A", "Unit B"]"#)])
    );
    let (_, asked) = keep("close", &[open], &[]);
    assert_eq!(
        asked,
        [patch(r#", "state": "closed", "state_reason": "completed""#, "[]")]
    );
    let closed = |by| issue("closed", r#"<!-- battlegrounds-daily: ["Unit A"] -->"#, by);
    let (_, asked) = keep("still", &[closed(BOT)], &[]);
    assert!(asked.is_empty(), "{asked:?}");
    let (said, asked) = keep("again", &[closed(BOT)], &["Unit A"]);
    assert_eq!(
        (said.as_str(), asked),
        (
            "Opened #7 again.",
            vec![patch(r#", "state": "open""#, r#"["Unit A"]"#)]
        )
    );
    let (said, asked) = keep("person", &[closed("someone")], &["Unit A"]);
    assert!(
        said.contains("stays closed") && asked.is_empty(),
        "{said} {asked:?}"
    );
    let (said, _) = keep("news", &[closed("someone")], &["Unit A", "Unit B"]);
    assert_eq!(said, "Opened #7 again.");
}
