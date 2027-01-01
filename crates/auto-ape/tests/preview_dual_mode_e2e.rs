//! End-to-end dual-mode verification of `explorer.preview/v1` using the REAL
//! compiled `auto_image_preview` `cdylib` and `ape-service-host` shell.

#![cfg(not(target_arch = "wasm32"))]

use auto_ape::preview::{
    NativeArtifactEntry, NativeCdylibManifest, CAP_CODE_NATIVE_CDYLIB, CAP_PREVIEW_FILE_READ,
    EXPLORER_PREVIEW_POINT, NATIVE_CDYLIB_MANIFEST_SCHEMA,
};
use auto_ape::preview_host::{
    PreviewDispatcher, PreviewRenderRequest, PreviewStatusCode, PreviewSurface,
    ServicePreviewClient,
};
use auto_ape::store::{pack_apepkg, sign_apepkg};
use auto_ape::trust::KeyPairFile;
use auto_ape::ui::UiNode;
use auto_ape::{sha256_hex, ApeHostSdk, Error, HostingMode};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

fn resolve_cdylib_path() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("AUTO_IMAGE_PREVIEW_CDYLIB") {
        let p = PathBuf::from(&explicit);
        assert!(
            p.is_file(),
            "AUTO_IMAGE_PREVIEW_CDYLIB is set to `{explicit}` but file does not exist"
        );
        return Some(p);
    }
    let fallback = if cfg!(windows) {
        PathBuf::from("D:/autostack/auto-image/target/debug/auto_image_preview.dll")
    } else if cfg!(target_os = "macos") {
        PathBuf::from("../auto-image/target/debug/libauto_image_preview.dylib")
    } else {
        PathBuf::from("../auto-image/target/debug/libauto_image_preview.so")
    };
    if fallback.is_file() {
        Some(fallback)
    } else {
        eprintln!(
            "skip: auto-image-preview cdylib not found at `{}` (set AUTO_IMAGE_PREVIEW_CDYLIB)",
            fallback.display()
        );
        None
    }
}

fn host_target_triple() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "aarch64-unknown-linux-gnu"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else {
        "x86_64-apple-darwin"
    }
}

/// Pure-Rust minimal RGBA8 PNG writer (uncompressed zlib stored blocks).
fn make_valid_rgba_png(width: u32, height: u32) -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320 & mask);
            }
        }
        !crc
    }
    fn adler32(data: &[u8]) -> u32 {
        let (mut s1, mut s2) = (1u32, 0u32);
        for &b in data {
            s1 = (s1 + u32::from(b)) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        (s2 << 16) | s1
    }
    fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        let crc_start = out.len();
        out.extend_from_slice(tag);
        out.extend_from_slice(payload);
        let crc = crc32(&out[crc_start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }

    let mut raw = Vec::with_capacity((height * (1 + width * 4)) as usize);
    for y in 0..height {
        raw.push(0); // filter type None
        for x in 0..width {
            raw.push((x * 4) as u8);
            raw.push((y * 5) as u8);
            raw.push(160);
            raw.push(255);
        }
    }
    assert!(raw.len() <= u16::MAX as usize);
    let mut zlib = Vec::with_capacity(raw.len() + 11);
    zlib.extend_from_slice(&[0x78, 0x01]); // zlib header (no compression)
    zlib.push(0x01); // BFINAL=1, BTYPE=00 (stored)
    let len = raw.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA

    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    push_chunk(&mut png, b"IHDR", &ihdr);
    push_chunk(&mut png, b"IDAT", &zlib);
    push_chunk(&mut png, b"IEND", &[]);
    png
}

fn find_image_handle(node: &UiNode) -> Option<&str> {
    match node {
        UiNode::Image { asset_handle, .. } => Some(asset_handle.as_str()),
        UiNode::Column { children } | UiNode::Row { children } => {
            children.iter().find_map(find_image_handle)
        }
        UiNode::List { items } => items.iter().find_map(find_image_handle),
        _ => None,
    }
}

#[test]
fn dual_mode_cdylib_and_service_produce_identical_preview_and_enforce_isolation() {
    let Some(cdylib_src) = resolve_cdylib_path() else {
        return;
    };
    let service_host_bin = PathBuf::from(env!("CARGO_BIN_EXE_ape-service-host"));
    let target = host_target_triple();
    let lib_filename = cdylib_src.file_name().unwrap().to_string_lossy().into_owned();
    let rel_lib = format!("native/{lib_filename}");

    let tmp = tempfile::TempDir::new().unwrap();
    let pkg_dir = tmp.path().join("pkg");
    fs::create_dir_all(pkg_dir.join("native")).unwrap();
    let bin_bytes = fs::read(&cdylib_src).unwrap();
    fs::write(pkg_dir.join(&rel_lib), &bin_bytes).unwrap();

    let mut artifacts = BTreeMap::new();
    artifacts.insert(
        target.to_string(),
        NativeArtifactEntry {
            file: rel_lib,
            sha256: sha256_hex(&bin_bytes),
        },
    );
    let manifest = NativeCdylibManifest {
        schema: NATIVE_CDYLIB_MANIFEST_SCHEMA.to_string(),
        abi: "ape.preview.cabi/v1".to_string(),
        artifacts,
    };
    fs::write(
        pkg_dir.join("native_manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let pac = format!(
        "{{\n\
        schema: \"ape.plugin/v2\"\n\
        id: \"auto.image.preview\"\n\
        version: \"1.0.0\"\n\
        host: \"autoexplorer\"\n\
        host_api: \"1.0.0\"\n\
        state_model: \"stateless\"\n\
        hosting: {{\n\
          supported: [\"static\", \"cdylib\", \"service\"]\n\
          default: \"cdylib\"\n\
          abi: \"ape.preview.cabi/v1\"\n\
        }}\n\
        permissions: [\"{CAP_PREVIEW_FILE_READ}\", \"ui.render\", \"{CAP_CODE_NATIVE_CDYLIB}\"]\n\
        contributes: [\n\
          {{\n\
            id: \"image\"\n\
            point: \"{EXPLORER_PREVIEW_POINT}\"\n\
            suffixes: [\".png\", \".jpg\", \".webp\"]\n\
            payload: \"native_cdylib\"\n\
            file: \"native_manifest.json\"\n\
          }}\n\
        ]\n\
        }}\n"
    );
    let pac_path = pkg_dir.join("plugin.atom");
    fs::write(&pac_path, pac).unwrap();
    let apkg_path = tmp.path().join("auto.image.preview.apepkg");
    pack_apepkg(&pac_path, &pkg_dir, &apkg_path).unwrap();
    let kp = KeyPairFile::generate("k1").unwrap();
    sign_apepkg(&kp, "auto_first_party", &apkg_path).unwrap();

    let store_root = tmp.path().join("store");
    let sdk = ApeHostSdk::for_autoexplorer(&store_root).unwrap();
    sdk.store()
        .update_trust(|t| {
            t.add_publisher_key("auto_first_party", "k1", kp.public_key_hex.clone())?;
            Ok(())
        })
        .unwrap();
    sdk.sideload(&apkg_path).unwrap();

    let (pkg, contrib, _) = sdk
        .select_contribution(EXPLORER_PREVIEW_POINT, ".PNG")
        .unwrap()
        .unwrap();

    let ok_png = tmp.path().join("sample_64x48.png");
    fs::write(&ok_png, make_valid_rgba_png(64, 48)).unwrap();
    let corrupt_png = tmp.path().join("corrupt.png");
    fs::write(&corrupt_png, b"\x89PNG\r\n\x1a\nCORRUPT").unwrap();

    let handle = "media:e2e_tok_64x48";
    let ok_req = PreviewRenderRequest {
        file_path: ok_png.to_string_lossy().into_owned(),
        asset_handle: handle.to_string(),
        surface: PreviewSurface::Panel,
        max_width: 512,
        max_height: 512,
        max_pixels: 1024 * 1024,
        max_bytes: 16 * 1024 * 1024,
        request_seq: 1,
    };

    // 1. Run default in-process cdylib mode.
    let (m_cdylib, r_cdylib) = PreviewDispatcher::render_preview(
        &sdk,
        &pkg,
        &contrib,
        target,
        &ok_req,
        Some(HostingMode::Cdylib),
        true,
        Some(&service_host_bin),
        None,
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(m_cdylib, HostingMode::Cdylib);
    assert_eq!(r_cdylib.status, PreviewStatusCode::Ok);
    assert_eq!((r_cdylib.width, r_cdylib.height, r_cdylib.stride), (64, 48, 256));
    assert_eq!(r_cdylib.rgba.len(), 64 * 48 * 4);
    assert_eq!(find_image_handle(r_cdylib.ui.as_ref().unwrap()), Some(handle));

    // 2. Run out-of-process service mode on the EXACT SAME signed .apepkg.
    let (m_svc, r_svc) = PreviewDispatcher::render_preview(
        &sdk,
        &pkg,
        &contrib,
        target,
        &ok_req,
        Some(HostingMode::Service),
        false, // even when in-process cdylib is forbidden by trust policy, service succeeds!
        Some(&service_host_bin),
        None,
        Duration::from_secs(10),
    )
    .unwrap();
    assert_eq!(m_svc, HostingMode::Service);
    assert_eq!(r_svc.status, PreviewStatusCode::Ok);

    // Byte-for-byte parity across cdylib and service modes.
    assert_eq!(r_cdylib.width, r_svc.width);
    assert_eq!(r_cdylib.height, r_svc.height);
    assert_eq!(r_cdylib.stride, r_svc.stride);
    assert_eq!(r_cdylib.rgba, r_svc.rgba);
    assert_eq!(r_cdylib.meta_json, r_svc.meta_json);
    assert_eq!(r_cdylib.ui, r_svc.ui);

    // 3. Untrusted policy refuses in-process cdylib.
    assert!(matches!(
        PreviewDispatcher::render_preview(
            &sdk,
            &pkg,
            &contrib,
            target,
            &ok_req,
            Some(HostingMode::Cdylib),
            false,
            Some(&service_host_bin),
            None,
            Duration::from_secs(5),
        ),
        Err(Error::Permission(_))
    ));

    // 4. Negative controls across both modes: Corrupt, BudgetExceeded, Cancelled.
    let corrupt_req = PreviewRenderRequest {
        file_path: corrupt_png.to_string_lossy().into_owned(),
        ..ok_req.clone()
    };
    let bomb_req = PreviewRenderRequest {
        max_pixels: 4,
        ..ok_req.clone()
    };
    let cancel_flag = AtomicBool::new(true);
    for mode in [HostingMode::Cdylib, HostingMode::Service] {
        let (_, rc) = PreviewDispatcher::render_preview(
            &sdk,
            &pkg,
            &contrib,
            target,
            &corrupt_req,
            Some(mode),
            true,
            Some(&service_host_bin),
            None,
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(rc.status, PreviewStatusCode::Corrupt, "mode={mode:?}");

        let (_, rb) = PreviewDispatcher::render_preview(
            &sdk,
            &pkg,
            &contrib,
            target,
            &bomb_req,
            Some(mode),
            true,
            Some(&service_host_bin),
            None,
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(rb.status, PreviewStatusCode::BudgetExceeded, "mode={mode:?}");

        let (_, r_cancel) = PreviewDispatcher::render_preview(
            &sdk,
            &pkg,
            &contrib,
            target,
            &ok_req,
            Some(mode),
            true,
            Some(&service_host_bin),
            Some(&cancel_flag),
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(r_cancel.status, PreviewStatusCode::Cancelled, "mode={mode:?}");
    }

    // 5. Crash & timeout isolation on ServicePreviewClient.
    let crash_client = if cfg!(windows) {
        let bat = tmp.path().join("crash.cmd");
        fs::write(&bat, "@echo off\r\nexit /b 42\r\n").unwrap();
        ServicePreviewClient::new(bat)
    } else {
        let sh = tmp.path().join("crash.sh");
        fs::write(&sh, "#!/bin/sh\nexit 42\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&sh).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&sh, perms).unwrap();
        }
        ServicePreviewClient::new(sh)
    };
    let crash_res = crash_client.render(&cdylib_src, &ok_req, None, Duration::from_secs(5));
    assert!(crash_res.is_err(), "expected structured error on crashing service host");

    let slow_client = if cfg!(windows) {
        let bat = tmp.path().join("slow.cmd");
        fs::write(&bat, "@echo off\r\nping -n 6 127.0.0.1 >nul\r\n").unwrap();
        ServicePreviewClient::new(bat)
    } else {
        let sh = tmp.path().join("slow.sh");
        fs::write(&sh, "#!/bin/sh\nexec sleep 5\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&sh).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&sh, perms).unwrap();
        }
        ServicePreviewClient::new(sh)
    };
    let start = Instant::now();
    let timeout_res = slow_client.render(&cdylib_src, &ok_req, None, Duration::from_millis(250));
    assert!(matches!(timeout_res, Err(Error::Budget("service preview timeout"))));
    assert!(start.elapsed() < Duration::from_secs(3), "timeout kill took too long: {:?}", start.elapsed());
}
