//! Command-line behaviour: `--help`, `--version` and bad arguments are answered by
//! parsing alone, before `main` ever asks for elevated privileges.
use crate::controller::options::Options;
use clap::{Parser, error::ErrorKind};

fn rejected(argument: &str) -> clap::Error {
    Options::try_parse_from(["ns2pro-bridge", argument]).unwrap_err()
}

#[test]
fn help_and_version_exit_successfully_with_their_text() {
    let help = rejected("--help");
    assert_eq!(help.kind(), ErrorKind::DisplayHelp);
    assert_eq!(help.exit_code(), 0);
    assert!(help.to_string().contains("Usage: ns2pro-bridge"), "{help}");

    let version = rejected("--version");
    assert_eq!(version.kind(), ErrorKind::DisplayVersion);
    assert_eq!(version.exit_code(), 0);
    assert!(
        version
            .to_string()
            .contains(concat!("ns2pro-bridge ", env!("CARGO_PKG_VERSION"))),
        "{version}"
    );
}

#[test]
fn unknown_arguments_exit_with_code_two() {
    let error = rejected("--unknown-option");
    assert_eq!(error.exit_code(), 2);
    assert!(error.to_string().contains("unexpected argument"), "{error}");
}
