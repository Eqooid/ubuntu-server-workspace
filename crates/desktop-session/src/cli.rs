use std::ffi::OsString;

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Help,
    Version,
    Check,
    Start,
}

pub fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Action, OsString> {
    let Some(first) = args.next() else {
        return Ok(Action::Help);
    };

    let action = match first.to_str() {
        Some("--help" | "-h") => Action::Help,
        Some("--version" | "-V") => Action::Version,
        Some("check") => Action::Check,
        Some("start") => Action::Start,
        _ => return Err(first),
    };

    match args.next() {
        Some(extra) => Err(extra),
        None => Ok(action),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_arguments_show_help() {
        assert_eq!(parse(std::iter::empty()), Ok(Action::Help));
    }

    #[test]
    fn help_flags_show_help() {
        for flag in ["--help", "-h"] {
            assert_eq!(parse(std::iter::once(flag.into())), Ok(Action::Help));
        }
    }

    #[test]
    fn version_flags_show_version() {
        for flag in ["--version", "-V"] {
            assert_eq!(parse(std::iter::once(flag.into())), Ok(Action::Version));
        }
    }

    #[test]
    fn start_requires_explicit_command() {
        assert_eq!(parse(std::iter::once("start".into())), Ok(Action::Start));
    }

    #[test]
    fn rejects_unknown_flags_and_positionals() {
        for arg in ["--invalid", "-v", "unknown", ""] {
            assert_eq!(parse(std::iter::once(arg.into())), Err(arg.into()));
        }
    }

    #[test]
    fn rejects_the_first_unexpected_argument() {
        for flag in ["-h", "--help", "-V", "--version", "check", "start"] {
            let args = [flag, "extra", "more"].into_iter().map(OsString::from);
            assert_eq!(parse(args), Err("extra".into()));
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_non_unicode_without_losing_the_original_bytes() {
        use std::os::unix::ffi::OsStringExt;

        let arg = OsString::from_vec(vec![0xff]);
        assert_eq!(parse(std::iter::once(arg.clone())), Err(arg));
    }
}
