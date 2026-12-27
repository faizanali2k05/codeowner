#![forbid(unsafe_code)]

use codeowner::{CodeOwners, MAX_FILE_SIZE, SEARCH_PATHS};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Usage:
  codeowner check [--file PATH] [--deny-shadowed]
  codeowner owners [--file PATH] [--require-owned] [--] PATH...
  codeowner --help
  codeowner --version

Without --file, search .github/CODEOWNERS, CODEOWNERS, then docs/CODEOWNERS
in the current directory. Paths to query are repository-relative.

Exit codes: 0 success, 1 invalid rules or policy failure, 2 usage or I/O error.";

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("codeowner: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<u8, String> {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| "arguments must be valid UTF-8".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut args = args.into_iter();
    let Some(command) = args.next() else {
        return Err("missing command; use --help".to_owned());
    };
    match command.as_str() {
        "--help" | "-h" | "help" => {
            println!("{HELP}");
            return Ok(0);
        }
        "--version" | "-V" => {
            println!("codeowner {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
        "check" | "owners" => {}
        _ => return Err(format!("unknown command {command:?}; use --help")),
    }

    let mut file = None;
    let mut deny_shadowed = false;
    let mut require_owned = false;
    let mut paths = Vec::new();
    let mut positional_only = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--" if !positional_only && command == "owners" => positional_only = true,
            "--file" if !positional_only => {
                if file.is_some() {
                    return Err("--file may only be specified once".to_owned());
                }
                file = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| "--file requires a path".to_owned())?,
                ));
            }
            "--deny-shadowed" if !positional_only && command == "check" => {
                deny_shadowed = true;
            }
            "--require-owned" if !positional_only && command == "owners" => {
                require_owned = true;
            }
            "--help" | "-h" if !positional_only => {
                println!("{HELP}");
                return Ok(0);
            }
            _ if command == "owners" && (positional_only || !arg.starts_with('-')) => {
                paths.push(arg);
            }
            _ => return Err(format!("unexpected argument {arg:?}; use --help")),
        }
    }
    if command == "owners" && paths.is_empty() {
        return Err("owners requires at least one path".to_owned());
    }

    let (file, source) = read_codeowners(file.as_deref())?;
    let owners = CodeOwners::parse(&source);
    for error in owners.errors() {
        eprintln!("{}: {error}", file.display());
    }
    // Do not report ownership from a partially invalid file in a CI check.
    if !owners.errors().is_empty() {
        return Ok(1);
    }

    if command == "check" {
        let shadowed = owners.shadowed_details();
        for detail in &shadowed {
            eprintln!(
                "{}: line {}: shadowed pattern {:?} (covered by line {}: {:?})",
                file.display(),
                detail.rule.line,
                detail.rule.pattern.as_str(),
                detail.shadowed_by.line,
                detail.shadowed_by.pattern.as_str()
            );
        }
        println!(
            "{}: {} valid rule(s), {} shadowed rule(s)",
            file.display(),
            owners.rules().len(),
            shadowed.len()
        );
        return Ok(u8::from(deny_shadowed && !shadowed.is_empty()));
    }

    let mut missing_owner = false;
    for path in paths {
        match owners.rule_for(&path) {
            Some(rule) if !rule.is_unowned() => {
                let names = rule
                    .owners
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                println!("{path}\towned\t{names}\tline {}", rule.line);
            }
            Some(rule) => {
                println!("{path}\tunowned\tline {}", rule.line);
                missing_owner = true;
            }
            None => {
                println!("{path}\tunmatched");
                missing_owner = true;
            }
        }
    }
    Ok(u8::from(require_owned && missing_owner))
}

fn read_codeowners(explicit: Option<&Path>) -> Result<(PathBuf, String), String> {
    if let Some(path) = explicit {
        let file = File::open(path).map_err(|err| format!("{}: {err}", path.display()))?;
        return read_file(path, file);
    }
    for candidate in SEARCH_PATHS {
        let path = Path::new(candidate);
        match File::open(path) {
            Ok(file) => return read_file(path, file),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(format!("{}: {err}", path.display())),
        }
    }
    Err("CODEOWNERS not found; run from the repository root or use --file".to_owned())
}

fn read_file(path: &Path, file: File) -> Result<(PathBuf, String), String> {
    let mut bytes = Vec::new();
    file.take(MAX_FILE_SIZE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    if bytes.len() > MAX_FILE_SIZE {
        return Err(format!("{}: exceeds the 3 MiB limit", path.display()));
    }
    let source =
        String::from_utf8(bytes).map_err(|_| format!("{}: invalid UTF-8", path.display()))?;
    Ok((path.to_path_buf(), source))
}
