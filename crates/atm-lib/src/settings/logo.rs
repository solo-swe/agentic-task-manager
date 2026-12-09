//! The project's logo: set (kept relative to its working copy), found, or removed.

use std::path::{Component, Path, PathBuf};

use atm_common::Result;
use atm_db::jsongit::logo::{Logo, find_logo, logo_file, normalize};
use atm_db::working::ChangeData;
use serde_json::{Value, json};

use super::{meta_mut, meta_of};
use crate::project::Project;

/// The project's root, where its logo is looked for; none for a store without a working copy.
fn root_of(project: &Project) -> Option<PathBuf> {
    project.store().working_copy().map(Path::to_path_buf)
}

/// `atm project logo`: the logo the project has (set or found), and what `meta.logo` says.
///
/// # Errors
/// A task file that can't be read.
pub fn get_logo(project: &Project) -> Result<(Option<Logo>, Value)> {
    let meta = meta_of(project.store().document()?);
    let found = root_of(project).and_then(|root| find_logo(&root, &meta));
    Ok((found, meta.get("logo").cloned().unwrap_or(Value::Null)))
}

/// `path` relative to `base`, as Python's `relpath` gives it (both absolute; no links read).
fn relative_to(path: &Path, base: &Path) -> String {
    let (path, base): (Vec<Component>, Vec<Component>) =
        (path.components().collect(), base.components().collect());
    let common = path.iter().zip(&base).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".into(); base.len() - common];
    parts.extend(
        path[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    }
}

/// `atm project logo set`: `meta.logo` becomes the image at `path` (absolute, or relative to `cwd`, where atm runs),
/// kept relative to the project's working copy. Returns the path kept.
///
/// # Errors
/// An image the dashboard can't be given (not an SVG, PNG, WebP or ICO, outside the project, missing, too large).
pub fn set_logo(project: &mut Project, path: &str, cwd: &Path) -> Result<String> {
    let relative = match root_of(project) {
        Some(root) => {
            // atm-common's `canonical`: on Windows without `\\?\`, so it compares with the paths under it
            let real_root = atm_common::pathtext::canonical(&root).unwrap_or(root);
            let relative = relative_to(&normalize(&cwd.join(path)), &real_root);
            logo_file(&real_root, &relative)?;
            relative
        }
        None => path.to_string(),
    };
    project.change(|work: &mut ChangeData| {
        meta_mut(&mut work.document).insert("logo".into(), json!(relative));
        Ok(())
    })?;
    Ok(relative)
}

/// `atm project logo unset`: remove `meta.logo`. Returns whether one was set.
///
/// # Errors
/// A store error.
pub fn unset_logo(project: &mut Project) -> Result<bool> {
    project.change(|work: &mut ChangeData| {
        Ok(meta_mut(&mut work.document).shift_remove("logo").is_some())
    })
}

#[cfg(test)]
mod tests;
