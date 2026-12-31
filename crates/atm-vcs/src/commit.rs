use std::path::Path;

use atm_common::quote::quoted;
use atm_common::{Error, ProjectPath, Result};

use crate::{GitVcs, LITERAL, WHOLE_TREE, real_path, relative_to};

impl GitVcs {
    pub(crate) fn known(&self, relative: &str) -> bool {
        self.ask(&[LITERAL, "ls-files", "--error-unmatch", "--", relative])
            .is_some()
    }

    /// The files to commit, relative to the repository, from names relative to `cwd` (none: the repository).
    ///
    /// # Errors
    /// A name that would stage more than itself, one outside the repository, a folder, a missing file git doesn't
    /// track.
    pub fn paths(&self, files: &[String], cwd: Option<&Path>) -> Result<Vec<ProjectPath>> {
        let mut picked: Vec<ProjectPath> = Vec::new();
        for name in files {
            if WHOLE_TREE.contains(&name.as_str()) || name.starts_with(':') {
                return Err(Error::Invalid(format!(
                    "atm vcs commit stages only the files you name; {} would stage the whole tree",
                    quoted(name)
                )));
            }
            let full = real_path(&cwd.unwrap_or(&self.root).join(name));
            let relative = relative_to(&full, &real_path(&self.root));
            if relative == "." || relative == ".." || relative.starts_with("../") {
                return Err(Error::Invalid(format!("{name} is outside the repository")));
            }
            if full.is_dir() {
                return Err(Error::Invalid(format!(
                    "{name} is a directory: name the files in it"
                )));
            }
            if !full.exists()
                && !self.known(&relative)
                && self
                    .ask(&["cat-file", "-e", &format!("HEAD:{relative}")])
                    .is_none()
            {
                return Err(Error::failed(format!(
                    "{name}: no such file, and git doesn't track it"
                )));
            }
            let relative = ProjectPath::parse(&relative)?;
            if !picked.contains(&relative) {
                picked.push(relative);
            }
        }
        Ok(picked)
    }

    /// `atm vcs commit --dir` (T-405): every change git sees under each folder (named relative to `cwd`), as `git
    /// status` lists it (renames with both names, new files git doesn't ignore), relative to the repository, in order.
    ///
    /// # Errors
    /// The repository's root or above, a folder outside it, the task folder, a file, a folder with nothing changed.
    pub fn changes_under(
        &self,
        folders: &[String],
        cwd: Option<&Path>,
    ) -> Result<Vec<ProjectPath>> {
        let mut picked: Vec<ProjectPath> = Vec::new();
        for name in folders {
            let full = real_path(&cwd.unwrap_or(&self.root).join(name));
            let relative = relative_to(&full, &real_path(&self.root));
            if relative == "." || relative == ".." || relative.starts_with("../") {
                return Err(Error::Invalid(format!(
                    "--dir {name}: name a folder inside the repository, not the repository itself or above it"
                )));
            }
            if relative == atm_common::TASK_DIR
                || relative.starts_with(&format!("{}/", atm_common::TASK_DIR))
            {
                return Err(Error::Invalid(format!(
                    "--dir {name}: the task folder isn't committed this way (tasks.json goes with every commit)"
                )));
            }
            if full.is_file() {
                return Err(Error::Invalid(format!(
                    "--dir {name} is a file: name it with --file"
                )));
            }
            let status = self.step(
                &[
                    LITERAL,
                    "status",
                    "--porcelain",
                    "-z",
                    "--untracked-files=all",
                    "--",
                    &relative,
                ],
                true,
            )?;
            let entries: Vec<&str> = status.split('\0').filter(|e| !e.is_empty()).collect();
            let mut found: Vec<String> = Vec::new();
            let mut i = 0;
            while i < entries.len() {
                let entry = entries[i];
                i += 1;
                if entry.len() < 4 {
                    continue;
                }
                let (code, path) = (&entry[..2], &entry[3..]);
                found.push(path.to_string());
                if code.contains('R') || code.contains('C') {
                    if let Some(old) = entries.get(i) {
                        found.push((*old).to_string());
                    }
                    i += 1;
                }
            }
            found.retain(|p| *p == relative || p.starts_with(&format!("{relative}/")));
            if found.is_empty() {
                return Err(Error::failed(format!(
                    "--dir {name}: nothing changed under it"
                )));
            }
            for path in found {
                let path = ProjectPath::parse(&path)?;
                if !picked.contains(&path) {
                    picked.push(path);
                }
            }
        }
        Ok(picked)
    }

    /// Commit exactly `files` (relative to the repository); whatever else is staged stays staged and out of this
    /// commit. Returns the new commit's SHA.
    ///
    /// # Errors
    /// What git says when it refuses (a hook, nothing to commit).
    pub fn commit(&self, files: &[ProjectPath], message: &str) -> Result<atm_common::ObjectId> {
        let to_add: Vec<&str> = files
            .iter()
            .map(ProjectPath::as_str)
            .filter(|f| self.known(f) || std::fs::symlink_metadata(self.root.join(f)).is_ok())
            .collect();
        if !to_add.is_empty() {
            let mut args = vec![LITERAL, "add", "-A", "--"];
            args.extend(to_add);
            self.step(&args, false)?;
        }
        let mut args = vec![LITERAL, "commit", "-q", "-m", message, "--"];
        args.extend(files.iter().map(ProjectPath::as_str));
        self.step(&args, false)?;
        atm_common::ObjectId::parse(&self.step(&["rev-parse", "HEAD"], false)?)
    }

    /// Each of `paths`, a file or a folder, exactly as `HEAD` has it, in the index and the working copy: what it has
    /// put back, and what it hasn't (a new file, staged or not) gone. What a clone following a store switch it hasn't
    /// pulled leaves of the stores it left, so the pull goes in cleanly (ADR-022 §8).
    ///
    /// # Errors
    /// What git says when it refuses; a file that can't be removed.
    pub fn put_back_as_head(&self, paths: &[ProjectPath]) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        let names: Vec<&str> = paths.iter().map(ProjectPath::as_str).collect();
        let mut unstage = vec![
            LITERAL,
            "rm",
            "-r",
            "-q",
            "--cached",
            "--ignore-unmatch",
            "--",
        ];
        unstage.extend(&names);
        self.step(&unstage, false)?;
        for name in &names {
            let full = self.root.join(name);
            let removed = if full.is_dir() {
                std::fs::remove_dir_all(&full)
            } else {
                std::fs::remove_file(&full)
            };
            match removed {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(Error::failed(format!("{name}: {e}")));
                }
                _ => {}
            }
        }
        let in_head: Vec<&str> = names
            .into_iter()
            .filter(|name| {
                self.ask(&[LITERAL, "ls-tree", "--name-only", "HEAD", "--", name])
                    .is_some_and(|listed| !listed.trim().is_empty())
            })
            .collect();
        if in_head.is_empty() {
            return Ok(());
        }
        let mut checkout = vec![LITERAL, "checkout", "HEAD", "--"];
        checkout.extend(in_head);
        self.step(&checkout, false).map(|_| ())
    }
}

#[cfg(test)]
mod tests;
