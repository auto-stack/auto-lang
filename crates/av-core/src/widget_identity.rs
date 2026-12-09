//! Checked widget UUIDs use the platform entropy backend and return owned text.

use crate::host::{AdmissionError, HostError};
use crate::mir::{MirHostImport, MirModule, MirType};

pub const SYMBOL: &str = "auto.widget.uuid.v1";
pub const CAPABILITY: &str = "widget.identity/1";
const UUID_BYTES: u32 = 36;

pub fn declaration(sig: u32) -> MirHostImport {
    MirHostImport {
        category: CAPABILITY.into(),
        symbol: SYMBOL.into(),
        sig,
        capability: CAPABILITY.into(),
        max_call_bytes: UUID_BYTES,
    }
}

pub fn validate_import(module: &MirModule, import: &MirHostImport) -> Result<(), AdmissionError> {
    if *import == declaration(import.sig)
        && module.capabilities.iter().any(|cap| cap == CAPABILITY)
        && module.sig_of(import.sig).is_some_and(|sig| {
            sig.params.is_empty() && module.types.get(sig.result as usize) == Some(&MirType::Str)
        })
    {
        Ok(())
    } else {
        Err(AdmissionError {
            code: "widget.identity.signature",
            message: "widget UUID requires the declared capability and signature () -> Str".into(),
        })
    }
}

pub(crate) fn generate_uuid() -> Result<Box<[u8]>, HostError> {
    #[cfg(target_os = "windows")]
    let mut backend = crate::platform_io::Win32PlatformIo::default();
    #[cfg(target_os = "linux")]
    let mut backend = crate::platform_io::LinuxPlatformIo::default();

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        use crate::platform_io::PlatformIoBackend;
        use std::fmt::Write;

        let mut bytes = [0; 16];
        backend.rand_fill(&mut bytes)
            .map_err(|code| HostError::Io(format!("UUID entropy source failed ({code})")))?;
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let mut text = String::with_capacity(UUID_BYTES as usize);
        for (index, byte) in bytes.into_iter().enumerate() {
            if matches!(index, 4 | 6 | 8 | 10) {
                text.push('-');
            }
            write!(text, "{byte:02x}").expect("writing to a String is infallible");
        }
        Ok(text.into_bytes().into_boxed_slice())
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    Err(HostError::Io("UUID entropy source is unavailable".into()))
}
