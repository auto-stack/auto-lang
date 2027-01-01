//! Lightweight generic APE Service Host shell (`mode: "service"`).
//!
//! Reads one length-prefixed JSON [`ServiceHostRequest`] frame from `stdin`,
//! loads the verified `cdylib` implementing `ape.preview.cabi/v1`, executes the
//! preview request in an isolated process, and writes one framed response to `stdout`.

use auto_ape::preview_host::{
    encode_service_response_frame, NativePreviewCdylib, ServiceHostRequest,
    ServiceHostResponseMeta, MAX_SERVICE_REQUEST_BYTES,
};
use std::io::{self, Read, Write};
use std::path::Path;

fn run() -> Result<(), String> {
    let mut stdin = io::stdin().lock();
    let mut len_buf = [0u8; 4];
    stdin
        .read_exact(&mut len_buf)
        .map_err(|err| format!("failed reading request length: {err}"))?;
    let req_len = u32::from_le_bytes(len_buf) as usize;
    if req_len == 0 || req_len > MAX_SERVICE_REQUEST_BYTES {
        return Err(format!("invalid request length {req_len}"));
    }
    let mut req_buf = vec![0u8; req_len];
    stdin
        .read_exact(&mut req_buf)
        .map_err(|err| format!("failed reading request payload: {err}"))?;

    let req: ServiceHostRequest =
        serde_json::from_slice(&req_buf).map_err(|err| format!("invalid request json: {err}"))?;
    let cdylib =
        NativePreviewCdylib::load(Path::new(&req.cdylib_path)).map_err(|err| err.to_string())?;
    let result = cdylib
        .render(&req.preview, None)
        .map_err(|err| err.to_string())?;
    let ui_json = result
        .ui
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|err| err.to_string())?;
    let meta = ServiceHostResponseMeta {
        status: result.status,
        diagnostic: result.diagnostic,
        width: result.width,
        height: result.height,
        stride: result.stride,
        ui_json,
        meta_json: result.meta_json,
    };
    let frame = encode_service_response_frame(&meta, &result.rgba).map_err(|err| err.to_string())?;
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(&frame)
        .map_err(|err| format!("failed writing response frame: {err}"))?;
    stdout
        .flush()
        .map_err(|err| format!("failed flushing stdout: {err}"))?;
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
