use std::io::{self, Write};
use std::process::ExitCode;

mod linux;

#[derive(Debug, PartialEq, Eq)]
enum Finding {
    Pass(&'static str),
    Warn(&'static str),
    Fail(&'static str),
    Unknown(&'static str),
}

impl Finding {
    fn blocking(&self) -> bool {
        matches!(self, Self::Fail(_) | Self::Unknown(_))
    }

    fn write(&self, out: &mut impl Write) -> io::Result<()> {
        let (label, message) = match self {
            Self::Pass(s) => ("PASS", s),
            Self::Warn(s) => ("WARN", s),
            Self::Fail(s) => ("FAIL", s),
            Self::Unknown(s) => ("UNKNOWN", s),
        };
        writeln!(out, "[{label}] {message}")
    }
}

pub fn run() -> ExitCode {
    report(&linux::inspect(), io::stdout().lock(), io::stderr().lock())
}

fn report(checks: &[Finding], mut out: impl Write, mut err: impl Write) -> ExitCode {
    if checks.iter().any(Finding::blocking) {
        let _ = checks.iter().try_for_each(|check| check.write(&mut err));
        return ExitCode::FAILURE;
    }
    if let Err(error) = checks.iter().try_for_each(|check| check.write(&mut out)) {
        let _ = writeln!(err, "error: could not write output: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[test]
fn only_required_failures_and_unknowns_block_readiness() {
    let mut checks = vec![Finding::Pass("ok"), Finding::Warn("optional")];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(report(&checks, &mut out, &mut err), ExitCode::SUCCESS);
    assert_eq!(out, b"[PASS] ok\n[WARN] optional\n");
    assert!(err.is_empty());
    out.clear();
    checks.push(Finding::Unknown("required"));
    assert_eq!(report(&checks, &mut out, &mut err), ExitCode::FAILURE);
    assert!(out.is_empty());
    assert_eq!(err, b"[PASS] ok\n[WARN] optional\n[UNKNOWN] required\n");
}
