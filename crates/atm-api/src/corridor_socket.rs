//! corridor's socket for real (ATM-1033): made owner-only in a folder made owner-only, served by corridor on tokio,
//! removed when the server stops if it is still its own. Where it is, what is done about a file already there and
//! every call's answer are `corridor_link`'s, unit-tested.

use std::fs::{Permissions, remove_file, set_permissions, symlink_metadata};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use atm_protocol::{AtmProtocol, Call, Reply};
use corridor::remote::{Ctx, Handle};

use crate::corridor_link::{CorridorLink, SocketFile, SocketPlan};

impl Handle<AtmProtocol> for CorridorLink {
    async fn call(&self, call: Call, _: &Ctx) -> Result<Reply, corridor::RemoteError> {
        self.answer(call).await
    }
}

/// The socket a server opened: its path, and its inode, so it removes only its own.
pub(crate) struct OpenSocket(PathBuf, u64);

impl OpenSocket {
    /// The socket at `path`, served by `link` from now on in the tokio runtime this runs in.
    pub(crate) fn open(path: &Path, link: CorridorLink) -> std::io::Result<Self> {
        let folder = path.parent().unwrap_or(path);
        std::fs::create_dir_all(folder)?;
        set_permissions(folder, Permissions::from_mode(0o700))?;
        let kind = symlink_metadata(path)
            .ok()
            .map(|m| m.file_type().is_socket());
        let answering = || std::os::unix::net::UnixStream::connect(path).is_ok();
        match SocketPlan::for_file(SocketFile::of(kind, answering)) {
            SocketPlan::Leave(why) => return Err(std::io::Error::other(why)),
            SocketPlan::ReplaceStale => remove_file(path)?,
            SocketPlan::Bind => {}
        }
        let listener = tokio::net::UnixListener::bind(path)?;
        set_permissions(path, Permissions::from_mode(0o600))?;
        let inode = symlink_metadata(path)?.ino();
        tokio::spawn(corridor::remote::serve::<AtmProtocol, _>(listener, link));
        Ok(Self(path.to_path_buf(), inode))
    }

    /// Remove the socket opened, if one was, unless another has taken its place.
    pub(crate) fn close(socket: Option<Self>) {
        if let Some(Self(path, inode)) = socket
            && symlink_metadata(&path).is_ok_and(|m| m.ino() == inode)
        {
            let _ = remove_file(&path);
        }
    }
}
