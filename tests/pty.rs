//! Section 16: the pseudoterminal and its two threads, with shells that stand
//! for Claude Code.

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ferruxe::claude::pty::{LIMIT, Pty};
use rustix::process::{Pid, test_kill_process_group};

struct Program {
    pty: Option<Pty>,
    wakes: Arc<AtomicUsize>,
    output: Vec<u8>,
    ended: Option<bool>,
}

impl Program {
    fn new(script: &str) -> Self {
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(script);
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let wake = move || {
            count.fetch_add(1, Ordering::Relaxed);
        };
        Self {
            pty: Some(Pty::start(command, (40, 12), wake).unwrap()),
            wakes,
            output: Vec::new(),
            ended: None,
        }
    }

    fn pty(&self) -> &Pty {
        self.pty.as_ref().unwrap()
    }

    fn take(&mut self) {
        let batch = self.pty().take(64 * 1024);
        assert!(batch.bytes.len() <= 128 * 1024);
        self.output.extend(batch.bytes);
        if let Some(status) = batch.ended {
            self.ended = Some(status.success());
        }
    }

    fn until(&mut self, what: &str, ready: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !ready(self) {
            let output = String::from_utf8_lossy(&self.output);
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{what}: {output}"
            );
            std::thread::sleep(Duration::from_millis(2));
            self.take();
        }
    }

    fn says(&mut self, text: &str) {
        let at = |p: &Self| {
            p.output
                .windows(text.len())
                .position(|w| w == text.as_bytes())
        };
        self.until(text, |p| at(p).is_some());
        let end = at(self).unwrap() + text.len();
        self.output.drain(..end);
    }

    /// How long it takes for nobody of its group to be left.
    fn close(&mut self) -> Duration {
        let group = Pid::from_raw(self.pty().pid() as i32).unwrap();
        let start = Instant::now();
        let ending = self.pty.take().unwrap().close();
        assert!(start.elapsed() < Duration::from_millis(100), "it waits");
        ending.wait();
        // Those that were not ours still have to be buried by somebody.
        while test_kill_process_group(group).is_ok() {
            assert!(start.elapsed() < Duration::from_secs(3), "somebody is left");
            std::thread::sleep(Duration::from_millis(1));
        }
        start.elapsed()
    }
}

#[test]
fn k34_the_program_has_a_terminal_of_its_size() {
    let mut p = Program::new(
        "stty size; [ -t 0 ] && [ -t 1 ] && [ -t 2 ] && echo todas; \
         echo hola > /dev/tty; echo listo; read -r x; echo \"<$x>\"; \
         while :; do stty size; sleep 0.05; done",
    );
    p.says("12 40");
    p.says("listo");
    p.pty().send(b"a b\r".to_vec());
    p.says("<a b>");
    p.pty().resize((52, 19));
    p.says("19 52");
    assert!(p.close() < Duration::from_secs(1));
}

#[test]
fn k37_the_end_comes_after_the_last_words() {
    for (script, good) in [("echo bien", true), ("echo mal; exit 3", false)] {
        let mut p = Program::new(script);
        p.until("the end", |p| p.ended.is_some());
        assert_eq!(p.ended, Some(good));
        let output = String::from_utf8_lossy(&p.output).into_owned();
        assert_eq!(output.trim(), if good { "bien" } else { "mal" });
        assert!(p.wakes.load(Ordering::Relaxed) > 0);
    }
    // Somebody else may still have the terminal.
    let mut p = Program::new("(trap '' HUP; sleep 5) & echo solo; exit 0");
    let start = Instant::now();
    p.until("the end", |p| p.ended.is_some());
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn k38_closing_leaves_nobody() {
    let mut p = Program::new("echo listo; sleep 60");
    p.says("listo");
    assert!(p.close() < Duration::from_secs(1));
    // It does not listen.
    let mut p = Program::new("trap '' HUP TERM; echo listo; while :; do sleep 0.1; done");
    p.says("listo");
    let took = p.close();
    assert!(took >= Duration::from_secs(2) && took < Duration::from_secs(3));
    // It goes, but leaves another behind.
    let mut p = Program::new("(trap '' HUP; echo listo; sleep 60) & wait");
    p.says("listo");
    assert!(p.close() < Duration::from_secs(3));
}

#[test]
fn k38_closing_does_not_wait_for_who_does_not_read() {
    let mut p = Program::new("stty raw -echo; echo listo; sleep 60");
    p.says("listo");
    let start = Instant::now();
    for _ in 0..100 {
        p.pty().send(vec![b'x'; 64 * 1024]);
    }
    assert!(start.elapsed() < Duration::from_secs(1), "nobody waits");
    assert!(p.close() < Duration::from_secs(1));
}

#[test]
fn k40_what_nobody_takes_has_a_limit() {
    let mut p =
        Program::new("head -c 1048576 /dev/zero | tr '\\0' x; echo; echo hecho >&2; sleep 60");
    // All of it fits, without anybody taking it.
    let start = Instant::now();
    while p.pty().held() < 1024 * 1024 {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    p.says("hecho");

    let mut p = Program::new("exec tr '\\0' x < /dev/zero");
    let start = Instant::now();
    while p.pty().held() < LIMIT {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(200));
    assert!(p.pty().held() <= LIMIT + 64 * 1024, "{}", p.pty().held());
    // It goes on when there is room.
    p.output.clear();
    p.until("more", |p| p.output.len() > 2 * LIMIT);
    assert!(p.close() < Duration::from_secs(1));
}
