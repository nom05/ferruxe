//! A client of the socket, as `ferruxe mcp` is but without anything in between.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use ferruxe::claude::VERSION;
use serde_json::{Value, json};

pub struct Client {
    pub stream: UnixStream,
    input: BufReader<UnixStream>,
}

impl Client {
    /// Connected and greeted, but without saying anything yet.
    pub fn knock(path: &Path) -> (Self, Value) {
        let stream = UnixStream::connect(path).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let input = BufReader::new(stream.try_clone().unwrap());
        let mut client = Self { stream, input };
        let greeting = client.read().expect("a greeting");
        (client, greeting)
    }

    pub fn connect(path: &Path) -> Self {
        let (mut client, _) = Self::knock(path);
        client.say(&json!({ "version": VERSION }));
        assert_eq!(client.read(), Some(json!({ "welcome": true })));
        client
    }

    pub fn say(&mut self, value: &Value) {
        self.raw(format!("{value}\n").as_bytes());
    }

    pub fn raw(&mut self, bytes: &[u8]) {
        self.stream.write_all(bytes).unwrap();
    }

    /// `None` if the other end closed.
    pub fn read(&mut self) -> Option<Value> {
        let mut line = String::new();
        match self.input.read_line(&mut line) {
            Ok(0) => None,
            Ok(_) => Some(serde_json::from_str(&line).unwrap()),
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => None,
            Err(e) => panic!("{e}"),
        }
    }

    pub fn ask(&mut self, id: u64, tool: &str, args: Value) {
        self.say(&json!({ "id": id, "tool": tool, "args": args }));
    }
}
