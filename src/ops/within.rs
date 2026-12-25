//! Whether an operation stays within the limit. Decided at once and before
//! anything changes, for every kind of request.

use std::path::Path;

use super::engine::{Request, landing};
use super::journal::Step;
use super::trash::Trash;
use crate::confine::{Judge, Limit};
use crate::i18n::Text;

struct Check<'a> {
    limit: &'a Limit,
    judge: Judge<'a>,
    trash: &'a Trash,
}

/// The error is the first thing that is outside, or that cannot be known.
pub(super) fn check(request: &Request, limit: &Limit, trash: &Trash) -> Result<(), Text> {
    let judge = Judge::new(limit);
    Check {
        limit,
        judge,
        trash,
    }
    .request(request)
}

impl Check<'_> {
    fn request(&mut self, request: &Request) -> Result<(), Text> {
        match request {
            Request::Transfer(items) => items.iter().try_for_each(|item| {
                self.here_or_in_trash(&item.from)?;
                self.here(&item.to)
            }),
            Request::Into { files, dest, mode } => {
                landing(files, dest, *mode).iter().try_for_each(|item| {
                    self.here_or_in_trash(&item.from)?;
                    self.here(&item.to)
                })
            }
            Request::Trash(paths) | Request::Delete(paths) => {
                paths.iter().try_for_each(|path| self.here(path))
            }
            Request::Rename { from, to } => {
                self.here(from)?;
                self.here(to)
            }
            Request::RenameMany(pairs) | Request::Link { items: pairs, .. } => {
                pairs.iter().try_for_each(|(from, to)| {
                    self.here(from)?;
                    self.here(to)
                })
            }
            Request::MakeDir { paths, .. } => paths.iter().try_for_each(|path| self.here(path)),
            // These follow links.
            Request::Touch(paths) | Request::Chmod { paths, .. } => {
                paths.iter().try_for_each(|path| {
                    let inside = self.judge.leads_inside(path);
                    self.verdict(path, inside)
                })
            }
            Request::EmptyTrash { near } => {
                let mut all = self.trash.to_empty(near).into_iter();
                if all.any(|trash| self.limit.admits(&trash).is_ok()) {
                    Ok(())
                } else {
                    Err(Text::new("trash-outside").with("limit", self.limit.shown()))
                }
            }
            Request::Invert(journal) => journal.steps.iter().try_for_each(|step| match step {
                Step::Move { from, to, .. } => {
                    self.here_or_in_trash(from)?;
                    self.here_or_in_trash(to)
                }
                Step::Create { path, .. }
                | Step::RemoveDir { path, .. }
                | Step::MakeDir { path, .. } => self.here(path),
            }),
            Request::Checked { request, .. } | Request::Confined { request, .. } => {
                self.request(request)
            }
        }
    }

    /// The file itself, and not what it leads to.
    fn here(&mut self, path: &Path) -> Result<(), Text> {
        let inside = self.judge.has(path);
        self.verdict(path, inside)
    }

    /// The trash may be anywhere, but it has to be one.
    fn here_or_in_trash(&mut self, path: &Path) -> Result<(), Text> {
        let mut inside = self.judge.has(path);
        if inside == Ok(false) && path.file_name().is_some() {
            let trash = self.trash;
            inside = self.judge.dir_of(path).map(|dir| trash.keeps(dir));
        }
        self.verdict(path, inside)
    }

    fn verdict(&self, path: &Path, inside: Result<bool, Text>) -> Result<(), Text> {
        match inside {
            Ok(true) => Ok(()),
            Ok(false) => Err(Text::new("outside-limit-file")
                .with("why", self.limit.refusal())
                .with("path", path.to_string_lossy())),
            Err(why) => {
                let why = Text::new("error-at")
                    .with("path", path.to_string_lossy())
                    .with("why", why);
                Err(Text::new("ops-nothing-touched").with("why", why))
            }
        }
    }
}
