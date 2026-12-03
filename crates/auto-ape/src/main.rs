use auto_ape::{store::pack, Command, PackageStore};
use std::io::Error;
use std::path::Path;

fn open_store(host: Option<&str>, root: &Path) -> Result<PackageStore, Box<dyn std::error::Error>> {
    Ok(match host {
        Some(host_id) => PackageStore::for_host(root, host_id)?,
        None => PackageStore::new(root),
    })
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let raw_args: Vec<_> = std::env::args_os().skip(1).collect();
    let (host, args): (Option<String>, &[_]) = match raw_args.as_slice() {
        [flag, host_id, rest @ ..] if flag == "--host" => {
            (Some(host_id.to_str().ok_or(usage())?.to_string()), rest)
        }
        other => (None, other),
    };
    match args {
        [action, declaration, payload, output] if action == "pack" => {
            pack(
                Path::new(declaration),
                Path::new(payload),
                Path::new(output),
            )?;
        }
        #[cfg(feature = "av")]
        [action, source, output] if action == "compile" => {
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(source)?
                .take(32769)
                .read_to_end(&mut bytes)?;
            let abc = auto_ape::av::compile_abc(&bytes)?;
            std::fs::write(output, abc)?;
        }
        [action, root] if action == "status" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            println!("{}", serde_json::to_string_pretty(&store.catalog()?)?);
        }
        [action, root, input] => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let revision = store.catalog()?.revision();
            let command = match action.to_str() {
                Some("install") => Command::Install(Path::new(input)),
                Some("update") => Command::Update(Path::new(input)),
                Some("rollback") => Command::Rollback(input.to_str().ok_or(usage())?),
                Some("uninstall") => Command::Uninstall(input.to_str().ok_or(usage())?),
                Some("authorize") => Command::Authorize(input.to_str().ok_or(usage())?),
                Some("revoke") => Command::Revoke(input.to_str().ok_or(usage())?),
                _ => return Err(usage().into()),
            };
            println!("{}", store.apply(revision, command)?.revision());
        }
        _ => return Err(usage().into()),
    }
    Ok(())
}

fn usage() -> Error {
    Error::other("usage: auto-ape [--host HOST] pack DECLARATION PAYLOAD OUTPUT | compile SOURCE OUTPUT (AV build) | status ROOT | install/update ROOT PACKAGE | rollback/uninstall/authorize/revoke ROOT ID")
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            std::process::ExitCode::FAILURE
        }
    }
}
