//! Private same-user JSON-lines transport. No IP transport and no payload logs.
use crate::{GuideHost, protocol::*};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[cfg(unix)]
mod unix {
    use super::*;
    use crate::types::{ClientKind, GuideError};
    use std::{
        fs::{self, DirBuilder},
        io,
        os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt},
    };
    use tokio::{
        io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::{UnixListener, UnixStream},
        task::JoinSet,
        time::{Duration, timeout},
    };

    pub fn current_uid() -> u32 {
        // SAFETY: geteuid has no arguments and cannot fail.
        unsafe { libc::geteuid() }
    }
    fn denied() -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "private guide socket required",
        )
    }
    pub fn peer_allowed(peer: u32, owner: u32) -> bool {
        peer == owner
    }
    /// Refuses symlinks, foreign ownership, and group/other access. Never chmods
    /// an existing directory, and creates a fresh one with private permissions.
    pub fn private_directory(path: &Path) -> io::Result<()> {
        match DirBuilder::new().mode(0o700).create(path) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
        check_private_directory(path)
    }
    fn check_private_directory(path: &Path) -> io::Result<()> {
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.is_dir() || metadata.uid() != current_uid() || metadata.mode() & 0o077 != 0 {
            return Err(denied());
        }
        Ok(())
    }
    pub fn runtime_directory() -> io::Result<PathBuf> {
        if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
            let runtime = PathBuf::from(runtime);
            if runtime.is_absolute() {
                if let Ok(meta) = fs::symlink_metadata(&runtime) {
                    if meta.is_dir() && meta.uid() == current_uid() && meta.mode() & 0o077 == 0 {
                        let directory = runtime.join("kompress");
                        private_directory(&directory)?;
                        return Ok(directory);
                    }
                }
            }
        }
        let directory = PathBuf::from(format!("/tmp/kompress-ui-guide-{}", current_uid()));
        private_directory(&directory)?;
        Ok(directory)
    }
    pub fn socket_path(client: ClientKind) -> io::Result<PathBuf> {
        Ok(runtime_directory()?.join(format!(
            "ui-guide-{}-{}.sock",
            client.as_str(),
            std::process::id()
        )))
    }
    struct SocketGuard {
        path: PathBuf,
        device: u64,
        inode: u64,
    }
    impl Drop for SocketGuard {
        fn drop(&mut self) {
            if let Ok(metadata) = fs::symlink_metadata(&self.path) {
                if metadata.dev() == self.device && metadata.ino() == self.inode {
                    let _ = fs::remove_file(&self.path);
                }
            }
        }
    }
    /// Read up to 64 KiB without allocating for an attacker-controlled line size.
    /// EOF before newline is invalid. The delimiter is not part of the limit.
    pub async fn read_frame<R: AsyncBufRead + Unpin>(reader: &mut R) -> io::Result<Vec<u8>> {
        let mut frame = Vec::new();
        loop {
            let buffer = reader.fill_buf().await?;
            if buffer.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "incomplete guide frame",
                ));
            }
            let newline = buffer.iter().position(|b| *b == b'\n');
            let count = newline.unwrap_or(buffer.len());
            if frame.len() + count > MAX_MESSAGE_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "guide frame too large",
                ));
            }
            frame.extend_from_slice(&buffer[..count]);
            reader.consume(count + usize::from(newline.is_some()));
            if newline.is_some() {
                return Ok(frame);
            }
        }
    }
    async fn connection(stream: UnixStream, host: Arc<dyn GuideHost>) -> io::Result<()> {
        if !peer_allowed(stream.peer_cred()?.uid(), current_uid()) {
            return Err(denied());
        }
        let (read, mut write) = stream.into_split();
        let frame = read_frame(&mut BufReader::new(read)).await?;
        let result = match GuideRequest::parse(&frame) {
            Ok(request) => {
                let name = request.tool_name();
                match host.handle(request).await {
                    Ok(response) if response.tool_name() == name => WireResponse::Ok(response),
                    Ok(_) => WireResponse::Error(GuideError::Internal),
                    Err(error) => WireResponse::Error(error),
                }
            }
            Err(error) => WireResponse::Error(error),
        };
        let mut bytes = serde_json::to_vec(&result)
            .map_err(|_| io::Error::other("guide serialization failed"))?;
        if bytes.len() > MAX_MESSAGE_BYTES {
            bytes = serde_json::to_vec(&WireResponse::Error(GuideError::Internal))
                .expect("fixed error");
        }
        bytes.push(b'\n');
        write.write_all(&bytes).await?;
        write.shutdown().await
    }
    /// Drop/abort this future during client shutdown to unlink the socket.
    /// Never unlinks an existing socket; a duplicate listener fails closed.
    pub async fn serve(path: impl AsRef<Path>, host: Arc<dyn GuideHost>) -> io::Result<()> {
        let path = path.as_ref();
        private_directory(path.parent().ok_or_else(denied)?)?;
        let listener = UnixListener::bind(path)?;
        let metadata = fs::symlink_metadata(path)?;
        let _guard = SocketGuard {
            path: path.into(),
            device: metadata.dev(),
            inode: metadata.ino(),
        };
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        let mut tasks = JoinSet::new();
        loop {
            tokio::select! {
                accepted = listener.accept(), if tasks.len() < 32 => {
                    let (stream, _) = accepted?; let host = host.clone();
                    tasks.spawn(async move { let _ = timeout(Duration::from_secs(15), connection(stream, host)).await; });
                }
                Some(_) = tasks.join_next(), if !tasks.is_empty() => (),
            }
        }
    }
    fn socket_metadata(path: &Path) -> io::Result<()> {
        check_private_directory(path.parent().ok_or_else(denied)?)?;
        let meta = fs::symlink_metadata(path)?;
        if !meta.file_type().is_socket() || meta.uid() != current_uid() || meta.mode() & 0o077 != 0
        {
            return Err(denied());
        }
        Ok(())
    }
    pub async fn connect(path: &Path) -> io::Result<UnixStream> {
        socket_metadata(path)?;
        let stream = timeout(Duration::from_secs(1), UnixStream::connect(path))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "guide connection timed out"))??;
        if !peer_allowed(stream.peer_cred()?.uid(), current_uid()) {
            return Err(denied());
        }
        Ok(stream)
    }
    /// Explicit environment path wins; otherwise select the newest live socket
    /// of the requested client kind, checking ownership and peer credentials.
    pub async fn discover(client: Option<ClientKind>) -> io::Result<PathBuf> {
        if let Some(path) = std::env::var_os("KOMPRESS_UI_GUIDE_SOCKET") {
            let path = PathBuf::from(path);
            connect(&path).await?;
            return Ok(path);
        }
        let mut candidates = Vec::new();
        for entry in fs::read_dir(runtime_directory()?)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(body) = name
                .strip_prefix("ui-guide-")
                .and_then(|s| s.strip_suffix(".sock"))
            else {
                continue;
            };
            let Some((kind, pid)) = body.rsplit_once('-') else {
                continue;
            };
            let Ok(kind) = kind.parse::<ClientKind>() else {
                continue;
            };
            if pid.parse::<u32>().ok().filter(|pid| *pid > 0).is_none()
                || client.is_some_and(|c| c != kind)
            {
                continue;
            }
            if socket_metadata(&entry.path()).is_ok() {
                if let Ok(modified) = entry.metadata().and_then(|m| m.modified()) {
                    candidates.push((modified, entry.path()));
                }
            }
        }
        candidates.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, path) in candidates {
            if connect(&path).await.is_ok() {
                return Ok(path);
            }
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no live guide client",
        ))
    }
    pub async fn request(path: &Path, request: GuideRequest) -> Result<GuideResponse, GuideError> {
        request.validate()?;
        let expected = request.tool_name();
        let operation = async {
            let mut stream = connect(path).await.map_err(|_| GuideError::Unavailable)?;
            let mut bytes = serde_json::to_vec(&request).map_err(|_| GuideError::InvalidRequest)?;
            if bytes.len() > MAX_MESSAGE_BYTES {
                return Err(GuideError::InvalidRequest);
            }
            bytes.push(b'\n');
            stream
                .write_all(&bytes)
                .await
                .map_err(|_| GuideError::Unavailable)?;
            let bytes = read_frame(&mut BufReader::new(stream))
                .await
                .map_err(|_| GuideError::Unavailable)?;
            match serde_json::from_slice::<WireResponse>(&bytes)
                .map_err(|_| GuideError::InvalidRequest)?
            {
                WireResponse::Ok(response) if response.tool_name() == expected => Ok(response),
                WireResponse::Ok(_) => Err(GuideError::InvalidRequest),
                WireResponse::Error(error) => Err(error),
            }
        };
        timeout(Duration::from_secs(15), operation)
            .await
            .map_err(|_| GuideError::Unavailable)?
    }
}
#[cfg(unix)]
pub use unix::*;

/// Unix sockets are opt-in client infrastructure; other platforms do nothing.
#[cfg(not(unix))]
pub async fn serve(_path: impl AsRef<Path>, _host: Arc<dyn GuideHost>) -> std::io::Result<()> {
    Ok(())
}
#[cfg(not(unix))]
pub async fn discover(_client: Option<crate::types::ClientKind>) -> std::io::Result<PathBuf> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Unix only",
    ))
}
#[cfg(not(unix))]
pub async fn request(
    _path: &Path,
    _request: GuideRequest,
) -> Result<GuideResponse, crate::types::GuideError> {
    Err(crate::types::GuideError::Unavailable)
}

#[cfg(not(unix))]
pub fn socket_path(_client: crate::types::ClientKind) -> std::io::Result<PathBuf> {
    Ok(PathBuf::new())
}

/// Preferred client entry point: the default config cannot open a listener.
pub async fn serve_enabled(
    config: &crate::snapshot::UiGuideConfig,
    client: crate::types::ClientKind,
    host: Arc<dyn GuideHost>,
) -> std::io::Result<()> {
    if !config.enabled {
        return Ok(());
    }
    serve(socket_path(client)?, host).await
}
