use ace_stdlib_native::{
    build_offline_pack_dir, host_target_triple, import_offline_pack_dir, NativeLibId,
    DEFAULT_TOOLCHAIN_VERSION,
};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_dir: Option<PathBuf> = None;
    let mut import_dir: Option<PathBuf> = None;
    let mut cache_root: Option<PathBuf> = None;
    let mut target = host_target_triple().to_string();
    let mut toolchain_ver = DEFAULT_TOOLCHAIN_VERSION.to_string();
    let mut tls_path: Option<PathBuf> = None;
    let mut sqlite_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" if i + 1 < args.len() => {
                out_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--import" if i + 1 < args.len() => {
                import_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--cache-root" if i + 1 < args.len() => {
                cache_root = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--target" if i + 1 < args.len() => {
                target = args[i + 1].clone();
                i += 2;
            }
            "--toolchain-version" if i + 1 < args.len() => {
                toolchain_ver = args[i + 1].clone();
                i += 2;
            }
            "--tls" if i + 1 < args.len() => {
                tls_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--sqlite" if i + 1 < args.len() => {
                sqlite_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => {
                eprintln!("unknown or incomplete flag: {other}");
                return ExitCode::FAILURE;
            }
        }
    }

    if let Some(src) = import_dir {
        let root = cache_root.unwrap_or_else(|| {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(|h| PathBuf::from(h).join(".auto").join("toolchains"))
                .expect("home dir")
        });
        match import_offline_pack_dir(&src, &root, &target) {
            Ok(dst) => {
                println!("imported stdlib-native pack to {}", dst.display());
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("import failed: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    let Some(out) = out_dir else {
        eprintln!("usage: prepare-stdlib-native --out <dir> [--target <triple>] [--toolchain-version <ver>] [--tls <path>] [--sqlite <path>] | --import <pack_dir> [--cache-root <dir>]");
        return ExitCode::FAILURE;
    };

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .expect("current_exe parent");
    let tls = tls_path.unwrap_or_else(|| exe_dir.join(NativeLibId::Tls.filename_for_target(&target)));
    let sqlite =
        sqlite_path.unwrap_or_else(|| exe_dir.join(NativeLibId::Sqlite.filename_for_target(&target)));

    match build_offline_pack_dir(
        &out,
        &target,
        &toolchain_ver,
        &[
            (NativeLibId::Tls, &tls),
            (NativeLibId::Sqlite, &sqlite),
        ],
    ) {
        Ok(dir) => {
            println!("stdlib-native offline pack ready at {}", dir.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("prepare-stdlib-native failed: {e}");
            ExitCode::FAILURE
        }
    }
}
