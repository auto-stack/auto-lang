use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;

use ace_session_host::install_session_host;
use auto_ace_session::{
    ace_session_create, ace_session_op, AceSessionLimits, AceSessionOp, AceSessionOutcome,
};

const HELP: &str = "Commands: :vars, :reset, :quit, :help";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("av-repl: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let _host = install_session_host(AceSessionLimits::default())?;
    let created = ace_session_create(None, None);
    let (AceSessionOutcome::Ok, Some(session)) = (created.outcome, created.session) else {
        return Err("could not create an AV session".into());
    };

    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let interactive = stdin.is_terminal() && stdout.is_terminal();
    if interactive {
        writeln!(stdout, "ACE AV REPL")?;
        writeln!(stdout, "{HELP}")?;
    }

    let mut line = String::new();
    loop {
        if interactive {
            write!(stdout, "av> ")?;
            stdout.flush()?;
        }
        line.clear();
        if stdin.read_line(&mut line)? == 0 {
            break;
        }
        let input = line.trim();
        let op = match input {
            "" => continue,
            ":quit" => break,
            ":help" => {
                writeln!(stdout, "{HELP}")?;
                continue;
            }
            ":vars" => AceSessionOp::Vars,
            ":reset" => AceSessionOp::Reset,
            command if command.starts_with(':') => {
                writeln!(stderr, "av-repl: unknown command {command}; try :help")?;
                continue;
            }
            _ => AceSessionOp::Eval {
                input,
                wall: None,
                cancel: None,
            },
        };
        let report = ace_session_op(&session, op);
        match report.outcome {
            AceSessionOutcome::Ok => {
                if let Some(value) = report.value.display() {
                    writeln!(stdout, "{value}")?;
                }
                for entry in report.vars {
                    if let Some(value) = entry.value.display() {
                        writeln!(stdout, "{} = {value}", entry.name)?;
                    }
                }
                if input == ":reset" {
                    writeln!(stdout, "session reset")?;
                }
            }
            AceSessionOutcome::Diagnostic { code, diagnostics } => {
                writeln!(stderr, "{code}")?;
                for diagnostic in diagnostics {
                    writeln!(
                        stderr,
                        "  {} {}: {}",
                        diagnostic.stage, diagnostic.code, diagnostic.message
                    )?;
                }
            }
            AceSessionOutcome::Denied { code, message } => {
                writeln!(stderr, "{code}: {message}")?;
            }
            AceSessionOutcome::ResourceDenied { kind, message } => {
                writeln!(stderr, "{kind}: {message}")?;
            }
            AceSessionOutcome::Cancelled => writeln!(stderr, "evaluation cancelled")?,
            AceSessionOutcome::HostFailure { code, message } => {
                return Err(format!("{code}: {message}").into());
            }
        }
        stdout.flush()?;
    }
    let closed = ace_session_op(&session, AceSessionOp::Close);
    if !matches!(closed.outcome, AceSessionOutcome::Ok) {
        return Err(format!("could not close the AV session: {:?}", closed.outcome).into());
    }
    Ok(())
}
