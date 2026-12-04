use auto_ape::{
    dev::{
        dev_reload_once, init_plugin_project, publish_plugin_to_tuf_catalog, test_plugin_project,
        DevTemplate,
    },
    store::{inspect_apepkg, pack, pack_apepkg, sign_apepkg, sign_package_dir},
    Command, KeyPairFile, PackageStore,
};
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
        [action, key_path] if action == "keygen" => {
            let pair = KeyPairFile::generate("k1")?;
            pair.save(Path::new(key_path))?;
            println!("{}", pair.public_key_hex);
        }
        [action, key_path, key_id] if action == "keygen" => {
            let pair = KeyPairFile::generate(key_id.to_str().ok_or(usage())?)?;
            pair.save(Path::new(key_path))?;
            println!("{}", pair.public_key_hex);
        }
        [action, key_path, publisher, pkg_dir] if action == "sign" => {
            let pair = KeyPairFile::load(Path::new(key_path))?;
            sign_package_dir(
                &pair,
                publisher.to_str().ok_or(usage())?,
                Path::new(pkg_dir),
            )?;
        }
        [action, root, publisher, key_id, pubkey_hex] if action == "trust-add" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let pub_id = publisher.to_str().ok_or(usage())?;
            let kid = key_id.to_str().ok_or(usage())?;
            let pk = pubkey_hex.to_str().ok_or(usage())?;
            let (trust, _) = store.update_trust(|cfg| cfg.add_publisher_key(pub_id, kid, pk))?;
            println!("{}", trust.policy_version);
        }
        [action, root] if action == "trust-status" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            println!("{}", serde_json::to_string_pretty(&store.trust_config()?)?);
        }
        [action, root, flag] if action == "require-signed" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let val: bool = flag.to_str().ok_or(usage())?.parse()?;
            let (trust, _) = store.update_trust(|cfg| {
                cfg.require_signed = val;
                Ok(())
            })?;
            println!("{}", trust.policy_version);
        }
        [action, root, publisher] if action == "revoke-publisher" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let pub_id = publisher.to_str().ok_or(usage())?;
            let (_, catalog) = store.update_trust(|cfg| {
                cfg.revoke_publisher(pub_id);
                Ok(())
            })?;
            println!("{}", catalog.revision());
        }
        [action, root, publisher, key_id] if action == "revoke-key" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let pub_id = publisher.to_str().ok_or(usage())?;
            let kid = key_id.to_str().ok_or(usage())?;
            let (_, catalog) = store.update_trust(|cfg| {
                cfg.revoke_key(pub_id, kid);
                Ok(())
            })?;
            println!("{}", catalog.revision());
        }
        [action, root, id, version] if action == "revoke-version" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let pkg_id = id.to_str().ok_or(usage())?;
            let ver = version.to_str().ok_or(usage())?;
            let (_, catalog) = store.update_trust(|cfg| {
                cfg.revoke_package(pkg_id, ver);
                Ok(())
            })?;
            println!("{}", catalog.revision());
        }
        [action, root, base_url] if action == "remote-set" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let cfg = store.set_remote_source(base_url.to_str().ok_or(usage())?)?;
            println!("{}", cfg.source_url);
        }
        [action, root] if action == "remote-list" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            println!("{}", serde_json::to_string_pretty(&store.remote_list()?)?);
        }
        [action, root, id, version] if action == "remote-install" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let (cat, _) = store.remote_install_with(
                id.to_str().ok_or(usage())?,
                version.to_str().ok_or(usage())?,
                |_, _| Ok(()),
            )?;
            println!("{}", cat.revision());
        }
        [action, root, id, version] if action == "remote-update" => {
            let store = open_store(host.as_deref(), Path::new(root))?;
            let (cat, _) = store.remote_update_with(
                id.to_str().ok_or(usage())?,
                version.to_str().ok_or(usage())?,
                |_, _| Ok(()),
            )?;
            println!("{}", cat.revision());
        }
        [action, declaration, payload, output] if action == "pack" => {
            pack(
                Path::new(declaration),
                Path::new(payload),
                Path::new(output),
            )?;
        }
        [action, declaration, payload_root, out_pkg] if action == "pack-pkg" => {
            pack_apepkg(
                Path::new(declaration),
                Path::new(payload_root),
                Path::new(out_pkg),
            )?;
        }
        [action, key_path, publisher, pkg_path] if action == "sign-pkg" => {
            let pair = KeyPairFile::load(Path::new(key_path))?;
            sign_apepkg(
                &pair,
                publisher.to_str().ok_or(usage())?,
                Path::new(pkg_path),
            )?;
        }
        [action, pkg_path] if action == "inspect-pkg" => {
            let pkg = inspect_apepkg(Path::new(pkg_path))?;
            println!("{}", serde_json::to_string_pretty(&pkg)?);
        }
        [action, dir, id, template] if action == "init" => {
            let tpl = DevTemplate::parse(template.to_str().ok_or(usage())?)?;
            init_plugin_project(Path::new(dir), id.to_str().ok_or(usage())?, tpl)?;
            println!("initialized {} ({})", id.to_string_lossy(), tpl.as_str());
        }
        [action, dir] if action == "test" => {
            let report = test_plugin_project(Path::new(dir))?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        [action, dir, sandbox_root] if action == "dev" => {
            let outcome = dev_reload_once(Path::new(dir), Path::new(sandbox_root))?;
            println!("{}", serde_json::to_string_pretty(&outcome)?);
        }
        [action, dir, key_path, publisher, source_id, out_dir] if action == "publish" => {
            let pair = KeyPairFile::load(Path::new(key_path))?;
            let out = publish_plugin_to_tuf_catalog(
                Path::new(dir),
                &pair,
                publisher.to_str().ok_or(usage())?,
                source_id.to_str().ok_or(usage())?,
                Path::new(out_dir),
                1,
                4_000_000_000,
            )?;
            println!("{}", serde_json::to_string_pretty(&out)?);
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
                Some("approve-update") => Command::ApproveUpdate(input.to_str().ok_or(usage())?),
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
