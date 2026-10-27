//! Cloud repositories and this computer: bringing one here as a local project, and keeping the two
//! linked.
//!
//! - `location`: the folder repositories go in (chosen in the settings, or a default per platform)
//!   and the folder one repository goes into
//! - `links`: which cloud repositories already have a local project
//! - `rename`: renaming a repository, with the address its local projects sync with

mod links;
mod location;
mod rename;

pub use links::local_links;
pub use rename::rename_repo;
pub use location::{import_dir, target_folder, ImportDirView};
