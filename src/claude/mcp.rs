//! `ferruxe mcp`: between Claude Code, that speaks MCP on the standard input
//! and output, and the socket of a ferruxe. It keeps nothing and touches no
//! files. By hand: the official library needs an asynchronous runtime.

use std::io::{self, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};

use super::server::{directory, sockets};
use super::wire::{self, Line, MAX_LINE};
use super::{VERSION, tools};
use crate::config::state::encode;

/// Versions of the protocol that change nothing of what is used here, the
/// newest first.
const PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// For ferruxe to greet.
const PATIENCE: Duration = Duration::from_secs(5);

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// The connection with ferruxe, and who waits for what there.
struct Link {
    stream: UnixStream,
    next: u64,
    /// Our numbers, and those of Claude Code.
    waiting: Vec<(u64, Value)>,
}

struct Bridge<W> {
    out: Mutex<W>,
    link: Mutex<Option<Link>>,
    /// `--socket`.
    socket: Option<PathBuf>,
    runtime: Option<PathBuf>,
}

fn text(text: &str, wrong: bool) -> Value {
    let mut result = json!({ "content": [{ "type": "text", "text": text }] });
    if wrong {
        result["isError"] = json!(true);
    }
    result
}

/// Whoever listens in a socket: the reader after its greeting, its version
/// and its directory.
fn knock(path: &Path) -> io::Result<(BufReader<UnixStream>, String, PathBuf)> {
    let stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut input = BufReader::new(stream);
    let greeting = match wire::read_line(&mut input)? {
        Line::Text(text) => serde_json::from_slice::<Value>(&text).ok(),
        _ => None,
    };
    let (version, dir) = greeting
        .and_then(|greeting| wire::read_greeting(&greeting))
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
    Ok((input, version, dir))
}

/// Answers Claude Code until it closes the input. `runtime` is
/// `$XDG_RUNTIME_DIR`.
pub fn serve<W: Write + Send + 'static>(
    input: impl io::Read,
    output: W,
    socket: Option<PathBuf>,
    runtime: Option<PathBuf>,
) -> io::Result<()> {
    let bridge = Arc::new(Bridge {
        out: Mutex::new(output),
        link: Mutex::new(None),
        socket,
        runtime,
    });
    // So that ferruxe says at once that Claude is there. If it cannot be, the
    // first call will tell why.
    let _ = bridge.connect(&mut lock(&bridge.link));
    let mut input = BufReader::new(input);
    loop {
        match wire::read_line(&mut input)? {
            Line::End => return Ok(()),
            Line::TooLong => {
                let why = format!("Longer than {MAX_LINE} bytes");
                bridge.fail(&Value::Null, INVALID_REQUEST, &why)?;
            }
            Line::Text(text) if text.iter().all(u8::is_ascii_whitespace) => {}
            Line::Text(text) => match serde_json::from_slice::<Value>(&text) {
                Ok(message) => bridge.message(&message)?,
                Err(_) => bridge.fail(&Value::Null, PARSE_ERROR, "Not JSON")?,
            },
        }
    }
}

impl<W: Write + Send + 'static> Bridge<W> {
    fn write(&self, message: &Value) -> io::Result<()> {
        wire::write_line(&mut *lock(&self.out), message)
    }

    fn succeed(&self, id: &Value, result: &Value) -> io::Result<()> {
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }

    fn fail(&self, id: &Value, code: i64, message: &str) -> io::Result<()> {
        let error = json!({ "code": code, "message": message });
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "error": error }))
    }

    fn message(self: &Arc<Self>, message: &Value) -> io::Result<()> {
        let id = message.get("id");
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            // An answer to something that was never asked, or nonsense.
            return match message.get("result").or(message.get("error")) {
                Some(_) => Ok(()),
                None => self.fail(&Value::Null, INVALID_REQUEST, "Not a request"),
            };
        };
        let params = message.get("params").unwrap_or(&Value::Null);
        let Some(id) = id else {
            if method == "notifications/cancelled" {
                self.cancel(&params["requestId"]);
            }
            return Ok(());
        };
        if !id.is_string() && !id.is_number() {
            return self.fail(&Value::Null, INVALID_REQUEST, "The id is not one");
        }
        match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str();
                let known = PROTOCOLS.iter().find(|known| Some(**known) == asked);
                let result = json!({
                    "protocolVersion": known.unwrap_or(&PROTOCOLS[0]),
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "ferruxe", "version": VERSION },
                    "instructions": tools::INSTRUCTIONS,
                });
                self.succeed(id, &result)
            }
            "ping" => self.succeed(id, &json!({})),
            "tools/list" => self.succeed(id, &json!({ "tools": tools::all() })),
            "tools/call" => {
                let Some(name) = params["name"].as_str() else {
                    return self.fail(id, INVALID_PARAMS, "Which tool?");
                };
                if !tools::all().iter().any(|tool| tool["name"] == name) {
                    return self.fail(id, INVALID_PARAMS, &format!("Unknown tool: {name}"));
                }
                let args = params.get("arguments").cloned();
                match self.ask(id, name, &args.unwrap_or_else(|| json!({}))) {
                    Ok(()) => Ok(()),
                    Err(why) => self.succeed(id, &text(&why, true)),
                }
            }
            _ => self.fail(id, METHOD_NOT_FOUND, "Method not found"),
        }
    }

    /// Passes a call on. Its answer comes from the other thread.
    fn ask(self: &Arc<Self>, id: &Value, tool: &str, args: &Value) -> Result<(), String> {
        let mut slot = lock(&self.link);
        self.connect(&mut slot)?;
        let link = slot.as_mut().ok_or("There is no connection.")?;
        link.next += 1;
        let line = wire::ask(link.next, tool, args);
        if line.to_string().len() >= MAX_LINE {
            return Err("The arguments are too long.".into());
        }
        // Noted before: the answer may be quick.
        link.waiting.push((link.next, id.clone()));
        if wire::write_line(&mut link.stream, &line).is_err() {
            link.waiting.pop();
            let _ = link.stream.shutdown(std::net::Shutdown::Both);
            return Err(GONE.into());
        }
        Ok(())
    }

    /// It is not answered any more.
    fn cancel(&self, id: &Value) {
        if let Some(link) = &mut *lock(&self.link)
            && let Some(at) = link.waiting.iter().position(|(_, theirs)| theirs == id)
        {
            let (ours, _) = link.waiting.remove(at);
            let _ = wire::write_line(&mut link.stream, &wire::cancel(ours));
        }
    }

    /// Which socket: the one that was named, or the only one that there is.
    fn choose(&self) -> Result<PathBuf, String> {
        if let Some(socket) = &self.socket {
            return Ok(socket.clone());
        }
        let runtime = self
            .runtime
            .as_deref()
            .ok_or("XDG_RUNTIME_DIR is not set, and that is where ferruxe listens.")?;
        let mut found: Vec<(PathBuf, PathBuf)> = sockets(&directory(runtime))
            .into_iter()
            .filter_map(|(_, path)| {
                let (_, _, dir) = knock(&path).ok()?;
                Some((path, dir))
            })
            .collect();
        match found.len() {
            0 => Err(
                "No ferruxe is listening. Ask the user to type `:claude on` in ferruxe, and \
                      try again."
                    .into(),
            ),
            1 => Ok(found.remove(0).0),
            n => {
                let mut why = format!(
                    "{n} ferruxes are listening. Tell the user to turn off all but one with \
                     `:claude off`, or to start this server with one of these:"
                );
                for (path, dir) in found {
                    let (path, dir) = (encode(&path), encode(&dir));
                    why.push_str(&format!("\n--socket {path} (it shows {dir})"));
                }
                Err(why)
            }
        }
    }

    fn connect(self: &Arc<Self>, slot: &mut Option<Link>) -> Result<(), String> {
        if slot.is_some() {
            return Ok(());
        }
        let path = self.choose()?;
        let silent = |_| {
            "ferruxe does not answer: it may have been closed. Ask the user to type `:claude` in \
             it again."
                .to_string()
        };
        let (mut input, version, _) = knock(&path).map_err(silent)?;
        if version != VERSION {
            return Err(format!(
                "ferruxe is version {version} and this server is {VERSION}: they must be the \
                 same. Ask the user to restart whichever is older."
            ));
        }
        let mut stream = input.get_ref().try_clone().map_err(silent)?;
        wire::write_line(&mut stream, &wire::hello(VERSION)).map_err(silent)?;
        let answer = match wire::read_line(&mut input).map_err(silent)? {
            Line::Text(text) => serde_json::from_slice::<Value>(&text).unwrap_or_default(),
            _ => Value::Null,
        };
        if answer["welcome"] != true {
            let why = answer["error"].as_str().unwrap_or(GONE);
            return Err(why.to_string());
        }
        stream.set_read_timeout(None).map_err(silent)?;
        *slot = Some(Link {
            stream,
            next: 0,
            waiting: Vec::new(),
        });
        let bridge = self.clone();
        let started = std::thread::Builder::new()
            .name("answers".into())
            .spawn(move || bridge.pass_answers(input));
        if started.is_err() {
            *slot = None;
            return Err("The system does not give another thread.".into());
        }
        Ok(())
    }

    fn pass_answers(&self, mut input: BufReader<UnixStream>) {
        while let Ok(Line::Text(line)) = wire::read_line(&mut input) {
            let Ok(answer) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            let ours = answer["id"].as_u64();
            let theirs = lock(&self.link).as_mut().and_then(|link| {
                let at = link.waiting.iter().position(|(id, _)| Some(*id) == ours)?;
                Some(link.waiting.remove(at).1)
            });
            let Some(id) = theirs else { continue };
            let result = match (&answer["ok"], answer["error"].as_str()) {
                (_, Some(why)) => text(why, true),
                (Value::String(page), None) => text(page, false),
                (value, None) => text(&value.to_string(), false),
            };
            if self.succeed(&id, &result).is_err() {
                return;
            }
        }
        // The next call looks for it again.
        let link = lock(&self.link).take();
        for (_, id) in link.into_iter().flat_map(|link| link.waiting) {
            let _ = self.succeed(&id, &text(GONE, true));
        }
    }
}

const GONE: &str = "ferruxe has closed the connection: the user has left it or has typed \
                    `:claude off`.";
