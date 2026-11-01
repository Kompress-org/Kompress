#![cfg(all(feature = "host", unix))]
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::{
    io::{AsyncWriteExt, BufReader},
    net::UnixStream,
    time::{Duration, timeout},
};
use ui_guide::{GuideFuture, GuideHost, host::*, protocol::*};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        loop {
            let path = PathBuf::from(format!(
                "/tmp/ui-guide-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("private test directory: {error}"),
            }
        }
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let resolved = self.0.canonicalize().unwrap();
        assert_eq!(resolved.parent().unwrap(), std::path::Path::new("/tmp"));
        assert_eq!(resolved, self.0);
        assert!(
            resolved
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with(&format!("ui-guide-test-{}-", std::process::id()))
        );
        fs::remove_dir_all(&resolved).unwrap();
    }
}
struct FakeHost;
impl GuideHost for FakeHost {
    fn handle(&self, request: GuideRequest) -> GuideFuture<'_> {
        Box::pin(async move {
            match request {
                GuideRequest::ListTables(_) => {
                    Ok(GuideResponse::ListTables(Tables { tables: vec![], truncated: false }))
                }
                _ => Err(GuideError::Denied),
            }
        })
    }
}
async fn ready(path: &std::path::Path) {
    timeout(Duration::from_secs(2), async {
        while !path.exists() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
#[tokio::test(flavor = "current_thread")]
async fn ui_guide_socket_permissions_peer_and_cleanup() {
    let directory = Directory::new();
    let path = directory.0.join("ui-guide-tui-1.sock");
    let task_path = path.clone();
    let task = tokio::spawn(async move { serve(task_path, Arc::new(FakeHost)).await });
    ready(&path).await;
    assert_eq!(fs::metadata(&directory.0).unwrap().mode() & 0o777, 0o700);
    assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
    let stream = connect(&path).await.unwrap();
    let peer = stream.peer_cred().unwrap().uid();
    assert!(peer_allowed(peer, current_uid()));
    assert!(!peer_allowed(current_uid().wrapping_add(1), current_uid()));
    drop(stream);
    let response = request(&path, GuideRequest::ListTables(Empty {}))
        .await
        .unwrap();
    assert!(matches!(response, GuideResponse::ListTables(Tables { tables, .. }) if tables.is_empty()));
    assert_eq!(
        request(&path, GuideRequest::WhereAmI(Empty {}))
            .await
            .unwrap_err(),
        GuideError::Denied
    );
    // Same path cannot replace a live socket; no unlink-before-bind behavior.
    assert!(serve(&path, Arc::new(FakeHost)).await.is_err());
    assert!(path.exists());
    task.abort();
    let _ = task.await;
    assert!(!path.exists());
}
#[test]
fn ui_guide_private_directory_rejects_insecure_or_symlinked_paths() {
    let directory = Directory::new();
    let insecure = directory.0.join("insecure");
    fs::create_dir(&insecure).unwrap();
    fs::set_permissions(&insecure, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(private_directory(&insecure).is_err());
    assert_eq!(fs::metadata(&insecure).unwrap().mode() & 0o777, 0o755);
    let alias = directory.0.join("alias");
    std::os::unix::fs::symlink(&directory.0, &alias).unwrap();
    assert!(private_directory(&alias).is_err());
}
#[tokio::test(flavor = "current_thread")]
async fn ui_guide_socket_rejects_oversized_frame_without_parsing_or_echo() {
    let oversized = vec![b'x'; MAX_MESSAGE_BYTES + 1];
    let error = read_frame(&mut BufReader::new(oversized.as_slice()))
        .await
        .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(!error.to_string().contains(&"x".repeat(20)));
    let mut at_limit = vec![b'x'; MAX_MESSAGE_BYTES];
    at_limit.push(b'\n');
    assert_eq!(
        read_frame(&mut BufReader::new(at_limit.as_slice()))
            .await
            .unwrap()
            .len(),
        MAX_MESSAGE_BYTES
    );
    assert!(
        read_frame(&mut BufReader::new(b"incomplete".as_slice()))
            .await
            .is_err()
    );
}
#[tokio::test(flavor = "current_thread")]
async fn ui_guide_socket_malformed_request_is_constant_error() {
    let directory = Directory::new();
    let path = directory.0.join("ui-guide-tui-2.sock");
    let task_path = path.clone();
    let task = tokio::spawn(async move { serve(task_path, Arc::new(FakeHost)).await });
    ready(&path).await;
    let mut stream = UnixStream::connect(&path).await.unwrap();
    stream
        .write_all(b"{\"tool\":\"SENTINEL_SCRIPT\",\"arguments\":{}}\n")
        .await
        .unwrap();
    let bytes = read_frame(&mut BufReader::new(stream)).await.unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("SENTINEL"));
    assert!(matches!(
        serde_json::from_slice::<WireResponse>(&bytes).unwrap(),
        WireResponse::Error(GuideError::InvalidRequest)
    ));
    task.abort();
    let _ = task.await;
}

#[tokio::test(flavor = "current_thread")]
async fn ui_guide_socket_oversized_request_never_reaches_host() {
    struct CountingHost(Arc<AtomicU64>);
    impl GuideHost for CountingHost {
        fn handle(&self, _request: GuideRequest) -> GuideFuture<'_> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Box::pin(async { Err(GuideError::Internal) })
        }
    }
    let directory = Directory::new();
    let path = directory.0.join("ui-guide-tui-3.sock");
    let calls = Arc::new(AtomicU64::new(0));
    let task_path = path.clone();
    let host = Arc::new(CountingHost(calls.clone()));
    let task = tokio::spawn(async move { serve(task_path, host).await });
    ready(&path).await;
    let mut stream = UnixStream::connect(&path).await.unwrap();
    let mut oversized = vec![b'x'; MAX_MESSAGE_BYTES + 1];
    oversized.push(b'\n');
    // A close while writing is also a successful early rejection.
    let _ = stream.write_all(&oversized).await;
    assert!(
        timeout(
            Duration::from_secs(2),
            read_frame(&mut BufReader::new(stream))
        )
        .await
        .unwrap()
        .is_err()
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    task.abort();
    let _ = task.await;
}
