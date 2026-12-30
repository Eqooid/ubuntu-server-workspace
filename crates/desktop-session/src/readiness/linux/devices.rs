use super::{
    Finding::{self, *},
    contents, field, properties,
};
use std::{fs, io, os::unix::fs::FileTypeExt};

fn numbered(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn nodes(directory: &str, prefixes: &[&str]) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(directory) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if prefixes.iter().any(|p| numbered(name, p)) && entry.file_type()?.is_char_device() {
            if paths.len() >= 256 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            paths.push(format!("{directory}/{name}"));
        }
    }
    Ok(paths)
}

fn on_seat<'a>(
    info: &'a str,
    seat: &str,
    input: &[String],
    require_keyboard: bool,
) -> (Vec<&'a str>, Finding) {
    let mut cards = Vec::new();
    let mut pending: Vec<_> = input.iter().map(String::as_str).collect();
    let mut keyboard = false;
    let mut pointer = false;
    // Each batched udev record starts with DEVPATH. Never combine properties
    // from adjacent devices, even if a record is missing its DEVNAME.
    let records = info.strip_prefix("DEVPATH=").unwrap_or_default();
    for device in records.split("\nDEVPATH=") {
        let mut names = device
            .lines()
            .filter_map(|line| line.strip_prefix("DEVNAME="));
        let Some(node) = names.next() else {
            continue;
        };
        if !device.starts_with('/') || names.next().is_some() {
            continue;
        }
        // udev omits ID_SEAT for the default systemd seat.
        let assigned = field(device, "ID_SEAT").unwrap_or("seat0");
        if assigned == seat
            && numbered(node, "/dev/dri/card")
            && field(device, "TAGS").is_some_and(|tags| tags.split(':').any(|t| t == "seat"))
        {
            cards.push(node.trim_start_matches("/dev/dri/"));
        }
        let Some(index) = pending.iter().position(|&path| path == node) else {
            continue;
        };
        if assigned.is_empty() {
            continue;
        }
        if assigned != seat {
            pending.swap_remove(index);
            continue;
        }
        let mut classified = false;
        for property in device.lines() {
            match property {
                "ID_INPUT_KEYBOARD=1" => keyboard = true,
                "ID_INPUT_MOUSE=1"
                | "ID_INPUT_TOUCHPAD=1"
                | "ID_INPUT_TOUCHSCREEN=1"
                | "ID_INPUT_TRACKBALL=1" => pointer = true,
                // A button or switch can report input without any interactive capability.
                "ID_INPUT=1" | "ID_INPUT_KEY=1" | "ID_INPUT_SWITCH=1" => {}
                _ => continue,
            }
            classified = true;
        }
        if classified {
            pending.swap_remove(index);
        }
    }
    let result = if keyboard {
        Pass("Keyboard detected on the active seat. Logind can mediate access.")
    } else if pointer && require_keyboard {
        Fail("Connect a keyboard to use the desktop exit shortcuts.")
    } else if pointer {
        Warn("Interactive input detected. Verify a keyboard is available for exit shortcuts.")
    } else if !pending.is_empty() {
        Unknown("Incomplete input device information. Check udev and retry.")
    } else {
        Fail("No interactive input on this seat. Check keyboard, pointer or touch devices.")
    };
    (cards, result)
}

fn displays(cards: &[&str]) -> Finding {
    let unavailable =
        Warn("Connected output unconfirmed. Check the display and DRM connector status.");
    let Ok(entries) = fs::read_dir("/sys/class/drm") else {
        return unavailable;
    };
    let statuses = entries.filter_map(|entry| {
        let Ok(entry) = entry else { return Some(None) };
        let name = entry.file_name();
        let (card, _) = name.to_str()?.split_once('-')?;
        cards
            .contains(&card)
            .then(|| contents(entry.path().join("status")))
    });
    display_status(statuses)
}

fn display_status(statuses: impl IntoIterator<Item = Option<String>>) -> Finding {
    let mut disconnected = false;
    let mut unknown = false;
    for status in statuses {
        match status.as_deref().map(str::trim) {
            Some("connected") => return Pass("Connected display reported by DRM."),
            Some("disconnected") => disconnected = true,
            _ => unknown = true,
        }
    }
    if disconnected && !unknown {
        Fail("All known outputs are disconnected. Connect a display and retry.")
    } else {
        Warn("Connected output unconfirmed. Check the display and DRM connector status.")
    }
}

pub(super) fn inspect(seat: Option<&str>, checks: &mut Vec<Finding>, require_keyboard: bool) {
    let (Ok(graphics), Ok(input)) = (
        nodes("/dev/dri", &["card", "renderD"]),
        nodes("/dev/input", &["event"]),
    ) else {
        checks.push(Unknown(
            "Cannot enumerate graphics or input devices. Check device visibility.",
        ));
        return;
    };
    evaluate(
        &graphics,
        &input,
        seat,
        checks,
        require_keyboard,
        |args| properties("/usr/bin/udevadm", args),
        displays,
    );
}

fn evaluate(
    graphics: &[String],
    input: &[String],
    seat: Option<&str>,
    checks: &mut Vec<Finding>,
    require_keyboard: bool,
    udev: impl FnOnce(&[&str]) -> Option<String>,
    display: impl FnOnce(&[&str]) -> Finding,
) {
    let primary = graphics.iter().any(|path| numbered(path, "/dev/dri/card"));
    if !primary {
        checks.push(Fail(
            "No primary DRM device. Check the graphics driver and device visibility.",
        ));
    }
    if input.is_empty() {
        checks.push(Fail("No input event devices. Check local input hardware."));
    }
    if !primary || input.is_empty() {
        return;
    }
    let Some(seat) = seat else {
        checks.push(Unknown(
            "Device access needs a verified active seat. Retry from a local VT.",
        ));
        return;
    };
    let mut args = vec![
        "info",
        "--query=property",
        "--property=DEVPATH,DEVNAME,TAGS,ID_SEAT,ID_INPUT,ID_INPUT_KEY,ID_INPUT_SWITCH,\
         ID_INPUT_KEYBOARD,ID_INPUT_MOUSE,ID_INPUT_TOUCHPAD,ID_INPUT_TOUCHSCREEN,ID_INPUT_TRACKBALL",
    ];
    args.extend(graphics.iter().chain(input).map(String::as_str));
    let Some(info) = udev(&args) else {
        checks.push(Unknown(
            "Cannot verify device associations. Check udevadm and retry.",
        ));
        return;
    };
    let (cards, input_status) = on_seat(&info, seat, input, require_keyboard);
    if cards.is_empty() {
        checks.push(Fail(
            "No seat-managed DRM primary. Check graphics and seat assignment.",
        ));
    } else {
        checks.push(Pass(
            "Primary DRM device on the active seat. Access depends on logind.",
        ));
        checks.push(display(&cards));
    }
    if !graphics
        .iter()
        .any(|path| numbered(path, "/dev/dri/renderD"))
    {
        checks.push(Warn("No render node. Rendering may still be possible."));
    }
    checks.push(input_status);
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: &str = "DEVPATH=/drm/card1\nDEVNAME=/dev/dri/card1\nTAGS=:master-of-seat:seat:uaccess:\nDEVPATH=/input/event13\nDEVNAME=/dev/input/event13\nID_INPUT=1\nID_INPUT_KEYBOARD=1\n";

    fn fixture(graphics: &[&str], seat: Option<&str>, info: Option<&str>) -> Vec<Finding> {
        let mut checks = Vec::new();
        let paths = graphics
            .iter()
            .map(|name| format!("/dev/dri/{name}"))
            .collect::<Vec<_>>();
        evaluate(
            &paths,
            &["/dev/input/event13".into()],
            seat,
            &mut checks,
            false,
            |_| info.map(str::to_owned),
            |cards| {
                assert_eq!(cards, ["card1"]);
                display_status([Some("connected\n".into())])
            },
        );
        checks
    }

    fn input_status(properties: &str) -> Finding {
        let info = format!("DEVPATH=/input/event2\nDEVNAME=/dev/input/event2\n{properties}");
        on_seat(&info, "seat0", &["/dev/input/event2".into()], false).1
    }

    #[test]
    fn keyboard_passes_and_other_interactive_devices_warn_about_shortcuts() {
        assert!(matches!(input_status("ID_INPUT_KEYBOARD=1"), Pass(_)));
        for capability in ["MOUSE", "TOUCHPAD", "TOUCHSCREEN", "TRACKBALL"] {
            let status = input_status(&format!("ID_INPUT=1\nID_INPUT_{capability}=1"));
            assert!(
                matches!(status, Warn(message) if message.contains("keyboard")),
                "{capability}"
            );
        }
    }

    #[test]
    fn pointer_only_cannot_start_a_keyboard_controlled_session() {
        let paths = ["/dev/input/event13".into()];
        assert!(matches!(on_seat(INFO, "seat0", &paths, true).1, Pass(_)));
        for capability in ["MOUSE", "TOUCHPAD", "TOUCHSCREEN", "TRACKBALL"] {
            let info = INFO.replace("KEYBOARD", capability);
            assert!(
                matches!(on_seat(&info, "seat0", &paths, true).1, Fail(message) if message.contains("keyboard"))
            );
        }
    }

    #[test]
    fn generic_input_buttons_and_switches_cannot_qualify() {
        for properties in [
            "ID_INPUT=1",
            "ID_INPUT_KEY=1",
            "ID_INPUT=1\nID_INPUT_KEY=1",    // Power and sleep buttons
            "ID_INPUT=1\nID_INPUT_SWITCH=1", // Lid switch
            "ID_INPUT=1\nID_INPUT_MOUSE=0\nID_INPUT_KEYBOARD=0",
        ] {
            assert!(matches!(input_status(properties), Fail(_)), "{properties}");
        }
    }

    #[test]
    fn capabilities_stay_with_their_device_and_seat() {
        let paths = ["/dev/input/event2".into(), "/dev/input/event3".into()];
        let button =
            "DEVPATH=/input/event2\nDEVNAME=/dev/input/event2\nID_INPUT=1\nID_INPUT_KEY=1\n";
        let keyboard = "DEVPATH=/input/event3\nDEVNAME=/dev/input/event3\nID_INPUT_KEYBOARD=1\n";
        let mixed = format!("{keyboard}{button}");
        assert!(matches!(on_seat(&mixed, "seat0", &paths, false).1, Pass(_)));
        let separate = format!("{button}{keyboard}ID_SEAT=seat-lab\n");
        assert!(matches!(
            on_seat(&separate, "seat0", &paths, false).1,
            Fail(_)
        ));
        assert!(matches!(
            on_seat(&separate, "seat-lab", &paths, false).1,
            Pass(_)
        ));
        let mouse = separate.replace("ID_INPUT_KEY=1", "ID_INPUT_MOUSE=1");
        assert!(matches!(on_seat(&mouse, "seat0", &paths, false).1, Warn(_)));
    }

    #[test]
    fn missing_or_incomplete_input_records_are_unknown() {
        for info in [
            "",
            "DEVPATH=/input/event2\nID_INPUT_MOUSE=1",
            "DEVPATH=/input/event2\nDEVNAME=/dev/input/event2\n",
            "DEVPATH=/input/event2\nDEVNAME=/dev/input/event2\nDEVPATH=/input/event3\nID_INPUT_MOUSE=1",
            "DEVPATH=/input/event2\nDEVNAME=/dev/input/event2\nDEVNAME=/dev/input/event3\nID_INPUT_KEYBOARD=1",
        ] {
            assert!(
                matches!(
                    on_seat(info, "seat0", &["/dev/input/event2".into()], false).1,
                    Unknown(_)
                ),
                "{info}"
            );
        }
        let checks = fixture(&["card1"], Some("seat0"), None);
        assert!(matches!(checks.last(), Some(Unknown(_))));
    }

    #[test]
    fn logind_mediated_input_and_card1_without_render_node() {
        let checks = fixture(&["card1"], Some("seat0"), Some(INFO));
        assert!(!checks.iter().any(Finding::blocking));
        assert!(checks.iter().any(|check| matches!(check, Warn(_))));
        let other = INFO.replace("DEVNAME=", "ID_SEAT=seat-lab\nDEVNAME=");
        assert!(
            !fixture(&["card1"], Some("seat-lab"), Some(&other))
                .iter()
                .any(Finding::blocking)
        );
    }

    #[test]
    fn drm_permissions_cannot_make_an_ssh_session_eligible() {
        let devices = ["card1", "renderD128"];
        assert!(
            fixture(&devices, None, Some(INFO))
                .iter()
                .any(Finding::blocking)
        );
        assert!(
            fixture(&devices, Some("seat0"), None)
                .iter()
                .any(Finding::blocking)
        );
        assert!(
            fixture(&devices, Some("seat-other"), Some(INFO))
                .iter()
                .any(Finding::blocking)
        );
    }

    #[test]
    fn missing_graphics_or_input_blocks_readiness() {
        for nodes in [&[][..], &["renderD128", "card1-DP-2"]] {
            assert!(
                fixture(nodes, Some("seat0"), Some(INFO))
                    .iter()
                    .any(Finding::blocking)
            );
        }
        let input_elsewhere = INFO.replace("ID_INPUT=1", "ID_INPUT=1\nID_SEAT=seat-other");
        assert!(
            fixture(&["card1"], Some("seat0"), Some(&input_elsewhere))
                .iter()
                .any(Finding::blocking)
        );
    }

    #[test]
    fn only_confirmed_disconnection_blocks() {
        assert!(display_status([Some("disconnected".into())]).blocking());
        assert!(!display_status([None, Some("disconnected".into())]).blocking());
        assert!(!display_status([]).blocking());
    }
}
