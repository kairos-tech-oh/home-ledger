//! `hl serve`: hl over HTTP, for a phone on the same tailnet.
//!
//! It listens on this machine alone and is reached through `tailscale serve`,
//! which puts it on the tailnet over HTTPS and names the person asking in
//! `Tailscale-User-Login`. Only the logins given with `--allow` are answered.
//! A request without the `X-Home-Ledger` header is refused too: a browser only
//! sends a custom header after asking first, which this never answers, so a
//! page on another site cannot run a command from the phone's browser.
//!
//! Anything able to reach this machine's loopback address can send those
//! headers itself, so two more checks stand in front of them: the request
//! must name this server as its `Host` (a page that has rebound its own name
//! to 127.0.0.1 names itself), and an empty login is never one of the
//! allowed ones.
//!
//! Each command runs as its own `hl`, exactly as typed in a terminal, so its
//! figures, rules and history are the command line's own. Only the commands
//! listed here are answered: setting up the machine, keys and anything that
//! reads a file here are for a terminal on the machine itself, and so is any
//! command added later until it is listed.

use std::io::Read as _;
use std::process::{Command, ExitCode, Stdio};

const PAGE: &str = include_str!("serve.html");

/// The longest command line accepted. A typed one is a few dozen bytes.
const MAX_BODY: u64 = 16 * 1024;

/// Top-level commands answered over the network, with their aliases. Each
/// reads the ledger or makes an ordinary edit through its rules.
const ALLOWED: &[&str] = &[
    "help",
    "status",
    "sync",
    "summary",
    "accounts",
    "account",
    "buckets",
    "bucket",
    "budget",
    "income",
    "goals",
    "wishes",
    "wishlist",
    "holdings",
    "retirement",
    "statements",
    "statement",
    "draws",
    "draw",
    "spending",
    "plan",
    "history",
    "export",
    "payday",
    "trade",
    "prices",
    "snapshot",
    "bank",
];

/// `hl bank` actions answered: not those that ask for secrets, open a
/// browser or end a connection.
const ALLOWED_BANK: &[&str] = &["link", "fetch", "balances"];

/// The logins to answer: blank entries, as an empty `HL_SERVE_ALLOW=` or a
/// trailing comma give, are dropped, since a blank login would answer a
/// request that names nobody.
pub fn logins(allow: &[String]) -> Vec<String> {
    allow
        .iter()
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect()
}

pub fn run(port: u16, allow: &[String], hosts: &[String]) -> ExitCode {
    let allow = logins(allow);
    if allow.is_empty() {
        eprintln!(
            "hl serve: no Tailscale login to answer; give one with --allow or HL_SERVE_ALLOW"
        );
        return ExitCode::from(2);
    }
    let hosts: Vec<String> = hosts
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect();
    let server = match tiny_http::Server::http(("127.0.0.1", port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("hl serve: could not listen on 127.0.0.1:{port}: {e}");
            return ExitCode::from(1);
        }
    };
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("hl serve: {e}");
            return ExitCode::from(1);
        }
    };
    eprintln!(
        "hl serve: on 127.0.0.1:{port} for {}; put it on the tailnet with `tailscale serve --bg {port}`",
        allow.join(", ")
    );

    for mut request in server.incoming_requests() {
        let answer = answer(&mut request, &exe, &allow, port, &hosts);
        let _ = request.respond(answer);
    }
    ExitCode::SUCCESS
}

type Reply = tiny_http::Response<std::io::Cursor<Vec<u8>>>;

fn answer(
    request: &mut tiny_http::Request,
    exe: &std::path::Path,
    allow: &[String],
    port: u16,
    hosts: &[String],
) -> Reply {
    use tiny_http::Method;
    let path = request.url().split('?').next().unwrap_or("").to_string();
    if !host_ok(header(request, "Host"), port, hosts) {
        return text(421, "this server does not answer for that host");
    }
    match (request.method(), path.as_str()) {
        (Method::Get, "/healthz") => text(200, "ok"),
        (Method::Get, "/") => {
            if let Err(r) = who(request, allow) {
                return r;
            }
            reply(200, PAGE, "text/html; charset=utf-8")
        }
        (Method::Post, "/api/run") => {
            if let Err(r) = who(request, allow) {
                return r;
            }
            if header(request, "X-Home-Ledger").is_none() {
                return text(403, "missing the X-Home-Ledger header");
            }
            if request.body_length().is_some_and(|n| n as u64 > MAX_BODY) {
                return text(413, "that command is too long");
            }
            let mut body = String::new();
            let read = request
                .as_reader()
                .take(MAX_BODY + 1)
                .read_to_string(&mut body);
            if read.is_err() {
                return text(400, "the command must be text");
            }
            if body.len() as u64 > MAX_BODY {
                return text(413, "that command is too long");
            }
            let json = header(request, "Accept").is_some_and(|a| a.contains("application/json"));
            let args = match words(&body).and_then(|a| allowed(a).map_err(String::from)) {
                Ok(a) => a,
                Err(e) if json => {
                    return reply(400, &ran(2, "", &e), "application/json");
                }
                Err(e) => return text(400, &e),
            };
            let (code, out, err) = hl(exe, &args);
            if json {
                return reply(200, &ran(code, &out, &err), "application/json");
            }
            let mut r = text(200, &format!("{out}{err}"));
            if let Ok(h) = tiny_http::Header::from_bytes("X-Exit-Code", code.to_string()) {
                r.add_header(h);
            }
            r
        }
        _ => text(404, "not found"),
    }
}

/// Whether the request names this server: the loopback address it listens
/// on, a tailnet name under `.ts.net` as `tailscale serve` passes on, or a
/// name given with `--host`. A web page that has pointed its own name at
/// 127.0.0.1 sends that name, and is refused here.
pub fn host_ok(host: Option<&str>, port: u16, extra: &[String]) -> bool {
    let Some(host) = host.map(|h| h.trim().to_ascii_lowercase()) else {
        return false;
    };
    // Split off the port, minding an IPv6 literal's own colons: [::1]:8787.
    let (name, given) = match host.rsplit_once(':') {
        Some((name, p)) if !p.contains(']') => (name, Some(p)),
        _ => (host.as_str(), None),
    };
    if matches!(name, "127.0.0.1" | "localhost" | "[::1]") {
        // Loopback only on this server's own port: a page served on another
        // local port is a different origin, not this server.
        return given == Some(port.to_string().as_str());
    }
    let tailnet = name.len() > ".ts.net".len()
        && name.ends_with(".ts.net")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    tailnet || extra.iter().any(|h| h == name)
}

/// The tailnet login asking, when it is one of the allowed ones. A blank
/// login is never allowed, whatever the list holds.
fn who(request: &tiny_http::Request, allow: &[String]) -> Result<(), Reply> {
    match header(request, "Tailscale-User-Login").map(str::trim) {
        Some("") => Err(text(403, "this login is not allowed")),
        Some(login)
            if allow
                .iter()
                .any(|a| !a.is_empty() && a.eq_ignore_ascii_case(login)) =>
        {
            Ok(())
        }
        Some(_) => Err(text(403, "this login is not allowed")),
        None => Err(text(403, "reach this through `tailscale serve`")),
    }
}

fn header<'a>(request: &'a tiny_http::Request, name: &str) -> Option<&'a str> {
    request
        .headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str())
}

/// Runs one command as its own hl, labelled in the history as from the phone.
fn hl(exe: &std::path::Path, args: &[String]) -> (i32, String, String) {
    let mut command = Command::new(exe);
    if !args.iter().any(|a| a == "--via" || a.starts_with("--via=")) {
        command.args(["--via", "phone"]);
    }
    match command
        .args(args)
        .stdin(Stdio::null())
        .env("NO_COLOR", "1")
        .output()
    {
        Ok(o) => (
            o.status.code().unwrap_or(1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        ),
        Err(e) => (1, String::new(), format!("could not run hl: {e}\n")),
    }
}

fn ran(code: i32, out: &str, err: &str) -> String {
    serde_json::json!({ "exit": code, "out": out, "err": err }).to_string()
}

fn reply(status: u16, body: &str, kind: &str) -> Reply {
    let mut r = tiny_http::Response::from_data(body.as_bytes().to_vec()).with_status_code(status);
    if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", kind) {
        r.add_header(h);
    }
    if let Ok(h) = tiny_http::Header::from_bytes("Cache-Control", "no-store") {
        r.add_header(h);
    }
    r
}

fn text(status: u16, body: &str) -> Reply {
    reply(status, body, "text/plain; charset=utf-8")
}

/// A command line split as a shell would: on spaces, with quotes keeping a
/// phrase together. A leading `hl` is dropped, so either form can be typed.
pub fn words(line: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = line.trim().chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => match chars.next() {
                Some(next) => word.push(next),
                None => return Err("the command ends in a lone \\".into()),
            },
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            (None, c) => {
                word.push(c);
                started = true;
            }
        }
    }
    if quote.is_some() {
        return Err("a quote is never closed".into());
    }
    if started {
        words.push(word);
    }
    if words.first().is_some_and(|w| w == "hl" || w == "ledger") {
        words.remove(0);
    }
    if words.is_empty() {
        return Err("type a command, such as `summary`".into());
    }
    Ok(words)
}

/// The words, when they name a command answered over the network.
pub fn allowed(words: Vec<String>) -> Result<Vec<String>, &'static str> {
    const ELSEWHERE: &str = "that is for a terminal on the machine itself";
    // The global options can come first; --via takes a value. Anything after
    // `--` is positional to clap, so it is to this too.
    let mut positional = Vec::new();
    let mut rest = words.iter();
    let mut options_done = false;
    while let Some(w) = rest.next() {
        if options_done {
            positional.push(w.as_str());
        } else if w == "--" {
            options_done = true;
        } else if w == "--via" {
            rest.next();
        } else if !w.starts_with('-') {
            positional.push(w.as_str());
        }
    }
    match positional.as_slice() {
        // `hl --help`, `hl --version`, or only flags: clap answers those.
        [] => Ok(words),
        [first, ..] if !ALLOWED.contains(first) => Err(ELSEWHERE),
        ["bank", action, ..] if !ALLOWED_BANK.contains(action) => Err(ELSEWHERE),
        // A statement import reads a file named on this machine unless it
        // fetches from the bank; clap refuses a file alongside --from-bank.
        ["statement" | "statements", "import", ..] if !words.iter().any(|w| w == "--from-bank") => {
            Err("over the network, a statement imports only --from-bank")
        }
        _ => Ok(words),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(line: &str) -> Vec<String> {
        words(line).unwrap()
    }

    #[test]
    fn splits_like_a_shell() {
        assert_eq!(w("buckets"), ["buckets"]);
        assert_eq!(
            w("  hl bucket spend Groceries 52.10  "),
            ["bucket", "spend", "Groceries", "52.10"]
        );
        assert_eq!(
            w(r#"bucket spend "Kids Fun" 20 --note 'zoo day'"#),
            ["bucket", "spend", "Kids Fun", "20", "--note", "zoo day"]
        );
        assert_eq!(w(r#"bucket add X 1 --note "say \"hi\"""#)[5], r#"say "hi""#);
        assert_eq!(w(r#"bucket add X 1 --note """#)[5], "");
    }

    #[test]
    fn refuses_what_it_cannot_split() {
        assert!(words("").is_err());
        assert!(words("hl").is_err());
        assert!(words("bucket add 'X 1").is_err());
    }

    #[test]
    fn refuses_setup_and_secrets() {
        for line in [
            "init --name x --local /tmp/l.json",
            "unlock",
            "--json lock",
            "--via x alias on",
            "import ledger.json --replace",
            "apply -",
            "bank keys",
            "bank connect",
            "--json bank disconnect Chase",
            "serve --allow me",
        ] {
            assert!(allowed(w(line)).is_err(), "{line}");
        }
    }

    #[test]
    fn refuses_any_command_not_listed_including_ones_added_later() {
        for line in [
            "install-path add C:/x",
            "frobnicate",
            "-- init --name x",
            "--json -- unlock",
            "bank forget",
        ] {
            assert!(allowed(w(line)).is_err(), "{line}");
        }
    }

    #[test]
    fn a_statement_import_over_the_network_comes_only_from_the_bank() {
        for line in [
            "statement import Sapphire /home/alex/.aws/credentials",
            "statements import Sapphire C:/Users/alex/notes.csv --member Alex",
            r"--via x statement import Sapphire \\host\share\x.csv",
        ] {
            assert!(allowed(w(line)).is_err(), "{line}");
        }
        assert!(allowed(w("statement import Sapphire --from-bank")).is_ok());
        assert!(
            allowed(w(
                "statement import Sapphire --from-bank --bucket Groceries"
            ))
            .is_ok()
        );
    }

    #[test]
    fn a_blank_login_is_never_one_to_answer() {
        // What an empty HL_SERVE_ALLOW= or a trailing comma turns into.
        assert!(logins(&["".into()]).is_empty());
        assert!(logins(&[" ".into(), "".into()]).is_empty());
        assert_eq!(
            logins(&["alex@example.com".into(), "".into()]),
            ["alex@example.com"]
        );
    }

    #[test]
    fn only_this_server_s_own_names_are_answered() {
        let none: [String; 0] = [];
        for host in [
            "127.0.0.1:8787",
            "localhost:8787",
            "[::1]:8787",
            "desk.tail1234.ts.net",
            "DESK.tail1234.ts.net:443",
        ] {
            assert!(host_ok(Some(host), 8787, &none), "{host}");
        }
        for host in [
            "evil.example",
            "evil.example:8787",
            "127.0.0.1",
            "127.0.0.1:5173",
            "localhost",
            ".ts.net",
            "ts.net.evil.example",
            "desk.ts.net.evil.example:8787",
            "",
        ] {
            assert!(!host_ok(Some(host), 8787, &none), "{host}");
        }
        assert!(!host_ok(None, 8787, &none));
        let extra = ["ledger.home.arpa".to_string()];
        assert!(host_ok(Some("ledger.home.arpa"), 8787, &extra));
        assert!(host_ok(Some("ledger.home.arpa:8443"), 8787, &extra));
    }

    #[test]
    fn passes_everything_else() {
        for line in [
            "summary",
            "--json buckets",
            "--via import buckets",
            "bucket spend Groceries 10",
            "statement settle Sapphire",
            "bank",
            "bank fetch",
            "bank link 1234 Checking",
            "payday Alex --dry-run",
            "help",
            "--help",
            "--version",
        ] {
            assert!(allowed(w(line)).is_ok(), "{line}");
        }
    }
}
