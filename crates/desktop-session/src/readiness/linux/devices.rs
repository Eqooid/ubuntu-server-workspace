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

fn on_seat<'a>(info: &'a str, seat: &str) -> (Vec<&'a str>, bool) {
    let mut cards = Vec::new();
    let mut input = false;
    for device in info.split("DEVPATH=").skip(1) {
        // udev omits ID_SEAT for the default systemd seat.
        if field(device, "ID_SEAT").unwrap_or("seat0") != seat {
            continue;
        }
        let Some(node) = field(device, "DEVNAME") else {
            continue;
        };
        if numbered(node, "/dev/dri/card")
            && field(device, "TAGS").is_some_and(|tags| tags.split(':').any(|t| t == "seat"))
        {
            cards.push(node.trim_start_matches("/dev/dri/"));
        }
        if numbered(node, "/dev/input/event") && field(device, "ID_INPUT") == Some("1") {
            input = true;
        }
    }
    (cards, input)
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

pub(super) fn inspect(seat: Option<&str>, checks: &mut Vec<Finding>) {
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
        |args| properties("/usr/bin/udevadm", args),
        displays,
    );
}

fn evaluate(
    graphics: &[String],
    input: &[String],
    seat: Option<&str>,
    checks: &mut Vec<Finding>,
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
        "--property=DEVPATH,DEVNAME,TAGS,ID_INPUT,ID_SEAT",
    ];
    args.extend(graphics.iter().chain(input).map(String::as_str));
    let Some(info) = udev(&args) else {
        checks.push(Unknown(
            "Cannot verify device associations. Check udevadm and retry.",
        ));
        return;
    };
    let (cards, has_input) = on_seat(&info, seat);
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
    checks.push(if has_input {
        Pass("Input event device on the active seat. Logind can mediate access.")
    } else {
        Fail("No input device assigned to this seat. Check local input and udev.")
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: &str = "DEVPATH=/drm/card1\nDEVNAME=/dev/dri/card1\nTAGS=:master-of-seat:seat:uaccess:\nDEVPATH=/input/event13\nDEVNAME=/dev/input/event13\nID_INPUT=1\n";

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
            |_| info.map(str::to_owned),
            |cards| {
                assert_eq!(cards, ["card1"]);
                display_status([Some("connected\n".into())])
            },
        );
        checks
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
