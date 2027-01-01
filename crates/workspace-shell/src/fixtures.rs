//! Simulated Sway data and opt-in offline rendering. No live desktop needed.
use crate::{
    Size,
    model::{Model, Target},
    panel::Panel,
};
use serde_json::{Value, json};
use smithay_client_toolkit::seat::keyboard::Keysym;
use workspace_ui::Fonts;

pub fn tree(spaces: usize, windows: usize, active: usize, title: &str) -> Value {
    let mut nodes = vec![];
    for i in 1..=spaces {
        let mut views = vec![];
        let mut floating = vec![];
        if i == 1 {
            floating.push(json!({"type":"floating_con","id":10,"name":"Workspace Home","app_id":"org.eqooid.WorkspaceHome","focused":active==1,"nodes":[],"floating_nodes":[]}));
        } else if i == 2 {
            for j in 0..windows {
                views.push(json!({"type":"con","id":20+j,"name":title,"app_id":"foot","focused":active==2 && j==0,"nodes":[],"floating_nodes":[]}));
            }
        }
        nodes.push(json!({"type":"workspace","id":10000+i,"name":i.to_string(),"num":i,"focused":i==active && views.is_empty() && floating.is_empty(),"nodes":views,"floating_nodes":floating}));
    }
    json!({"type":"root","nodes":[{"type":"output","name":"__i3","nodes":[]},{"type":"output","name":"DP-1","nodes":nodes}]})
}

#[test]
fn focus_identity_floating_empty_and_untrusted_text() {
    let mut snapshot = tree(
        3,
        2,
        2,
        &format!("build\n\u{202e} \x1b{}", "界".repeat(400)),
    );
    let m = Model::parse(&snapshot).unwrap();
    assert_eq!(m.spaces.len(), 3);
    assert_eq!(m.active, Some(10002));
    assert_eq!(m.spaces[0].windows[0].app, "Workspace Home");
    assert!(m.spaces[2].windows.is_empty());
    assert_eq!(m.windows()[0].title, m.windows()[1].title);
    assert!(m.windows()[0].title.ends_with("界..."));
    assert_eq!(m.windows()[0].title.chars().count(), 259);
    assert!(!m.windows()[0].title.contains(['\n', '\x1b', '\u{202e}']));
    assert_eq!(
        m.command(Target::Space(10001)).unwrap(),
        "workspace number 1"
    );
    assert_eq!(m.command(Target::Window(21)).unwrap(), "[con_id=21] focus");
    assert_eq!(m.command(Target::Window(10)), None);
    assert_eq!(
        Model::parse(&tree(3, 2, 3, "old")).unwrap().windows().len(),
        0
    );
    let space = &mut snapshot["nodes"][1]["nodes"][0];
    space["name"] = json!("1; exit");
    assert_eq!(
        Model::parse(&snapshot)
            .unwrap()
            .command(Target::Space(10001))
            .unwrap(),
        "[con_id=10] focus"
    );
    snapshot["nodes"][1]["nodes"][1]["nodes"][0]["id"] = json!(10);
    assert!(Model::parse(&snapshot).is_none());
    snapshot["nodes"][1]["nodes"][1]["nodes"][0]["id"] = json!("20] exit");
    assert!(Model::parse(&snapshot).is_none());
}

#[test]
fn navigation_and_disconnect_clear_transient_state() {
    let mut panel = Panel::default();
    panel.set(Model::parse(&tree(2, 2, 2, "bash")));
    panel.toggle();
    assert_eq!(panel.focus, Some(Target::Space(10002)));
    panel.key(Keysym::Tab);
    assert_eq!(panel.focus, Some(Target::Window(20)));
    panel.key(Keysym::Left);
    panel.key(Keysym::Return);
    assert_eq!(panel.request.take(), Some(Target::Space(10002)));
    assert_eq!(panel.focus, None);
    panel.toggle();
    panel.key(Keysym::Escape);
    assert_eq!(panel.request, None);
    panel.toggle();
    panel.set(None);
    panel.key(Keysym::Return);
    assert_eq!(panel.focus, None);
    assert_eq!(panel.request, None);
    assert!(!panel.motion(Some((24., 16.))));
}

#[test]
fn offline_panel() {
    let Some(dir) = std::env::var_os("PANEL_PREVIEW_DIR") else {
        return;
    };
    let fonts = Fonts::system().unwrap();
    let mut panel = Panel::default();
    for (name, width, count, title) in [
        ("home", 1920, 0, ""),
        ("terminal", 1920, 1, "operator@lab: ~/projects"),
        ("multiple", 1920, 3, "operator@lab: ~/projects"),
        (
            "long",
            1920,
            1,
            "cargo test --workspace --locked   /   ubuntu-server-workspace   /   crates/workspace-shell/tests/wayland.rs   /   configure_commit_frame_release_idle_hotplug_and_shutdown",
        ),
        ("narrow", 480, 6, "operator@lab: ~/projects"),
        ("keyboard", 1920, 3, "operator@lab: ~/projects"),
    ] {
        let mut snapshot = if count == 0 {
            tree(1, 0, 1, title)
        } else {
            tree(2, count, 2, title)
        };
        if count > 1 {
            snapshot["nodes"][1]["nodes"][1]["nodes"][1]["name"] = json!("cargo test --workspace");
            snapshot["nodes"][1]["nodes"][1]["nodes"][2]["name"] = json!("git status");
        }
        panel.set(Model::parse(&snapshot));
        if name == "keyboard" {
            panel.toggle();
            panel.key(Keysym::Right);
            panel.key(Keysym::Right);
        }
        let size = Size::new((width, 32), 1).unwrap();
        let mut data = vec![0; size.bytes];
        panel.paint(&mut data, size, &fonts).unwrap();
        assert!(!panel.dirty);
        std::fs::write(
            std::path::Path::new(&dir).join(format!("{name}.bgra")),
            data,
        )
        .unwrap();
    }
}
