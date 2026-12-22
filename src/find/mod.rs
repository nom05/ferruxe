//! The fuzzy finder: walks a tree and ranks what it finds against what was
//! typed. Both happen away from the interface.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use ignore::WalkBuilder;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::fs::{Entry, entry};

/// Results given to the screen. Nobody scrolls further: they type more.
pub const LIMIT: usize = 1000;
/// How often a walk under way reports.
const REPORT_EVERY: Duration = Duration::from_millis(30);
const BATCH: usize = 512;
const BATCH_AGE: Duration = Duration::from_millis(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    /// One per opening of the finder.
    pub id: u64,
    pub root: PathBuf,
    pub text: String,
    /// Hidden files and those that git ignores, too.
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// From the root of the search.
    pub path: PathBuf,
    pub entry: Entry,
    /// Positions, in graphemes of the path, of what matched.
    pub matched: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: u64,
    /// The query that these answer.
    pub text: String,
    pub hidden: bool,
    /// The best ones, best first.
    pub hits: Vec<Hit>,
    pub matched: usize,
    pub total: usize,
    /// The whole tree has been seen.
    pub done: bool,
}

struct Item {
    path: PathBuf,
    /// The path as it is matched and shown.
    text: String,
    /// Read when the item is first shown.
    entry: Option<Entry>,
}

struct Index {
    root: PathBuf,
    items: Vec<Item>,
    pattern: Pattern,
    matcher: Matcher,
    buffer: Vec<char>,
    /// Score and item, for every item that matches.
    scored: Vec<(u32, u32)>,
}

impl Index {
    fn new(root: PathBuf, text: &str) -> Self {
        Self {
            root,
            items: Vec::new(),
            pattern: parse(text),
            matcher: Matcher::new(Config::DEFAULT.match_paths()),
            buffer: Vec::new(),
            scored: Vec::new(),
        }
    }

    fn score(&mut self, from: usize) {
        for (i, item) in self.items.iter().enumerate().skip(from) {
            let text = Utf32Str::new(&item.text, &mut self.buffer);
            if let Some(score) = self.pattern.score(text, &mut self.matcher) {
                self.scored.push((score, i as u32));
            }
        }
    }

    fn add(&mut self, paths: Vec<PathBuf>) {
        let from = self.items.len();
        self.items.extend(paths.into_iter().map(|path| Item {
            text: path.to_string_lossy().into_owned(),
            path,
            entry: None,
        }));
        self.score(from);
    }

    fn ask(&mut self, text: &str) {
        self.pattern = parse(text);
        self.scored.clear();
        self.score(0);
    }

    fn found(&mut self, query: &Query, done: bool) -> Found {
        let items = &self.items;
        // Without a pattern the order of the walk is kept.
        let empty = self.pattern.atoms.is_empty();
        let rank = |&(score, i): &(u32, u32)| {
            let length = if empty {
                0
            } else {
                items[i as usize].text.len()
            };
            (u32::MAX - score, length, i)
        };
        if self.scored.len() > LIMIT {
            self.scored.select_nth_unstable_by_key(LIMIT, rank);
            self.scored[..LIMIT].sort_unstable_by_key(rank);
        } else {
            self.scored.sort_unstable_by_key(rank);
        }
        let mut hits = Vec::new();
        for &(_, i) in self.scored.iter().take(LIMIT) {
            let item = &mut self.items[i as usize];
            if item.entry.is_none() {
                // It may be gone by now.
                item.entry = entry(&self.root.join(&item.path));
            }
            let Some(entry) = item.entry.clone() else {
                continue;
            };
            let mut matched = Vec::new();
            let text = Utf32Str::new(&item.text, &mut self.buffer);
            self.pattern.indices(text, &mut self.matcher, &mut matched);
            matched.sort_unstable();
            matched.dedup();
            hits.push(Hit {
                path: item.path.clone(),
                entry,
                matched,
            });
        }
        Found {
            id: query.id,
            text: query.text.clone(),
            hidden: query.hidden,
            hits,
            matched: self.scored.len(),
            total: self.items.len(),
            done,
        }
    }
}

/// Lowercase matches either case, as `smartcase` does.
fn parse(text: &str) -> Pattern {
    Pattern::parse(text, CaseMatching::Smart, Normalization::Smart)
}

/// Every path under the root, relative to it, until `each` says to stop.
fn walk(root: &Path, hidden: bool, mut each: impl FnMut(PathBuf) -> bool) {
    let mut builder = WalkBuilder::new(root);
    if hidden {
        builder.standard_filters(false);
    }
    builder.sort_by_file_name(|a, b| a.cmp(b));
    for found in builder.build().flatten() {
        if found.depth() == 0 {
            continue;
        }
        if let Ok(path) = found.path().strip_prefix(root)
            && !each(path.to_path_buf())
        {
            return;
        }
    }
}

/// The whole answer at once. Blocks until the tree is read.
pub fn search(query: &Query) -> Found {
    let mut index = Index::new(query.root.clone(), &query.text);
    let mut paths = Vec::new();
    walk(&query.root, query.hidden, |path| {
        paths.push(path);
        true
    });
    index.add(paths);
    index.found(query, true)
}

enum Order {
    Ask(Query),
    Stop,
    Paths(u64, Vec<PathBuf>),
    Walked(u64),
}

/// Answers queries as the walk goes on. A newer walk stops the one before.
pub struct Worker {
    orders: Sender<Order>,
}

struct Search {
    query: Query,
    index: Index,
    walk: u64,
    done: bool,
    /// There is something not yet reported.
    dirty: bool,
    reported: Option<Instant>,
}

impl Worker {
    pub fn start(report: impl Fn(Found) + Send + 'static) -> Self {
        let (orders, inbox) = mpsc::channel();
        let back = orders.clone();
        // Without the thread the finder stays empty, which is visible enough.
        let _ = std::thread::Builder::new()
            .name("find".into())
            .spawn(move || serve(&inbox, &back, report));
        Self { orders }
    }

    pub fn ask(&self, query: Query) {
        let _ = self.orders.send(Order::Ask(query));
    }

    pub fn stop(&self) {
        let _ = self.orders.send(Order::Stop);
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // The thread holds a sender for its walks: it has to be told.
        self.stop();
    }
}

fn serve(inbox: &Receiver<Order>, back: &Sender<Order>, report: impl Fn(Found)) {
    let current = Arc::new(AtomicU64::new(0));
    let mut search: Option<Search> = None;
    loop {
        let due = search.as_ref().filter(|s| s.dirty).map(|s| {
            let at = s.reported.map_or_else(Instant::now, |t| t + REPORT_EVERY);
            at.saturating_duration_since(Instant::now())
        });
        let first = match due {
            Some(wait) => match inbox.recv_timeout(wait) {
                Ok(order) => Some(order),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match inbox.recv() {
                Ok(order) => Some(order),
                Err(_) => return,
            },
        };
        // Only the last of the queries waiting is worth answering.
        let mut asked = None;
        for order in first.into_iter().chain(inbox.try_iter()) {
            match order {
                Order::Ask(query) => asked = Some(query),
                Order::Stop => {
                    current.fetch_add(1, Ordering::Relaxed);
                    search = None;
                    asked = None;
                }
                Order::Paths(walk, paths) => {
                    if let Some(s) = search.as_mut().filter(|s| s.walk == walk) {
                        s.index.add(paths);
                        s.dirty = true;
                    }
                }
                Order::Walked(walk) => {
                    if let Some(s) = search.as_mut().filter(|s| s.walk == walk) {
                        s.done = true;
                        s.dirty = true;
                        s.reported = None;
                    }
                }
            }
        }
        if let Some(query) = asked {
            let same = |s: &Search| {
                (s.query.id, &s.query.root, s.query.hidden) == (query.id, &query.root, query.hidden)
            };
            match search.as_mut().filter(|s| same(s)) {
                Some(s) => {
                    s.index.ask(&query.text);
                    s.query = query;
                    s.dirty = true;
                    s.reported = None;
                }
                None => {
                    let walk = current.fetch_add(1, Ordering::Relaxed) + 1;
                    spawn_walk(&query, walk, current.clone(), back.clone());
                    search = Some(Search {
                        index: Index::new(query.root.clone(), &query.text),
                        query,
                        walk,
                        done: false,
                        dirty: false,
                        reported: None,
                    });
                }
            }
        }
        if let Some(s) = search.as_mut().filter(|s| s.dirty)
            && s.reported.is_none_or(|t| t.elapsed() >= REPORT_EVERY)
        {
            report(s.index.found(&s.query, s.done));
            s.dirty = false;
            s.reported = Some(Instant::now());
        }
    }
}

fn spawn_walk(query: &Query, id: u64, current: Arc<AtomicU64>, back: Sender<Order>) {
    let (root, hidden) = (query.root.clone(), query.hidden);
    let _ = std::thread::Builder::new()
        .name("walk".into())
        .spawn(move || {
            let mut batch = Vec::new();
            let mut since = Instant::now();
            walk(&root, hidden, |path| {
                batch.push(path);
                if batch.len() >= BATCH || since.elapsed() >= BATCH_AGE {
                    let _ = back.send(Order::Paths(id, std::mem::take(&mut batch)));
                    since = Instant::now();
                }
                current.load(Ordering::Relaxed) == id
            });
            let _ = back.send(Order::Paths(id, batch));
            let _ = back.send(Order::Walked(id));
        });
}
