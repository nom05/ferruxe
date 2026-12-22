//! A viewer of the user, with limits of time and output.

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, Signal, kill_process_group};

use super::{Body, Request, TAB, ansi};
use crate::input::macros::{self, Context};

const TIME_LIMIT: Duration = Duration::from_secs(3);
const OUTPUT_LIMIT: usize = 1024 * 1024;
/// How soon a viewer that is not wanted goes.
const CHECK: Duration = Duration::from_millis(20);

/// Kills the viewer and whatever it started, and collects it.
struct Group(Child);

impl Drop for Group {
    fn drop(&mut self) {
        let _ = kill_process_group(Pid::from_child(&self.0), Signal::KILL);
        let _ = self.0.wait();
    }
}

/// `None` when the usual preview should be shown instead.
pub fn view(request: &Request, run: &str, cancelled: &dyn Fn() -> bool) -> Option<Body> {
    let dir = request.path.parent()?.to_path_buf();
    let name = request.path.file_name()?.to_owned();
    let context = Context {
        dir: dir.clone(),
        other_dir: dir.clone(),
        current: Some(name.clone()),
        selection: vec![name],
        ..Context::default()
    };
    let expanded = match macros::shell(run, &context) {
        Ok(expanded) => expanded,
        Err(e) => return Some(Body::Failed(e)),
    };
    let child = Command::new("/bin/sh")
        .arg("-c")
        .arg(&expanded.script)
        .envs(expanded.env.iter().map(|(name, value)| (name, value)))
        .current_dir(&dir)
        .env("PWD", &dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    let mut child = match child {
        Ok(child) => Group(child),
        Err(e) => return Some(Body::Failed(e.to_string())),
    };
    let mut out = child.0.stdout.take()?;
    let start = Instant::now();
    let mut data = Vec::new();
    let mut lines = 0;
    let mut chunk = [0; 16 * 1024];
    let (mut ended, mut late) = (false, false);
    // Only what fits on the screen is waited for.
    while lines < request.height && data.len() < OUTPUT_LIMIT {
        if cancelled() {
            return Some(Body::Text(Vec::new()));
        }
        if start.elapsed() >= TIME_LIMIT {
            late = true;
            break;
        }
        let mut fds = [PollFd::new(&out, PollFlags::IN)];
        let wait = Timespec {
            tv_sec: 0,
            tv_nsec: CHECK.subsec_nanos().into(),
        };
        if !matches!(poll(&mut fds, Some(&wait)), Ok(n) if n > 0) {
            continue;
        }
        match out.read(&mut chunk) {
            Ok(0) | Err(_) => {
                ended = true;
                break;
            }
            Ok(n) => {
                let n = n.min(OUTPUT_LIMIT - data.len());
                lines += chunk[..n].iter().filter(|&&b| b == b'\n').count();
                data.extend_from_slice(&chunk[..n]);
            }
        }
    }
    if data.is_empty() {
        if late {
            return Some(Body::Failed("el visor tardó demasiado".into()));
        }
        // It closed its output: whether it failed says what to show.
        if ended {
            while start.elapsed() < TIME_LIMIT && !cancelled() {
                match child.0.try_wait() {
                    Ok(Some(status)) if status.success() => break,
                    Ok(Some(_)) | Err(_) => return None,
                    Ok(None) => std::thread::sleep(CHECK),
                }
            }
        }
    }
    Some(Body::Text(ansi::parse(&data, request.height, TAB)))
}
