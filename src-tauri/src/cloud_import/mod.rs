//! Bringing a cloud repository to this computer as a local project.
//!
//! - `location`: the folder repositories go in (chosen in the settings, or a default per platform)
//!   and the folder one repository goes into
//! - `links`: which cloud repositories already have a local project

mod links;
mod location;

pub use links::local_links;
pub use location::{import_dir, target_folder, ImportDirView};
