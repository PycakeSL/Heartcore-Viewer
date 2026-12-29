//! The media plugins' pack over a real local HTTP server: byte integrity,
//! archive validation, and packs a running viewer still uses; and the list of
//! the published versions.

use aurora_updater::{Cancel, Failure, feed::Source, media_pack, release};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("aurora-updater-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).expect("test directory");
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        assert!(self.0.parent() == Some(std::env::temp_dir().as_path()));
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Server {
    base: String,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
fn bind() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("loopback");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    (listener, base)
}
impl Server {
    fn new(routes: HashMap<String, Vec<u8>>) -> Self {
        let (listener, base) = bind();
        Self::start(listener, base, routes)
    }
    fn start(listener: TcpListener, base: String, routes: HashMap<String, Vec<u8>>) -> Self {
        listener.set_nonblocking(true).expect("nonblocking");
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                if let Ok((mut socket, _)) = listener.accept() {
                    // Windows accepts can inherit the listener's nonblocking
                    // mode; wait for request bytes rather than closing early.
                    socket.set_nonblocking(false).expect("blocking connection");
                    socket.set_read_timeout(Some(Duration::from_secs(2))).expect("timeout");
                    let mut data = Vec::new();
                    let mut buffer = [0_u8; 1024];
                    while data.len() < 8192 && !data.ends_with(b"\r\n\r\n") {
                        match socket.read(&mut buffer) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => data.extend_from_slice(&buffer[..n]),
                        }
                    }
                    if !data.is_empty() {
                        let request = String::from_utf8_lossy(&data);
                        let path = request.split_whitespace().nth(1).unwrap_or("");
                        let (status, body) = match routes.get(path) {
                            Some(body) => ("200 OK", body.as_slice()),
                            None => ("404 Not Found", b"missing".as_slice()),
                        };
                        let mut response =
                            format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
                        response.extend_from_slice(body);
                        let _ = socket.write_all(&response);
                        let _ = socket.shutdown(std::net::Shutdown::Write);
                        // Drain the peer before dropping the socket: closing with
                        // unread bytes can reset the connection on Windows.
                        while matches!(socket.read(&mut buffer), Ok(n) if n > 0) {}
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        });
        Self {
            base,
            stop,
            thread: Some(thread),
        }
    }
    fn source(&self) -> Source {
        Source::local(&format!("{}/releases", self.base)).expect("test feed")
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.join().expect("HTTP thread");
        }
    }
}

fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(future)
}
fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, value) in entries {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .expect("ZIP member");
        writer.write_all(value).expect("ZIP data");
    }
    writer.finish().expect("ZIP").into_inner()
}
fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A media pack path written with the names of the Windows pack, in the
/// names of this system's pack.
fn os(path: &str) -> String {
    if cfg!(target_os = "linux") {
        path.replace("windows-x64", "linux-x64")
            .replace("SLPlugin.exe", "SLPlugin")
            .replace("media_plugin_libvlc.dll", "libmedia_plugin_gstreamer.so")
            .replace("media_plugin_cef.dll", "libmedia_plugin_cef.so")
    } else if cfg!(target_os = "macos") {
        // SLPlugin.app, its plugins in its Contents/Frameworks
        path.replace("windows-x64", "macos-universal")
            .replace("llplugin/SLPlugin.exe", "llplugin/SLPlugin.app/Contents/MacOS/SLPlugin")
            .replace(
                "llplugin/media_plugin_libvlc.dll",
                "llplugin/SLPlugin.app/Contents/Frameworks/media_plugin_libvlc.dylib",
            )
            .replace(
                "llplugin/media_plugin_cef.dll",
                "llplugin/SLPlugin.app/Contents/Frameworks/media_plugin_cef.dylib",
            )
    } else {
        path.to_string()
    }
}

fn pack_route() -> String {
    os("/download/media-plugins-2/Aurora-Media-Plugins-2-windows-x64.zip")
}

fn pack_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let named: Vec<(String, &[u8])> = entries.iter().map(|(name, value)| (os(name), *value)).collect();
    zip(&named.iter().map(|(name, value)| (name.as_str(), *value)).collect::<Vec<_>>())
}

fn pack_zip(with_cef: bool) -> Vec<u8> {
    let mut entries: Vec<(&str, &[u8])> = vec![
        (
            "Aurora-Media-Plugins-2-windows-x64/aurora-media-plugins.json",
            br#"{"schema":1,"version":"2"}"#,
        ),
        ("Aurora-Media-Plugins-2-windows-x64/llplugin/SLPlugin.exe", b"launcher"),
        ("Aurora-Media-Plugins-2-windows-x64/llplugin/media_plugin_libvlc.dll", b"vlc"),
        ("Aurora-Media-Plugins-2-windows-x64/llplugin/locales/fr.pak", b"fr"),
    ];
    if with_cef {
        entries.push(("Aurora-Media-Plugins-2-windows-x64/llplugin/media_plugin_cef.dll", b"cef"));
    }
    pack_archive(&entries)
}

fn pack(bytes: &[u8], sha256: String) -> media_pack::Pack {
    media_pack::Pack {
        version: "2",
        size: bytes.len() as u64,
        sha256: Box::leak(sha256.into_boxed_str()),
    }
}

/// Folders of `root` whose name starts with a dot (staging, trash).
fn hidden(root: &Path) -> usize {
    fs::read_dir(root)
        .expect("root")
        .filter(|e| {
            let e = e.as_ref().expect("entry");
            e.path().is_dir() && e.file_name().to_string_lossy().starts_with('.')
        })
        .count()
}

#[test]
fn media_pack_installs_once_and_replaces_what_older_viewers_left() {
    let bytes = pack_zip(true);
    let pack = pack(&bytes, digest(&bytes));
    let server = Server::new(HashMap::from([(pack_route(), bytes)]));
    let temp = Temp::new();
    let root = temp.0.join("media-plugins");
    let older = root.join(os("1/llplugin/SLPlugin.exe"));
    fs::create_dir_all(older.parent().expect("folder")).expect("older pack");
    fs::write(older, b"old").expect("older pack");
    fs::create_dir_all(root.join(".staging-interrupted")).expect("leftover");
    fs::write(root.join(".staging-interrupted/download.zip"), b"partial").expect("leftover");
    assert!(media_pack::installed(&root, &pack).is_none());
    let dir = run(media_pack::install(&server.source(), &pack, &root, &Cancel::default(), |_| {})).expect("installed pack");
    assert_eq!(dir, root.join("2"));
    assert_eq!(media_pack::installed(&root, &pack), Some(root.join("2")));
    assert_eq!(fs::read(dir.join(os("llplugin/SLPlugin.exe"))).expect("launcher"), b"launcher");
    assert_eq!(fs::read(dir.join("llplugin/locales/fr.pak")).expect("resource"), b"fr");
    assert!(!root.join("1").exists(), "the pack of an older viewer is removed");
    // the staging folder is deleted on its own thread
    for _ in 0..100 {
        if hidden(&root) == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(hidden(&root), 0);
    // an installed pack asks nothing of the network
    drop(server);
    let offline = Source::local("http://127.0.0.1:9/releases").expect("feed");
    assert_eq!(
        run(media_pack::install(&offline, &pack, &root, &Cancel::default(), |_| {})).expect("already installed"),
        root.join("2")
    );
    // the same version built again is another archive: it replaces the folder
    let rebuilt = pack_archive(&[
        (
            "Aurora-Media-Plugins-2-windows-x64/aurora-media-plugins.json",
            br#"{"schema":1,"version":"2"}"#,
        ),
        ("Aurora-Media-Plugins-2-windows-x64/llplugin/SLPlugin.exe", b"launcher built again"),
        ("Aurora-Media-Plugins-2-windows-x64/llplugin/media_plugin_libvlc.dll", b"vlc"),
        ("Aurora-Media-Plugins-2-windows-x64/llplugin/media_plugin_cef.dll", b"cef"),
    ]);
    let rebuilt_pack = self::pack(&rebuilt, digest(&rebuilt));
    assert!(media_pack::installed(&root, &rebuilt_pack).is_none());
    let server = Server::new(HashMap::from([(pack_route(), rebuilt)]));
    run(media_pack::install(
        &server.source(),
        &rebuilt_pack,
        &root,
        &Cancel::default(),
        |_| {},
    ))
    .expect("rebuilt pack");
    assert_eq!(media_pack::installed(&root, &rebuilt_pack), Some(root.join("2")));
    assert!(media_pack::installed(&root, &pack).is_none());
    assert_eq!(
        fs::read(root.join(os("2/llplugin/SLPlugin.exe"))).expect("launcher"),
        b"launcher built again"
    );
    assert!(!root.join("2/llplugin/locales").exists(), "nothing of the replaced folder is left");
}

#[cfg(unix)]
#[test]
fn media_pack_programs_stay_executable_without_setuid() {
    use std::os::unix::fs::PermissionsExt;
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let plain = zip::write::SimpleFileOptions::default();
    for (name, value, options) in [
        (
            "Aurora-Media-Plugins-2-windows-x64/aurora-media-plugins.json",
            &br#"{"schema":1,"version":"2"}"#[..],
            plain,
        ),
        (
            "Aurora-Media-Plugins-2-windows-x64/llplugin/SLPlugin.exe",
            b"launcher",
            plain.unix_permissions(0o755),
        ),
        (
            "Aurora-Media-Plugins-2-windows-x64/llplugin/media_plugin_libvlc.dll",
            b"video",
            plain,
        ),
        ("Aurora-Media-Plugins-2-windows-x64/llplugin/media_plugin_cef.dll", b"cef", plain),
        (
            "Aurora-Media-Plugins-2-windows-x64/llplugin/chrome-sandbox",
            b"sandbox",
            plain.unix_permissions(0o4755),
        ),
    ] {
        writer.start_file(os(name), options).expect("ZIP member");
        writer.write_all(value).expect("ZIP data");
    }
    let bytes = writer.finish().expect("ZIP").into_inner();
    let pack = pack(&bytes, digest(&bytes));
    let server = Server::new(HashMap::from([(pack_route(), bytes)]));
    let temp = Temp::new();
    let root = temp.0.join("media-plugins");
    let dir = run(media_pack::install(&server.source(), &pack, &root, &Cancel::default(), |_| {})).expect("installed pack");
    let mode = |name: &str| fs::metadata(dir.join(os(name))).expect("installed file").permissions().mode() & 0o7777;
    assert_eq!(mode("llplugin/SLPlugin.exe"), 0o755);
    assert_eq!(mode("llplugin/chrome-sandbox"), 0o755, "never setuid from an archive");
    assert_eq!(mode("llplugin/media_plugin_cef.dll") & 0o111, 0);
}

/// A viewer still running holds a shared lock on `.in-use-<version>`: its pack
/// is neither removed nor replaced under it, on Linux and macOS as well,
/// where nothing refuses to rename a folder in use.
#[test]
fn media_pack_of_a_running_viewer_stays_whole() {
    let bytes = pack_zip(true);
    let pack = pack(&bytes, digest(&bytes));
    let temp = Temp::new();
    let root = temp.0.join("media-plugins");
    let older = root.join(os("1/llplugin/SLPlugin.exe"));
    fs::create_dir_all(older.parent().expect("folder")).expect("older pack");
    fs::write(&older, b"old").expect("older pack");
    let damaged = root.join(os("2/llplugin/SLPlugin.exe"));
    fs::create_dir_all(damaged.parent().expect("folder")).expect("damaged pack");
    fs::write(&damaged, b"damaged").expect("damaged pack");
    let in_use = |version: &str| {
        let file = fs::File::create(root.join(format!(".in-use-{version}"))).expect("lock file");
        file.try_lock_shared().expect("running viewer");
        file
    };
    let (older_viewer, same_viewer) = (in_use("1"), in_use("2"));
    let server = Server::new(HashMap::from([(pack_route(), bytes)]));
    let outcome = run(media_pack::install(&server.source(), &pack, &root, &Cancel::default(), |_| {}));
    assert!(matches!(outcome, Err(Failure::Package)), "install outcome: {outcome:?}");
    assert_eq!(fs::read(&damaged).expect("kept"), b"damaged", "a pack in use is not replaced");
    drop(same_viewer);
    let dir = run(media_pack::install(&server.source(), &pack, &root, &Cancel::default(), |_| {})).expect("installed pack");
    assert_eq!(fs::read(dir.join(os("llplugin/SLPlugin.exe"))).expect("launcher"), b"launcher");
    assert_eq!(fs::read(&older).expect("kept"), b"old", "an older viewer keeps its pack");
    drop(older_viewer);
}

#[test]
fn media_pack_is_refused_when_altered_incomplete_or_being_installed() {
    let bytes = pack_zip(true);
    let incomplete = pack_zip(false);
    for (served, pack, expected) in [
        (bytes.clone(), pack(&bytes, "0".repeat(64)), Failure::Integrity),
        (
            bytes.clone(),
            media_pack::Pack {
                size: bytes.len() as u64 + 1,
                ..pack(&bytes, digest(&bytes))
            },
            Failure::Integrity,
        ),
        (incomplete.clone(), pack(&incomplete, digest(&incomplete)), Failure::Package),
    ] {
        let server = Server::new(HashMap::from([(pack_route(), served)]));
        let temp = Temp::new();
        let root = temp.0.join("media-plugins");
        let outcome = run(media_pack::install(&server.source(), &pack, &root, &Cancel::default(), |_| {}));
        assert!(
            matches!(
                (&outcome, expected),
                (Err(Failure::Integrity), Failure::Integrity) | (Err(Failure::Package), Failure::Package)
            ),
            "install outcome: {outcome:?}"
        );
        assert!(media_pack::installed(&root, &pack).is_none());
        assert!(!root.join("2").exists());
    }
    // a second viewer does not download while the first one installs
    let pack = pack(&bytes, digest(&bytes));
    let server = Server::new(HashMap::from([(pack_route(), bytes)]));
    let temp = Temp::new();
    let root = temp.0.join("media-plugins");
    fs::create_dir_all(&root).expect("root");
    let lock = fs::File::create(root.join(".lock")).expect("lock file");
    lock.try_lock().expect("first viewer");
    let outcome = run(media_pack::install(&server.source(), &pack, &root, &Cancel::default(), |_| {}));
    assert!(matches!(outcome, Err(Failure::Busy)), "install outcome: {outcome:?}");
    assert_eq!(hidden(&root), 0);
}

#[test]
fn a_newer_version_is_found_in_the_list_of_releases() {
    let version = |text| release::Version::of_build(text).expect("version");
    let list = os(r#"[
        {"tag_name": "media-plugins-1", "assets": [{"name": "Aurora-Media-Plugins-1-windows-x64.zip"}]},
        {"tag_name": "v0.3.0", "draft": false, "assets": [{"name": "Heartcore-Viewer-0.3.0-windows-x64.zip"}]},
        {"tag_name": "v0.2.0", "draft": false, "assets": [{"name": "Heartcore-Viewer-0.2.0-windows-x64.zip"}]}
    ]"#);
    let server = Server::new(HashMap::from([("/releases".to_owned(), list.into_bytes())]));
    let source = server.source();
    let newer = |current| run(release::newer(&source, version(current))).expect("answer");
    assert_eq!(newer("0.2.0"), Some(version("0.3.0")));
    assert_eq!(newer("0.3.0"), None, "the newest version is not told of itself");
    assert_eq!(newer("0.4.0"), None);
    // a server that answers something else is an error, never a version
    let silent = Server::new(HashMap::new());
    assert!(run(release::newer(&silent.source(), version("0.2.0"))).is_err());
}

#[test]
#[ignore = "asks GitHub for Heartcore's releases"]
fn the_published_versions_are_found() {
    let version = release::Version::of_build("0.1.0").expect("version");
    let found = run(release::newer(&Source::default(), version)).expect("answer");
    println!("above 0.1.0: {found:?}");
    assert!(found > Some(version));
}
