use auto_ape::{store::pack, Command, PackageStore};
use std::io::Error;
use std::path::Path;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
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
            let store = PackageStore::new(root);
            println!("{}", serde_json::to_string_pretty(&store.catalog()?)?);
        }
        [action, root, input] => {
            let store = PackageStore::new(root);
            let revision = store.catalog()?.revision();
            let command = match action.to_str() {
                Some("install") => Command::Install(Path::new(input)),
                Some("update") => Command::Update(Path::new(input)),
                Some("rollback") => Command::Rollback(input.to_str().ok_or(usage())?),
                Some("uninstall") => Command::Uninstall(input.to_str().ok_or(usage())?),
                _ => return Err(usage().into()),
            };
            println!("{}", store.apply(revision, command)?.revision());
        }
        _ => return Err(usage().into()),
    }
    Ok(())
}

fn usage() -> Error {
    Error::other("usage: auto-ape pack DECLARATION PAYLOAD OUTPUT | compile SOURCE OUTPUT (AV build) | status ROOT | install/update ROOT PACKAGE | rollback/uninstall ROOT ID")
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
