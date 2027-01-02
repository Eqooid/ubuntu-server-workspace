use super::*;
use std::{
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Fixture(PathBuf, Catalog);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let base = env::temp_dir().join(format!(
            "launcher-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&base).unwrap();
        let roots = vec![base.join("user"), base.join("local"), base.join("system")];
        for root in &roots {
            fs::create_dir_all(root.join("applications")).unwrap()
        }
        let stub = base.join("stub");
        fs::write(&stub, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(stub, fs::Permissions::from_mode(0o700)).unwrap();
        let uid = base.metadata().unwrap().uid();
        Self(
            base,
            Catalog {
                roots,
                locales: locales("fr_CA.UTF-8@demo"),
                desktops: vec!["sway".into()],
                uid,
            },
        )
    }

    fn write(&self, index: usize, id: &str, extra: &str) -> PathBuf {
        let path = self.1.roots[index].join("applications").join(id);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path,format!("[Desktop Entry]\nType=Application\nName=Test\nExec={}/stub \"two words\" %% %U\n{extra}",self.0.display())).unwrap();
        path
    }

    fn external(&self) -> Vec<Item> {
        self.1
            .items()
            .into_iter()
            .filter(|i| matches!(i.action, Action::Desktop(_)))
            .collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}

#[test]
fn absolute_roots_precedence_and_nested_mask() {
    assert_eq!(
        roots(Some("/home/test".into()), Some("relative".into()), ""),
        ["/home/test/.local/share", "/usr/local/share", "/usr/share"].map(PathBuf::from)
    );
    assert_eq!(
        roots(None, Some("/user".into()), "/local:relative:/system"),
        ["/user", "/local", "/system"].map(PathBuf::from)
    );
    let f = Fixture::new();
    f.write(2, "vendor-test.desktop", "");
    f.write(1,"vendor/test.desktop","Name[fr]=Editeur\nName[fr_CA]=Éditeur\nGenericName=Editor\nKeywords=notes;text;\nComment=Write\nIcon=test\nOnlyShowIn=sway;");
    let items = f.external();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "Éditeur");
    assert!(items[0].terms.contains("notes"));
    assert_eq!(items[0].icon, "test");
    let path = f.write(0, "vendor-test.desktop", "");
    fs::write(path, "[Desktop Entry]\nHidden=true\n").unwrap();
    assert!(f.external().is_empty())
}

#[test]
fn visibility_malformed_and_unavailable_entries() {
    let f = Fixture::new();
    for extra in [
        "Hidden=true",
        "NoDisplay=true",
        "OnlyShowIn=Other;",
        "NotShowIn=sway;",
        "TryExec=/missing/t16-exe",
        "Terminal=true",
        "Terminal=maybe",
        "Name=Duplicate",
        "Path=/tmp",
        "invalid",
    ] {
        f.write(0, "a.desktop", extra);
        assert!(f.external().is_empty(), "{extra}");
    }
    let path = f.write(0, "a.desktop", "");
    for fields in [
        "Type=Link\nExec=true",
        "Type=Application\nDBusActivatable=true",
        "Type=Application\nExec=/invalid/t16-missing",
        "Type=Application\nExec=sh -c test",
        "Type=Application\nExec=true %z",
    ] {
        fs::write(&path, format!("[Desktop Entry]\nName=Example\n{fields}")).unwrap();
        assert!(f.external().is_empty())
    }
    for bytes in [vec![255], vec![b'a'; 65537]] {
        fs::write(&path, bytes).unwrap();
        assert!(f.external().is_empty())
    }
}

#[test]
fn activation_checks_current_winner_executable_and_builtin_identity() {
    let f = Fixture::new();
    let path = f.write(1, "a.desktop", "Name[fr]=Workspace Home");
    let items = f.1.items();
    assert_eq!(items[0].action, Action::Home);
    let app = items.last().unwrap();
    assert_eq!(app.name, "External: Workspace Home");
    let Action::Desktop(id) = app.action else {
        panic!()
    };
    assert_eq!(f.1.resolve(id).unwrap().args, ["two words", "%"]);
    fs::remove_file(&path).unwrap();
    assert!(f.1.resolve(id).is_none());
    f.write(1, "a.desktop", "Name[fr]=Workspace Home");
    assert!(f.1.resolve(id).is_some());
    let stub = f.0.join("stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(f.1.resolve(id).is_none());
    fs::remove_file(stub).unwrap();
    assert!(f.1.resolve(id).is_none());
}

#[test]
fn exec_preserves_arguments_and_never_reparses_expansions() {
    let parse = |s| exec(s, "Name %i", "my icon", "/a b.desktop");
    let (program, args) =
        parse(r#""/my tool" "" "one two" "a\\"b" "\\$1" "\\\\" 100%% %c %k %i %F"#).unwrap();
    assert_eq!(program, "/my tool");
    assert_eq!(
        args,
        [
            "",
            "one two",
            "a\"b",
            "$1",
            "\\",
            "100%",
            "Name %i",
            "/a b.desktop",
            "--icon",
            "my icon"
        ]
    );
    for s in ["tool %f", "tool %F", "tool %u", "tool %U"] {
        assert!(parse(s).unwrap().1.is_empty())
    }
    for s in [
        "",
        "%c",
        "tool %",
        "tool %x",
        "tool %u %F",
        "tool x%F",
        "tool \"%c\"",
        "tool 'bad'",
        "tool \"bad",
        "tool \"a\"b",
        "tool &",
        "tool | cat",
        "tool $var",
        "tool \\q",
        "tool \"\\q\"",
    ] {
        assert!(parse(s).is_none(), "{s}")
    }
}
