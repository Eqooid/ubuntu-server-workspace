use super::*;
fn fixture(names: &[&str]) -> Launcher {
    Launcher::new(
        1920,
        1080,
        names
            .iter()
            .enumerate()
            .map(|(i, name)| Item {
                action: Action::Desktop(i as u64),
                name: name.to_string(),
                terms: "utility".into(),
                icon: String::new(),
            })
            .collect(),
    )
    .unwrap()
}
#[test]
fn search_rank_unicode_editing_and_empty_results() {
    let mut menu = fixture(&["Toledo", "Éditeur", "LED", "Led monitor"]);
    let key = |m: &mut Launcher, key| m.key(key, None, Modifiers::default());
    assert_eq!(menu.matches.len(), 4);
    menu.key(Keysym::l, Some("LeD"), Modifiers::default());
    assert_eq!(menu.matches, [2, 3, 0]);
    menu.key(
        Keysym::a,
        None,
        Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    menu.key(Keysym::e, Some("é文"), Modifiers::default());
    assert!(menu.matches.is_empty());
    key(&mut menu, Keysym::Left);
    key(&mut menu, Keysym::Delete);
    assert_eq!(menu.matches, [1]);
    key(&mut menu, Keysym::BackSpace);
    assert!(menu.query.is_empty());
    menu.key(Keysym::u, Some("util"), Modifiers::default());
    assert_eq!(menu.matches.len(), 4);
    key(&mut menu, Keysym::Home);
    assert_eq!(menu.cursor, 0);
    key(&mut menu, Keysym::End);
    assert_eq!(menu.cursor, 4);
    menu.motion(Some((345., 22.)));
    menu.click(true);
    menu.click(false);
    assert!(menu.query.is_empty());
    key(&mut menu, Keysym::Escape);
    assert!(menu.dismiss);
}

#[test]
fn selection_scrolling_click_retry_and_duplicate_suppression() {
    let mut menu = fixture(&["Example"; 42]);
    for _ in 0..18 {
        menu.key(Keysym::Down, None, Modifiers::default())
    }
    assert_eq!(menu.first + menu.rows, 19);
    menu.wheel(false);
    assert_eq!(menu.selected, 17);
    menu.motion(Some((28., 62.)));
    menu.click(true);
    menu.motion(None);
    menu.click(false);
    assert!(menu.request.is_none());
    assert!(menu.motion(Some((28., 62.))));
    menu.click(true);
    menu.click(false);
    let action = Action::Desktop(menu.first as u64);
    assert_eq!(menu.request.take(), Some(action));
    menu.key(Keysym::Return, None, Modifiers::default());
    assert!(menu.request.is_none());
    menu.reply(Message::Failed);
    assert!(menu.error.is_some());
    menu.motion(Some((330., menu.dimensions().1 as f64 - 16.)));
    menu.click(true);
    menu.click(false);
    assert_eq!(menu.request.take(), Some(action));
    menu.reply(Message::Opened);
    assert!(menu.dismiss)
}

#[test]
fn narrow_and_scaled_frames_are_bounded() {
    let Some(fonts) = workspace_ui::Fonts::system() else {
        return;
    };
    for scale in [1, 2, 3, 4] {
        let mut menu = Launcher::new(
            160,
            240,
            vec![Item {
                action: Action::Home,
                name: "Workspace Home".into(),
                terms: String::new(),
                icon: String::new(),
            }],
        )
        .unwrap();
        menu.key(Keysym::w, Some(&"界".repeat(85)), Modifiers::default());
        menu.key(Keysym::w, Some("界"), Modifiers::default());
        assert_eq!(menu.query.len(), 255);
        let dims = menu.dimensions();
        assert!(dims.0 <= 148 && dims.1 <= 198);
        let mut data = vec![0; crate::Size::new(dims, scale).unwrap().bytes];
        menu.paint(&mut data, scale, &fonts).unwrap();
        assert!(!menu.dirty);
        menu.key(Keysym::Return, None, Modifiers::default());
        assert!(menu.query.is_empty())
    }
}

#[test]
fn offline_launcher() {
    use crate::{Size, fixtures::tree, model::Model, panel::Panel};
    use std::{fs, io::Cursor, path::Path};
    let Some(dir) = std::env::var_os("LAUNCHER_PREVIEW_DIR") else {
        return;
    };
    let fonts = workspace_ui::Fonts::system().unwrap();
    let mut panel = Panel::default();
    panel.set(Model::parse(&tree(2, 1, 1, "")));
    panel.open = true;
    let strip = Size::new((1024, 32), 1).unwrap();
    let mut background = vec![0; 1024 * 576 * 4];
    let png = include_bytes!("../../../../assets/wallpapers/pixel-horizon-steel-blue.png");
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut rgb = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut rgb).unwrap();
    for y in 0..576 {
        for x in 0..1024 {
            let off = (y * reader.info().height as usize / 576 * reader.info().width as usize
                + x * reader.info().width as usize / 1024)
                * 3;
            let i = (y * 1024 + x) * 4;
            background[i..i + 4].copy_from_slice(&[rgb[off + 2], rgb[off + 1], rgb[off], 255]);
        }
    }
    panel
        .paint(&mut background[..strip.bytes], strip, &fonts)
        .unwrap();
    let names = [
        "Workspace Home",
        "Foot Terminal",
        "Archive Manager",
        "Calendar",
        "Document Viewer",
        "Files",
        "Image Viewer",
        "Text Editor",
        "Video Player",
        "Web Browser",
        "Writer",
        "Settings",
        "Music",
        "Maps",
        "Notes",
        "System Monitor",
        "Character Map",
        "Calculator",
    ];
    for (name, count) in [
        ("01-applications", 9),
        ("02-search", 9),
        ("03-empty", 9),
        ("04-keyboard", 9),
        ("05-long", 9),
        ("06-scroll", 18),
        ("07-minimal", 2),
        ("08-retry", 9),
    ] {
        let mut menu = fixture(&names[..count]);
        menu.items[0].item.action = Action::Home;
        menu.items[1].item.action = Action::Terminal;
        menu.filter();
        match name {
            "02-search" => menu.key(Keysym::v, Some("view"), Modifiers::default()),
            "03-empty" => menu.key(Keysym::z, Some("zzz"), Modifiers::default()),
            "04-keyboard" => menu.navigate(4),
            "05-long" => {
                menu.items[2].item.name =
                    "Archive Manager for Compressed Documents and Large Backups".into()
            }
            "06-scroll" => menu.navigate(14),
            "08-retry" => {
                menu.navigate(2);
                menu.activate();
                menu.request.take();
                menu.reply(Message::Failed)
            }
            _ => {}
        }

        let dims = menu.dimensions();
        let mut data = vec![0; Size::new(dims, 1).unwrap().bytes];
        menu.paint(&mut data, 1, &fonts).unwrap();
        let mut frame = background.clone();
        for (i, p) in data.as_chunks::<4>().0.iter().enumerate() {
            let j = ((i / dims.0 as usize + 36) * 1024 + 6 + i % dims.0 as usize) * 4;
            for k in 0..3 {
                frame[j + k] = p[k]
                    .saturating_add((u16::from(frame[j + k]) * (255 - p[3]) as u16 / 255) as u8);
            }
        }
        for pixel in frame.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2)
        }
        let file = fs::File::create(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        let mut encoder = png::Encoder::new(file, 1024, 576);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&frame)
            .unwrap();
    }
}
#[test]
fn full_index_search_and_paint() {
    let Some(fonts) = workspace_ui::Fonts::system() else {
        return;
    };
    let mut menu = fixture(&["Utilities – Éditeur"; 512]);
    let mut data = vec![0; crate::Size::new(menu.dimensions(), 1).unwrap().bytes];
    menu.paint(&mut data, 1, &fonts).unwrap();
    let start = std::time::Instant::now();
    menu.key(Keysym::e, Some("é"), Modifiers::default());
    menu.paint(&mut data, 1, &fonts).unwrap();
    eprintln!("512 matching rows, filter and paint {:?}", start.elapsed());
    assert_eq!(menu.matches.len(), 512);
    assert!(!menu.dirty);
}
