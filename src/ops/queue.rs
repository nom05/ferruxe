use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use super::control::{Answer, Conflict, Control, Progress};
use super::device::{Device, device};
use super::engine::{Engine, Item, Mode, Report, Request};
use super::meta::Stat;
use super::sys::Sys;
use super::trash::Trash;
use crate::i18n::Text;

const TICK: Duration = Duration::from_millis(100);
/// What ends before this never shows up in the panel.
const SHOW_AFTER: Duration = Duration::from_millis(200);
const HIDE_AFTER: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    Paused,
    /// Only conflicts are left.
    Waiting,
    /// Copied; on its way to the disk.
    Syncing,
    Done,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn is_over(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JobView {
    pub id: u64,
    pub title: Text,
    pub state: JobState,
    pub progress: Progress,
    /// Bytes per second.
    pub speed: u64,
    pub left: Option<Duration>,
    pub conflicts: Vec<Conflict>,
    pub errors: Vec<(PathBuf, Text)>,
    pub failed: u64,
}

#[derive(Debug, Clone)]
pub enum Event {
    /// The panel changed.
    Jobs(Vec<JobView>),
    Done {
        id: u64,
        report: Box<Report>,
    },
    /// Everything copied to a removable disk is on it. The text is the error
    /// if it is not.
    Synced {
        path: PathBuf,
        error: Option<Text>,
    },
}

enum Order {
    Submit {
        id: u64,
        title: Text,
        request: Request,
    },
    Planned(u64, Plan),
    Finished(u64, Box<Report>),
    Synced(u64, Result<(), Text>),
    TogglePause(u64),
    Cancel(u64),
    /// Up or down in the queue.
    Shift(u64, bool),
    Answer(u64, Answer),
    Dismiss(u64),
    Stop(Sender<()>),
    /// Nobody listens any more.
    End,
}

/// What must be known of the disks before starting.
#[derive(Debug, Clone, Default)]
struct Plan {
    /// Jobs with the same one take turns. `None` starts at once.
    disk: Option<String>,
    single: bool,
    removable: Option<PathBuf>,
}

struct Job {
    id: u64,
    title: Text,
    request: Request,
    control: Arc<Control>,
    plan: Option<Plan>,
    state: JobState,
    errors: Vec<(PathBuf, Text)>,
    failed: u64,
    since: Instant,
    over: Option<Instant>,
    shown: bool,
    /// Bytes and time of the last look, for the speed.
    last: (u64, Instant),
    speed: f64,
}

/// Runs the jobs: one per disk at a time, and those of other disks at once.
pub struct Queue {
    orders: Sender<Order>,
}

impl Queue {
    pub fn start(sys: Arc<dyn Sys>, trash: Trash, notify: impl Fn(Event) + Send + 'static) -> Self {
        let (orders, inbox) = mpsc::channel();
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let manager = Manager {
            engine: Engine {
                sys,
                trash,
                threads: threads.min(MAX_THREADS),
            },
            orders: orders.clone(),
            jobs: Vec::new(),
            stopping: Vec::new(),
            sent: Vec::new(),
        };
        let _ = std::thread::Builder::new()
            .name("jobs".into())
            .spawn(move || manager.serve(&inbox, &notify));
        Self { orders }
    }

    fn send(&self, order: Order) {
        let _ = self.orders.send(order);
    }

    pub fn submit(&self, id: u64, title: Text, request: Request) {
        self.send(Order::Submit { id, title, request });
    }

    pub fn toggle_pause(&self, id: u64) {
        self.send(Order::TogglePause(id));
    }

    pub fn cancel(&self, id: u64) {
        self.send(Order::Cancel(id));
    }

    pub fn shift(&self, id: u64, up: bool) {
        self.send(Order::Shift(id, up));
    }

    pub fn answer(&self, id: u64, answer: Answer) {
        self.send(Order::Answer(id, answer));
    }

    /// Forgets a job that is over, and its errors.
    pub fn dismiss(&self, id: u64) {
        self.send(Order::Dismiss(id));
    }

    /// Cancels everything and waits for the temporaries to be removed.
    pub fn stop(&self, patience: Duration) {
        let (done, wait) = mpsc::channel();
        self.send(Order::Stop(done));
        let _ = wait.recv_timeout(patience);
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        let (done, _) = mpsc::channel();
        self.send(Order::Stop(done));
        self.send(Order::End);
    }
}

/// Small files at once; measured in `docs/BENCH.md`.
const MAX_THREADS: usize = 4;

struct Manager {
    engine: Engine,
    orders: Sender<Order>,
    jobs: Vec<Job>,
    stopping: Vec<Sender<()>>,
    sent: Vec<JobView>,
}

impl Manager {
    fn serve(mut self, inbox: &Receiver<Order>, notify: &dyn Fn(Event)) {
        loop {
            // Asleep when there is nothing to show.
            let order = if self.jobs.is_empty() {
                inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                inbox.recv_timeout(TICK)
            };
            match order {
                Ok(Order::End) => return,
                Ok(order) => {
                    self.handle(order, notify);
                    // Several at once are handled before looking again.
                    while let Ok(order) = inbox.try_recv() {
                        if matches!(order, Order::End) {
                            return;
                        }
                        self.handle(order, notify);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.start_ready();
            self.look(notify);
            let working = self.jobs.iter().any(|j| !j.state.is_over());
            if !working {
                for done in self.stopping.drain(..) {
                    let _ = done.send(());
                }
            }
        }
    }

    fn job(&mut self, id: u64) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.id == id)
    }

    fn handle(&mut self, order: Order, notify: &dyn Fn(Event)) {
        match order {
            Order::Submit { id, title, request } => {
                let orders = self.orders.clone();
                let asked = request.clone();
                self.spawn(move || {
                    let _ = orders.send(Order::Planned(id, plan(&asked)));
                });
                let now = Instant::now();
                self.jobs.push(Job {
                    id,
                    title,
                    request,
                    control: Arc::default(),
                    plan: None,
                    state: JobState::Queued,
                    errors: Vec::new(),
                    failed: 0,
                    since: now,
                    over: None,
                    shown: false,
                    last: (0, now),
                    speed: 0.0,
                });
            }
            Order::Planned(id, plan) => {
                if let Some(job) = self.job(id) {
                    job.plan = Some(plan);
                }
            }
            Order::Finished(id, report) => {
                if let Some(job) = self.job(id) {
                    job.errors.clone_from(&report.errors);
                    job.failed = report.failed;
                    let removable = job.plan.as_ref().and_then(|p| p.removable.clone());
                    job.state = if report.cancelled {
                        JobState::Cancelled
                    } else if removable.is_some() && report.done > 0 {
                        JobState::Syncing
                    } else if report.failed > 0 {
                        JobState::Failed
                    } else {
                        JobState::Done
                    };
                    if job.state == JobState::Syncing
                        && let Some(path) = removable
                    {
                        let sys = self.engine.sys.clone();
                        let orders = self.orders.clone();
                        self.spawn(move || {
                            let result = std::fs::File::open(path)
                                .and_then(|f| sys.sync_fs(&f))
                                .map_err(|e| super::explain(&e));
                            let _ = orders.send(Order::Synced(id, result));
                        });
                    }
                }
                notify(Event::Done { id, report });
            }
            Order::Synced(id, result) => {
                if let Some(job) = self.job(id) {
                    let path = job
                        .plan
                        .as_ref()
                        .and_then(|p| p.removable.clone())
                        .unwrap_or_default();
                    let error = result.err();
                    if let Some(error) = &error {
                        job.failed += 1;
                        job.errors.push((path.clone(), error.clone()));
                    }
                    job.state = if job.failed > 0 {
                        JobState::Failed
                    } else {
                        JobState::Done
                    };
                    notify(Event::Synced { path, error });
                }
            }
            Order::TogglePause(id) => {
                if let Some(job) = self.job(id) {
                    job.control.set_paused(!job.control.is_paused());
                }
            }
            Order::Cancel(id) => {
                if let Some(job) = self.job(id) {
                    job.control.cancel();
                    if job.state == JobState::Queued {
                        job.state = JobState::Cancelled;
                        let report = Report {
                            cancelled: true,
                            ..Report::default()
                        };
                        notify(Event::Done {
                            id,
                            report: Box::new(report),
                        });
                    }
                }
            }
            Order::Shift(id, up) => {
                let queued: Vec<usize> = (0..self.jobs.len())
                    .filter(|&i| self.jobs[i].state == JobState::Queued)
                    .collect();
                if let Some(at) = queued.iter().position(|&i| self.jobs[i].id == id) {
                    let other = if up { at.checked_sub(1) } else { Some(at + 1) };
                    if let Some(&other) = other.and_then(|o| queued.get(o)) {
                        self.jobs.swap(queued[at], other);
                    }
                }
            }
            Order::Answer(id, answer) => {
                if let Some(job) = self.job(id) {
                    job.control.answer(answer);
                }
            }
            Order::Dismiss(id) => self.jobs.retain(|j| j.id != id || !j.state.is_over()),
            Order::End => {}
            Order::Stop(done) => {
                let ids: Vec<u64> = self.jobs.iter().map(|j| j.id).collect();
                for id in ids {
                    self.handle(Order::Cancel(id), notify);
                }
                self.stopping.push(done);
            }
        }
    }

    fn spawn(&self, work: impl FnOnce() + Send + 'static) {
        let _ = std::thread::Builder::new().name("job".into()).spawn(work);
    }

    fn start_ready(&mut self) {
        let mut busy: Vec<String> = self
            .jobs
            .iter()
            // One that waits for the user does not hold up the others.
            .filter(|j| {
                j.state != JobState::Queued && j.state != JobState::Waiting && !j.state.is_over()
            })
            .filter_map(|j| j.plan.as_ref()?.disk.clone())
            .collect();
        // While it is not known which disk an earlier job wants, none that
        // wants one goes ahead of it.
        let mut unknown = false;
        for i in 0..self.jobs.len() {
            let job = &mut self.jobs[i];
            if job.state != JobState::Queued {
                continue;
            }
            let Some(plan) = job.plan.as_ref() else {
                unknown = true;
                continue;
            };
            if let Some(disk) = &plan.disk {
                if unknown || busy.contains(disk) {
                    continue;
                }
                busy.push(disk.clone());
            }
            job.state = JobState::Running;
            job.last = (0, Instant::now());
            let mut engine = self.engine.clone();
            if plan.single {
                engine.threads = 1;
            }
            let (id, request, control) = (job.id, job.request.clone(), job.control.clone());
            let orders = self.orders.clone();
            self.spawn(move || {
                let run = AssertUnwindSafe(|| engine.run(&request, &control));
                let report = catch_unwind(run).unwrap_or_else(|_| Report {
                    errors: vec![(PathBuf::new(), "error-internal".into())],
                    failed: 1,
                    ..Report::default()
                });
                let _ = orders.send(Order::Finished(id, Box::new(report)));
            });
        }
    }

    /// Updates the panel and tells if it changed.
    fn look(&mut self, notify: &dyn Fn(Event)) {
        let now = Instant::now();
        for job in &mut self.jobs {
            if job.state.is_over() {
                job.over.get_or_insert(now);
            } else if job.state != JobState::Queued && job.state != JobState::Syncing {
                job.state = if job.control.is_paused() {
                    JobState::Paused
                } else if job.control.is_waiting() {
                    JobState::Waiting
                } else {
                    JobState::Running
                };
            }
            let bytes = job.control.progress().bytes;
            let (before, at) = job.last;
            let elapsed = now.duration_since(at).as_secs_f64();
            if elapsed >= TICK.as_secs_f64() * 0.9 {
                let speed = bytes.saturating_sub(before) as f64 / elapsed;
                job.speed = if job.speed == 0.0 {
                    speed
                } else {
                    job.speed * 0.8 + speed * 0.2
                };
                job.last = (bytes, now);
            }
            let long = !job.state.is_over() && now.duration_since(job.since) >= SHOW_AFTER;
            job.shown |= long || job.failed > 1 || !job.control.conflicts().is_empty();
        }
        // Everything goes away together, except what failed.
        let idle = self.jobs.iter().all(|j| j.state.is_over());
        let last = self.jobs.iter().filter_map(|j| j.over).max();
        let expired = idle && last.is_none_or(|at| now.duration_since(at) >= HIDE_AFTER);
        self.jobs.retain(|j| {
            !j.state.is_over() || (j.shown && (!expired || j.state == JobState::Failed))
        });
        let views: Vec<JobView> = self.jobs.iter().filter(|j| j.shown).map(view).collect();
        if views != self.sent {
            self.sent.clone_from(&views);
            notify(Event::Jobs(views));
        }
    }
}

fn view(job: &Job) -> JobView {
    let progress = job.control.progress();
    let remaining = progress.total_bytes.saturating_sub(progress.bytes);
    let left = (progress.counted && job.state == JobState::Running && job.speed >= 1.0)
        .then(|| Duration::from_secs((remaining as f64 / job.speed) as u64));
    JobView {
        id: job.id,
        title: job.title.clone(),
        state: job.state,
        progress,
        speed: job.speed as u64,
        left,
        conflicts: job.control.conflicts(),
        errors: job.errors.clone(),
        failed: job.failed,
    }
}

fn plan(request: &Request) -> Plan {
    let made;
    let items = match request {
        Request::Transfer(items) => items,
        Request::Checked { request, .. } | Request::Confined { request, .. } => {
            return plan(request);
        }
        Request::Into { files, dest, mode } => {
            made = files
                .iter()
                .map(|(from, name)| Item {
                    from: from.clone(),
                    to: dest.join(name),
                    mode: *mode,
                })
                .collect::<Vec<_>>();
            &made
        }
        _ => return Plan::default(),
    };
    let near = |path: &Path| -> Option<Stat> {
        let parent = std::fs::canonicalize(path.parent()?).ok()?;
        Stat::of(&parent).ok()
    };
    let renames = |item: &Item| {
        item.mode == Mode::Move
            && near(&item.from)
                .zip(near(&item.to))
                .is_some_and(|(a, b)| (a.dev, a.mount) == (b.dev, b.mount))
    };
    if items.iter().all(renames) {
        return Plan::default();
    }
    // What is inside an archive is read from the disk of the archive.
    let dir = |path: &Path| {
        let real = path
            .symlink_metadata()
            .is_err()
            .then(|| crate::fs::archive::split(path))
            .flatten();
        let path = real.as_ref().map_or(path, |(file, _)| file);
        path.parent().map(Path::to_path_buf).unwrap_or_default()
    };
    let Some(first) = items.first() else {
        return Plan::default();
    };
    let target = dir(&first.to);
    let to: Device = device(&target);
    let mut sources: Vec<PathBuf> = items.iter().map(|i| dir(&i.from)).collect();
    sources.sort();
    sources.dedup();
    Plan {
        single: to.slow || sources.iter().any(|s| device(s).slow),
        removable: to.removable.then_some(target),
        disk: Some(to.id),
    }
}
