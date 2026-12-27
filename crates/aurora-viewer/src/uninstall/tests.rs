use super::*;

/// A computer in memory: what it holds, and what was asked of it.
#[derive(Default)]
struct Fake {
    links: Vec<String>,
    links_fail: Option<String>,
    notification: Option<String>,
    /// (service, account) entries held.
    secrets: Vec<(String, String)>,
    secret_fail: Option<String>,
    calls: Vec<String>,
}

impl System for Fake {
    fn links(&self) -> Vec<String> {
        self.links.clone()
    }

    fn remove_links(&mut self) -> Result<(), String> {
        self.calls.push("links".into());
        match self.links_fail.clone() {
            Some(e) => Err(e),
            None => {
                self.links.clear();
                Ok(())
            }
        }
    }

    fn notification_id(&self) -> Option<String> {
        self.notification.clone()
    }

    fn remove_notification_id(&mut self) -> Result<(), String> {
        self.calls.push("notification".into());
        self.notification = None;
        Ok(())
    }

    fn delete_secret(&mut self, service: &str, account: &str) -> Result<bool, String> {
        self.calls.push(format!("secret {service} / {account}"));
        if let Some(e) = &self.secret_fail
            && service == crate::cache_key::STORE_ENTRY.0
        {
            return Err(e.clone());
        }
        let before = self.secrets.len();
        self.secrets.retain(|(s, a)| !(s == service && a == account));
        Ok(self.secrets.len() < before)
    }
}

fn login(grid: &str, user: &str) -> Login {
    Login {
        grid: grid.into(),
        user: user.into(),
    }
}

const AGNI: &str = aurora_net::login::SL_MAIN_GRID;
const ADITI: &str = aurora_net::login::SL_BETA_GRID;

#[test]
fn the_plan_lists_only_what_is_ours_and_each_login_once() {
    let fake = Fake {
        links: vec![r"HKEY_CURRENT_USER\Software\Classes\secondlife".into()],
        notification: Some("AppUserModelId".into()),
        ..Default::default()
    };
    let logins = [
        login(AGNI, "Jane Resident"),
        // the same account, as the store names it: once
        login(AGNI, " jane resident "),
        login(ADITI, "Jane Resident"),
        login(AGNI, "  "),
    ];
    let plan = plan(&fake, &logins);
    assert_eq!(
        plan.parts,
        [
            Part::Links(vec![r"HKEY_CURRENT_USER\Software\Classes\secondlife".into()]),
            Part::NotificationId("AppUserModelId".into()),
            Part::Secret(Secret::CacheKey),
            Part::Secret(Secret::Password(login(AGNI, "Jane Resident"))),
            Part::Secret(Secret::SecondFactor(login(AGNI, "Jane Resident"))),
            Part::Secret(Secret::Password(login(ADITI, "Jane Resident"))),
            Part::Secret(Secret::SecondFactor(login(ADITI, "Jane Resident"))),
            Part::Secret(Secret::Proxy),
            Part::Secret(Secret::Keyholder),
            Part::Secret(Secret::Asker),
        ]
    );
    assert!(fake.calls.is_empty(), "planning removes nothing");
}

#[test]
fn another_programs_link_handler_is_never_planned() {
    // `links` lists only the classes that open this executable: none here
    let plan = plan(&Fake::default(), &[]);
    assert!(!plan.parts.iter().any(|p| matches!(p, Part::Links(_) | Part::NotificationId(_))));
    let steps = run(&plan, &mut Fake::default());
    assert!(steps.iter().all(|(part, _)| !matches!(part, Part::Links(_))));
}

#[test]
fn the_store_entries_are_the_ones_the_viewer_writes() {
    let jane = login(AGNI, "Jane Resident");
    let [password, mfa] = crate::credentials::store_entries(AGNI, "Jane Resident");
    assert_eq!(Secret::Password(jane.clone()).entry(), password);
    assert_eq!(Secret::SecondFactor(jane).entry(), mfa);
    assert_eq!(password.0, "Heartcore Viewer");
    assert_eq!(mfa.0, "Heartcore Viewer MFA");
    assert_eq!(password.1, format!("{AGNI}|jane resident"));
    assert_eq!(Secret::CacheKey.entry(), ("Heartcore Viewer cache", "disk cache key v1".to_owned()));
    assert_eq!(Secret::Proxy.entry(), ("Heartcore Viewer Proxy", "SOCKS5".to_owned()));
    assert_eq!(
        Secret::Keyholder.entry(),
        ("Heartcore Viewer keyholder", "time lock card v1".to_owned())
    );
    assert_eq!(
        Secret::Asker.entry(),
        ("Heartcore Viewer keyholder", "time lock requests v1".to_owned())
    );
}

#[test]
fn the_run_removes_every_part_and_reports_absent_and_failed_ones() {
    let jane = login(AGNI, "Jane Resident");
    let [password, _] = crate::credentials::store_entries(AGNI, "Jane Resident");
    let mut fake = Fake {
        links: vec!["secondlife".into()],
        links_fail: Some("access denied".into()),
        notification: Some("AppUserModelId".into()),
        secrets: vec![(password.0.to_owned(), password.1.clone())],
        secret_fail: Some("store locked".into()),
        ..Default::default()
    };
    let plan = plan(&fake, std::slice::from_ref(&jane));
    let steps = run(&plan, &mut fake);
    let done: Vec<&Done> = steps.iter().map(|(_, d)| d).collect();
    assert_eq!(
        done,
        [
            // a failure does not stop the rest
            &Done::Failed("access denied".into()),
            &Done::Removed,
            &Done::Failed("store locked".into()),
            &Done::Removed,
            // never saved: the second factor, the proxy's credentials, the time
            // lock keyholder's card and what reads keyholders' answers
            &Done::Absent,
            &Done::Absent,
            &Done::Absent,
            &Done::Absent,
        ]
    );
    assert!(fake.secrets.is_empty() && fake.notification.is_none());
    assert_eq!(fake.calls.first().map(String::as_str), Some("links"));
}

#[test]
fn the_remaining_places_exist_and_nest_once() {
    let root = PathBuf::from("profile");
    let candidates = vec![
        (Kind::Settings, root.join("support")),
        (Kind::Cache, root.join("caches")),
        // macOS: the logs and the media plugins live in the settings folder
        (Kind::Logs, root.join("support/logs")),
        (Kind::MediaPlugins, root.join("support/media-plugins")),
        (Kind::ChosenCache, PathBuf::from("D:/cache/HeartcoreViewerCache")),
        (Kind::Transcripts, PathBuf::from("gone")),
        (Kind::Viewer, PathBuf::new()),
    ];
    let left = remaining(candidates, |p| p != Path::new("gone"));
    assert_eq!(
        left,
        [
            Remaining {
                kinds: vec![Kind::Settings, Kind::Logs, Kind::MediaPlugins],
                path: root.join("support"),
            },
            Remaining {
                kinds: vec![Kind::Cache],
                path: root.join("caches"),
            },
            Remaining {
                kinds: vec![Kind::ChosenCache],
                path: PathBuf::from("D:/cache/HeartcoreViewerCache"),
            },
        ]
    );
    // an outer folder after its inner ones takes their place
    let left = remaining(
        vec![
            (Kind::Logs, root.join("data/logs")),
            (Kind::Cache, root.join("cache")),
            (Kind::MediaPlugins, root.join("data/media-plugins")),
            (Kind::Settings, root.join("data")),
        ],
        |_| true,
    );
    assert_eq!(left.len(), 2);
    assert_eq!(left[0].path, root.join("data"));
    assert_eq!(left[0].kinds, [Kind::Settings, Kind::Logs, Kind::MediaPlugins]);
    assert_eq!(left[1].kinds, [Kind::Cache]);
}

#[test]
fn a_file_opens_the_folder_that_holds_it() {
    let place = Remaining {
        kinds: vec![Kind::Viewer],
        path: PathBuf::from("viewers/aurora-viewer.exe"),
    };
    assert_eq!(place.folder(|_| false), PathBuf::from("viewers"));
    assert_eq!(place.folder(|_| true), PathBuf::from("viewers/aurora-viewer.exe"));
}

#[test]
fn the_viewer_is_its_bundle_on_macos() {
    assert_eq!(
        viewer_location(Path::new("/Applications/Heartcore Viewer.app/Contents/MacOS/aurora-viewer")),
        PathBuf::from("/Applications/Heartcore Viewer.app")
    );
    assert_eq!(
        viewer_location(Path::new("viewers/aurora-viewer.exe")),
        PathBuf::from("viewers/aurora-viewer.exe")
    );
}

#[test]
fn paths_are_shown_without_the_user_name() {
    let home = PathBuf::from("people").join("jane");
    let local = home.join("AppData").join("Local");
    let bases = [
        ("%LOCALAPPDATA%", local.clone()),
        ("%USERPROFILE%", home.clone()),
        ("%APPDATA%", PathBuf::new()),
    ];
    let sep = std::path::MAIN_SEPARATOR;
    // the longest base wins
    assert_eq!(
        shown(&local.join("Heartcore").join("HeartcoreViewer"), &bases),
        format!("%LOCALAPPDATA%{sep}{}", Path::new("Heartcore").join("HeartcoreViewer").display())
    );
    assert_eq!(shown(&home.join("Desktop"), &bases), format!("%USERPROFILE%{sep}Desktop"));
    assert_eq!(shown(&home, &bases), "%USERPROFILE%");
    // elsewhere, and an unknown (empty) base matching nothing
    assert_eq!(shown(Path::new("other"), &bases), "other");
}

#[test]
fn the_demo_and_the_tests_never_get_the_computer() {
    assert!(system::for_run().dry_run());
}

#[test]
fn the_printed_report_names_every_part_and_place() {
    let jane = login(AGNI, "Jane Resident");
    let mut fake = Fake::default();
    let plan = plan(&fake, std::slice::from_ref(&jane));
    let steps = run(&plan, &mut fake);
    let report = Report {
        steps,
        remaining: vec![Remaining {
            kinds: vec![Kind::Settings, Kind::Logs],
            path: PathBuf::from("support"),
        }],
        dry_run: true,
    };
    let text = printed(&report);
    assert!(text.contains(&part_label(&Part::Secret(Secret::Password(jane)))), "{text}");
    assert!(
        text.contains(&format!("{}: support", kinds_label(&[Kind::Settings, Kind::Logs]))),
        "{text}"
    );
    assert!(text.contains(aurora_i18n::tr!("uninstall-dry-run")), "{text}");
    assert!(!report.failed());
}

/// A token of Rust source, enough to read a call: comments and spaces are
/// gone, a string literal of any form (`"…"`, `r#"…"#`, `b"…"`, `br"…"`,
/// `c"…"`, `cr"…"`) is one token with its text, so what it holds is never
/// read as code. A char literal is one token too: dropped, `("x", 'y')`
/// would read as a trailing comma.
#[derive(Debug, PartialEq)]
enum Token {
    Ident(String),
    Str(String),
    Char,
    Punct(char),
}

fn tokens(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    // the text of a quoted string from its opening quote; the index after it
    let quoted = |mut i: usize| {
        let start = i + 1;
        i += 1;
        while i < chars.len() && chars[i] != '"' {
            i += if chars[i] == '\\' { 2 } else { 1 };
        }
        let text: String = chars[start..i.min(chars.len())].iter().collect();
        (text, i + 1)
    };
    // the text of a raw string from its first `#` or quote; the index after it
    let raw = |mut i: usize| {
        let hashes = chars[i..].iter().take_while(|c| **c == '#').count();
        i += hashes + 1;
        let start = i;
        while i < chars.len() && !(chars[i] == '"' && (1..=hashes).all(|k| at(i + k) == Some('#'))) {
            i += 1;
        }
        let text: String = chars[start..i.min(chars.len())].iter().collect();
        (text, i + 1 + hashes)
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && at(i + 1) == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == Some('*') {
            // block comments nest in Rust
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && at(i + 1) == Some('*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && at(i + 1) == Some('/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let raw_prefix = matches!(word.as_str(), "r" | "br" | "cr");
            let hashes = chars[i..].iter().take_while(|c| **c == '#').count();
            if raw_prefix && at(i + hashes) == Some('"') {
                let (text, next) = raw(i);
                out.push(Token::Str(text));
                i = next;
            } else if matches!(word.as_str(), "b" | "c") && at(i) == Some('"') {
                let (text, next) = quoted(i);
                out.push(Token::Str(text));
                i = next;
            } else if word == "r" && hashes == 1 {
                // a raw identifier: r#type
                i += 1;
            } else {
                out.push(Token::Ident(word));
            }
        } else if c == '"' {
            let (text, next) = quoted(i);
            out.push(Token::Str(text));
            i = next;
        } else if c == '\'' && (at(i + 2) == Some('\'') || at(i + 1) == Some('\\')) {
            // a char literal ('"', '\n'); a lifetime is read as a quote and a name
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                i += if chars[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
            out.push(Token::Char);
        } else {
            out.push(Token::Punct(c));
            i += 1;
        }
    }
    out
}

/// The folder names the viewer's code joins to its local data folder, or
/// puts beside its logs or media plugins: `data_local_dir().join("…")`,
/// `logs_dir().with_file_name("…")`, `media_plugins_dir().with_file_name("…")`,
/// whatever the spaces, comments and form of the string literal.
fn data_folders_written(source: &str) -> std::collections::BTreeSet<String> {
    let tokens = tokens(source);
    let mut names = std::collections::BTreeSet::new();
    for (at, call) in tokens.windows(7).enumerate() {
        let [
            Token::Ident(base),
            Token::Punct('('),
            Token::Punct(')'),
            Token::Punct('.'),
            Token::Ident(method),
            Token::Punct('('),
            Token::Str(name),
        ] = call
        else {
            continue;
        };
        // the call closes after the name, a trailing comma allowed
        let closes = matches!(tokens.get(at + 7), Some(Token::Punct(')')))
            || matches!(tokens.get(at + 7..at + 9), Some([Token::Punct(','), Token::Punct(')')]));
        if !closes {
            continue;
        }
        let wanted = match base.as_str() {
            "data_local_dir" => "join",
            "logs_dir" | "media_plugins_dir" => "with_file_name",
            _ => continue,
        };
        if method == wanted {
            names.insert(name.clone());
        }
    }
    names
}

#[test]
fn the_source_scan_reads_split_calls_and_skips_comments_and_literals() {
    let source = r####"
        fn one() -> PathBuf {
            dirs.data_local_dir()
                .join("new-pack")
        }
        // dirs.data_local_dir().join("in-a-line-comment")
        /* dirs.data_local_dir().join("in-a-block-comment") /* nested */ */
        fn two() -> PathBuf {
            let quote = '"'; // a char literal does not open a string
            crate::logging::logs_dir()
                .with_file_name( "beside-the-logs" )
        }
        const TEXT: &str = "data_local_dir().join(\"in-a-string\") // not a comment";
        const RAW: &str = r#"data_local_dir().join("in-a-raw-string")"#;
        const RAW2: &str = r##"a "# inside, then data_local_dir().join("still-raw")"##;
        fn three<'a>(dir: &'a Path) -> PathBuf {
            crate::settings::media_plugins_dir().with_file_name("beside-the-plugins")
        }
        fn four(d: &Dirs) -> PathBuf {
            let bytes = br#"" /*"#; d.data_local_dir().join("after-a-byte-raw-string")
        }
        fn five(d: &Dirs) -> PathBuf {
            let c_text = cr##"" */ "##; d.data_local_dir().join(r"raw-argument")
        }
        fn six(d: &Dirs) -> PathBuf {
            d.data_local_dir().join(r#"hashed-raw-argument"#)
        }
        fn seven(d: &Dirs) -> (PathBuf, PathBuf) {
            (d.data_local_dir().join("trailing-comma",), d.data_local_dir().join(r#"raw-trailing-comma"#,))
        }
        fn eight(d: &Dirs) -> (PathBuf, PathBuf, PathBuf) {
            // a second argument, a char literal included, is not a folder name
            (d.data_local_dir().join("x", 'y'), d.data_local_dir().join(r#"x"#, '\n'), d.data_local_dir().join("x", b'y',))
        }
    "####;
    let names: Vec<String> = data_folders_written(source).into_iter().collect();
    assert_eq!(
        names,
        [
            "after-a-byte-raw-string",
            "beside-the-logs",
            "beside-the-plugins",
            "hashed-raw-argument",
            "new-pack",
            "raw-argument",
            "raw-trailing-comma",
            "trailing-comma",
        ]
    );
}

#[test]
fn every_folder_the_viewer_writes_in_its_data_folder_is_listed() {
    // #5832: the viewers' status files were left behind unlisted. Every folder the sources join to the
    // local data folder, or put beside the logs or the media plugins, has a
    // row here naming the helper its writer uses, and the list holds that
    // exact path: a folder added in the sources fails until it is listed.
    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("source folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let this_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/uninstall/tests.rs");
    let mut written = std::collections::BTreeSet::new();
    for file in files.iter().filter(|f| **f != this_file) {
        written.extend(data_folders_written(&std::fs::read_to_string(file).expect("source")));
    }
    let writers: [(&str, Kind, Option<PathBuf>); 3] = [
        ("logs", Kind::Logs, Some(crate::logging::logs_dir())),
        ("instances", Kind::Instances, Some(crate::instances::folder())),
        ("media-plugins", Kind::MediaPlugins, Some(crate::settings::media_plugins_dir())),
    ];
    let named: std::collections::BTreeSet<String> = writers.iter().map(|(name, ..)| (*name).to_owned()).collect();
    assert_eq!(
        written, named,
        "a folder the viewer writes needs its row here and its place in folder_candidates"
    );
    let listed = folder_candidates(&[], &[]);
    for (name, kind, path) in writers {
        let path = path.expect("the user's data folder");
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some(name));
        assert!(
            listed.contains(&(kind, path.clone())),
            "{name}: {} not listed as {kind:?}",
            path.display()
        );
    }
}
