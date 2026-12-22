//! Copy, move, trash and undo. Knows nothing of the interface.

mod control;
mod copy;
mod device;
mod engine;
mod journal;
mod meta;
mod mode;
mod queue;
mod rename;
mod sys;
mod trash;
mod unpack;

pub use control::{Answer, Choice, Conflict, Control, Progress};
pub use device::{Device, device};
pub use engine::{Engine, Item, Mode, Moved, Report, Request, outermost};
pub use journal::{Journal, Step};
pub use meta::Stat;
pub use mode::ModeChange;
pub use queue::{Event, JobState, JobView, Queue};
pub use sys::{Real, Sys};
pub use trash::Trash;

use std::io;

/// Errors of the system, in the language of the interface.
pub fn explain(error: &io::Error) -> String {
    use rustix::io::Errno;
    let Some(code) = error.raw_os_error() else {
        return error.to_string();
    };
    match Errno::from_raw_os_error(code) {
        Errno::NOSPC => "no queda espacio en el disco",
        Errno::DQUOT => "se ha agotado la cuota de disco",
        Errno::ACCESS => "permiso denegado",
        Errno::PERM => "operación no permitida",
        Errno::NOENT => "no existe",
        Errno::EXIST => "ya existe",
        Errno::ROFS => "el sistema de ficheros es de solo lectura",
        Errno::IO => "error de lectura o escritura del disco",
        Errno::NOTEMPTY => "el directorio no está vacío",
        Errno::BUSY => "está en uso",
        Errno::NAMETOOLONG => "el nombre es demasiado largo",
        Errno::NOTDIR => "no es un directorio",
        Errno::ISDIR => "es un directorio",
        Errno::FBIG => "demasiado grande para ese sistema de ficheros",
        Errno::XDEV => "está en otro sistema de ficheros",
        Errno::MFILE | Errno::NFILE => "demasiados ficheros abiertos",
        Errno::INVAL => "el sistema de ficheros no lo admite",
        _ => return error.to_string(),
    }
    .into()
}
