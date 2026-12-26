//! PLAN-1040: the mn target model. The Windows lane stays the FROZEN
//! `x86_64-pc-windows-msvc` object/ABI it always was; this module adds
//! the Linux x86-64 ELF target (`x86_64-unknown-linux-gnu`) as a second
//! first-class target — never the host triple silently, never a cache
//! axis collapse between the two.
//!
//! PLAN-1385 (M3.5 S3a) adds the checked target description [`TargetDesc`]
//! below: the two delivered targets keep their exact mapping, and any
//! further target is identified, kept apart in every identity axis, and
//! refused by name at each stage it has not delivered yet.

use crate::config;
use crate::MnError;
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::isa::LookupError;
use std::path::Path;
use target_lexicon::Triple;

/// The admitted mn targets. Every emit/link/cache/manifest axis carries
/// the target's triple string; `WinMsvc` keeps the frozen PLAN-818
/// constants bit-for-bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MnOsTarget {
    WinMsvc,
    LinuxGnu,
}

impl MnOsTarget {
    /// The frozen target triple (identity axis in A09'/A10'/A17').
    pub fn triple(self) -> &'static str {
        match self {
            MnOsTarget::WinMsvc => crate::config::MN_TARGET,
            MnOsTarget::LinuxGnu => crate::config::MN_TARGET_LINUX,
        }
    }

    /// The private ABI tag (identity axis; targets never share an ABI tag).
    pub fn abi_tag(self) -> &'static str {
        match self {
            MnOsTarget::WinMsvc => crate::config::MN_ABI,
            MnOsTarget::LinuxGnu => crate::config::MN_ABI_LINUX,
        }
    }

    /// The runtime policy tag (identity axis).
    pub fn runtime_tag(self) -> &'static str {
        match self {
            MnOsTarget::WinMsvc => crate::config::MN_RUNTIME_TAG,
            MnOsTarget::LinuxGnu => crate::config::MN_RUNTIME_TAG_LINUX,
        }
    }

    /// Cranelift call convention of this target's private ABI.
    pub fn call_conv(self) -> CallConv {
        match self {
            MnOsTarget::WinMsvc => CallConv::WindowsFastcall,
            MnOsTarget::LinuxGnu => CallConv::SystemV,
        }
    }

    /// The import the trap path calls instead of a CRT exit: Windows
    /// keeps `ExitProcess`; Linux targets the raw `exit_group` stub
    /// `mn_exit` defined by the 1040 linux support object.
    pub fn exit_import(self) -> &'static str {
        self.desc().exit_import()
    }

    /// The process entry the OS jumps to: Windows links `ac_start` as the
    /// PE entry directly; Linux links the raw `_start` trampoline of the
    /// support object (stack align + auxv page-size read + `call ac_start`).
    pub fn link_entry(self) -> &'static str {
        match self {
            MnOsTarget::WinMsvc => crate::config::START_SYMBOL,
            MnOsTarget::LinuxGnu => crate::config::LINUX_START_TRAMPOLINE,
        }
    }

    /// True when this target's products are ELF64 x86-64 objects.
    pub fn is_elf(self) -> bool {
        matches!(self, MnOsTarget::LinuxGnu)
    }

    /// Both delivered targets, in a fixed order.
    pub const ALL: [Self; 2] = [MnOsTarget::WinMsvc, MnOsTarget::LinuxGnu];

    /// The exact checked description of this delivered target
    /// ([`TargetDesc::for_target`]).
    pub fn desc(self) -> TargetDesc {
        TargetDesc::for_target(self)
    }
}

// ---------------------------------------------------------------------------
// PLAN-1385 (M3.5 S3a): the checked target description
// ---------------------------------------------------------------------------
//
// `MnOsTarget` above stays a CLOSED two-target enum on purpose. Emitters
// branch on it with `target == LinuxGnu` / `matches!(..)` and let everything
// else fall into the Windows arm (`sched.rs`, `collections_lower.rs`), and
// `is_elf()` equates "Linux" with "ELF64 x86-64": a third variant would be
// swallowed by those old wildcards and treated as Windows. A target that is
// not one of the two delivered ones therefore never enters `MnOsTarget`.
// It is a `TargetDesc` — built only from an admitted triple or the exact
// mapping of a legacy target, never from the build host — and every
// capability (objects, executable, runtime libraries) is either delivered
// or refused by name. Every accessor below matches exhaustively, so a new
// target cannot be added without deciding each of its fields.
//
// Hand-off to the route that delivers the third target. Each stage is one
// switch in `TargetDesc::support`; every guard below asks that switch, so a
// delivering plan lifts a stage by flipping it — after, not before, its
// implementation has landed — and nothing else opens on its own:
//
// - `Objects`: `isa_builder` → `emit::make_isa_for_target`, and the ELF unit
//   cache lane (`cache::admit_elf_unit_meta`, on both put and get).
// - `Executable`: `linux_support::emit_linux_support_object_for`,
//   `console::console_native_build_elf_for_target`,
//   `linux_lang::build_direct_ac_linux_for_target` and
//   `linux_lang::build_direct_ac_linux_project_for_target` — all Linux
//   doors (`TargetDesc::require_linux_door`), all before anything is
//   compiled or staged.
// - `Runtime`: `TargetDesc::require_runtime_library`, on every static
//   runtime library the Linux doors are handed.
//
// `TargetOs`, `ObjectFormat` and `elf_machine` are listed per target and
// never derived from each other: "Linux" is not "x86", and "ELF" is not a
// calling rule (`external_c_abi` names the platform's C ABI, `abi_tag` the
// mn-private one).

/// CPU of a target — a property of the REQUESTED target, never of the build host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetArch {
    X86_64,
    Aarch64,
}

/// Operating system of a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetOs {
    Windows,
    Linux,
}

/// Relocatable object format of a target's products.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectFormat {
    Coff,
    Elf,
}

/// A capability stage of a target, in the order the S3 route delivers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetStage {
    /// Cranelift object emission. AArch64 admits the self-contained console and scalar subset.
    Objects,
    /// The startup support object, the static link and the pre-run audit of an executable.
    Executable,
    /// The static runtime libraries (text, collections, scheduler).
    Runtime,
}

impl TargetStage {
    /// What a refusal of this stage names, and the route that delivers it.
    pub const fn handoff(self) -> (&'static str, &'static str) {
        match self {
            TargetStage::Objects => ("object emission", "S3b (PLAN-1390)"),
            TargetStage::Executable => (
                "startup object, link and executable audit",
                "S3c (PLAN-1391)",
            ),
            TargetStage::Runtime => ("static runtime libraries", "S3d (PLAN-1404)"),
        }
    }
}

/// One capability level of a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetLevel {
    /// Delivered end to end by the current code.
    Delivered,
    /// The identity is admitted; use is refused by name until its stage is delivered.
    IdentifiedOnly,
}

/// What the current code delivers for one target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetSupport {
    pub objects: TargetLevel,
    pub executable: TargetLevel,
    pub runtime: TargetLevel,
}

/// A checked, explicit mn target. There is no `Default`, no host constructor
/// and no environment lookup: the only ways in are [`TargetDesc::parse`] of
/// an admitted triple and [`TargetDesc::for_target`] of a legacy target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TargetDesc(TargetId);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum TargetId {
    WindowsX86_64,
    LinuxX86_64,
    LinuxAarch64,
}

/// Why an explicit target request was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetReject {
    /// The request named the build/run host or a default instead of a target.
    HostDefault(String),
    /// Not an explicit four-field `arch-vendor-os-env` triple.
    Malformed(String),
    /// A CPU this backend cannot describe.
    UnknownArchitecture(String),
    /// A well-formed triple whose CPU/OS/environment combination is not admitted.
    NotAdmitted { triple: String },
}

impl TargetReject {
    pub fn message(&self) -> String {
        match self {
            TargetReject::HostDefault(request) => format!(
                "target `{request}` names the host or a default; a target is the explicit \
                 `arch-vendor-os-env` triple and the host triple is never a default"
            ),
            TargetReject::Malformed(why) => format!("target request refused: {why}"),
            TargetReject::UnknownArchitecture(request) => format!(
                "target `{request}`: unknown architecture; admitted CPUs are x86_64 and aarch64"
            ),
            TargetReject::NotAdmitted { triple } => {
                format!(
                    "target `{triple}` is not admitted; admitted: {}",
                    admitted_list()
                )
            }
        }
    }

    /// The structured refusal of a target request (`mn.unsupported.target`).
    pub fn into_error(self) -> MnError {
        MnError::Unsupported("target", self.message())
    }
}

impl TryFrom<&str> for TargetDesc {
    type Error = TargetReject;

    fn try_from(request: &str) -> Result<Self, Self::Error> {
        Self::parse(request)
    }
}

fn admitted_list() -> String {
    TargetDesc::ALL
        .iter()
        .map(|t| format!("`{}`", t.triple()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The Linux kernel syscall numbers the direct-AC emitters marshal. The
/// values stay single-sourced in `ace_av_core::platform_io` (PLAN-1382);
/// which table applies is a property of the TARGET, never of the host the
/// emitters were built on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinuxSyscalls {
    pub write: isize,
    pub close: isize,
    pub mmap: isize,
    pub munmap: isize,
    pub openat: isize,
    pub exit_group: isize,
}

impl TargetDesc {
    /// `x86_64-pc-windows-msvc` — exactly `MnOsTarget::WinMsvc`.
    pub const WINDOWS_X86_64: Self = Self(TargetId::WindowsX86_64);
    /// `x86_64-unknown-linux-gnu` — exactly `MnOsTarget::LinuxGnu`.
    pub const LINUX_X86_64: Self = Self(TargetId::LinuxX86_64);
    /// `aarch64-unknown-linux-gnu` — freestanding static ELF and runtimes.
    pub const LINUX_AARCH64: Self = Self(TargetId::LinuxAarch64);
    /// Every admitted target, in a fixed order.
    pub const ALL: [Self; 3] = [
        Self::WINDOWS_X86_64,
        Self::LINUX_X86_64,
        Self::LINUX_AARCH64,
    ];

    /// The exact mapping of a legacy (delivered) target.
    pub const fn for_target(legacy: MnOsTarget) -> Self {
        match legacy {
            MnOsTarget::WinMsvc => Self::WINDOWS_X86_64,
            MnOsTarget::LinuxGnu => Self::LINUX_X86_64,
        }
    }

    /// The legacy target this description is, or `None` for a target that
    /// has no delivered legacy lane (never a fallback to either of them).
    pub const fn legacy(self) -> Option<MnOsTarget> {
        match self.0 {
            TargetId::WindowsX86_64 => Some(MnOsTarget::WinMsvc),
            TargetId::LinuxX86_64 => Some(MnOsTarget::LinuxGnu),
            TargetId::LinuxAarch64 => None,
        }
    }

    /// Parse one explicit target request. Anything that is not an admitted
    /// four-field triple is refused with the reason — the host triple, a
    /// truncated triple and a known CPU under another OS never become a
    /// default.
    pub fn parse(request: &str) -> Result<Self, TargetReject> {
        if matches!(request, "" | "host" | "default" | "native" | "local") {
            return Err(TargetReject::HostDefault(request.to_string()));
        }
        if request.len() > 64 || !request.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(TargetReject::Malformed(format!(
                "`{request:?}` is not the explicit `arch-vendor-os-env` triple (printable \
                 ASCII, at most 64 bytes)"
            )));
        }
        let mut fields = request.split('-');
        let arch = fields.next().unwrap_or("");
        let vendor = fields.next().unwrap_or("");
        let os = fields.next().unwrap_or("");
        let env = fields.next().unwrap_or("");
        if fields.next().is_some() {
            return Err(TargetReject::Malformed(format!(
                "`{request}` has more than the four `arch-vendor-os-env` fields"
            )));
        }
        let admitted = match (arch, vendor, os, env) {
            ("x86_64", "pc", "windows", "msvc") => Some(Self::WINDOWS_X86_64),
            ("x86_64", "unknown", "linux", "gnu") => Some(Self::LINUX_X86_64),
            ("aarch64", "unknown", "linux", "gnu") => Some(Self::LINUX_AARCH64),
            _ => None,
        };
        if let Some(target) = admitted {
            return Ok(target);
        }
        if vendor.is_empty() || os.is_empty() || env.is_empty() {
            return Err(TargetReject::Malformed(format!(
                "`{request}` is truncated: a target is the explicit `arch-vendor-os-env` triple"
            )));
        }
        match arch {
            "x86_64" | "aarch64" => Err(TargetReject::NotAdmitted {
                triple: request.to_string(),
            }),
            _ => Err(TargetReject::UnknownArchitecture(request.to_string())),
        }
    }

    pub fn arch(self) -> TargetArch {
        match self.0 {
            TargetId::WindowsX86_64 | TargetId::LinuxX86_64 => TargetArch::X86_64,
            TargetId::LinuxAarch64 => TargetArch::Aarch64,
        }
    }

    pub fn os(self) -> TargetOs {
        match self.0 {
            TargetId::WindowsX86_64 => TargetOs::Windows,
            TargetId::LinuxX86_64 | TargetId::LinuxAarch64 => TargetOs::Linux,
        }
    }

    /// The file format of this target's object code. Listed per target: it
    /// is not derived from the OS, and it says nothing about the CPU.
    pub fn object_format(self) -> ObjectFormat {
        match self.0 {
            TargetId::WindowsX86_64 => ObjectFormat::Coff,
            TargetId::LinuxX86_64 | TargetId::LinuxAarch64 => ObjectFormat::Elf,
        }
    }

    /// The frozen target triple (identity axis).
    pub fn triple(self) -> &'static str {
        match self.0 {
            TargetId::WindowsX86_64 => config::MN_TARGET,
            TargetId::LinuxX86_64 => config::MN_TARGET_LINUX,
            TargetId::LinuxAarch64 => config::MN_TARGET_LINUX_AARCH64,
        }
    }

    /// The mn-private carrier ABI tag (identity axis). The external C ABI
    /// of the platform is a separate field ([`Self::external_c_abi`]).
    pub fn abi_tag(self) -> &'static str {
        match self.0 {
            TargetId::WindowsX86_64 => config::MN_ABI,
            TargetId::LinuxX86_64 => config::MN_ABI_LINUX,
            TargetId::LinuxAarch64 => config::MN_ABI_LINUX_AARCH64,
        }
    }

    /// The runtime policy tag (identity axis).
    pub fn runtime_tag(self) -> &'static str {
        match self.0 {
            TargetId::WindowsX86_64 => config::MN_RUNTIME_TAG,
            TargetId::LinuxX86_64 => config::MN_RUNTIME_TAG_LINUX,
            TargetId::LinuxAarch64 => config::MN_RUNTIME_TAG_LINUX_AARCH64,
        }
    }

    /// The EXTERNAL C ABI of the platform — what a foreign provider or an
    /// OS entry expects. Distinct from the mn-private carriers above: both
    /// Linux targets are "Linux", and only their external ABI says how a C
    /// argument crosses.
    pub fn external_c_abi(self) -> &'static str {
        match self.0 {
            TargetId::WindowsX86_64 => "win64",
            TargetId::LinuxX86_64 => "sysv",
            TargetId::LinuxAarch64 => "aapcs64",
        }
    }

    /// Termination symbol for the requested OS, independent of the build host.
    pub fn exit_import(self) -> &'static str {
        match self.os() {
            TargetOs::Windows => "ExitProcess",
            TargetOs::Linux => config::LINUX_EXIT_SYMBOL,
        }
    }

    /// ELF `e_machine` of this target's CPU (`EM_X86_64` = 62, `EM_AARCH64` = 183).
    pub fn elf_machine(self) -> u16 {
        match self.0 {
            TargetId::WindowsX86_64 | TargetId::LinuxX86_64 => 62,
            TargetId::LinuxAarch64 => 183,
        }
    }

    /// COFF machine of this target's CPU (`IMAGE_FILE_MACHINE_AMD64` / `_ARM64`).
    pub fn coff_machine(self) -> u16 {
        match self.0 {
            TargetId::WindowsX86_64 | TargetId::LinuxX86_64 => 0x8664,
            TargetId::LinuxAarch64 => 0xAA64,
        }
    }

    /// The `cranelift-codegen` cargo feature of this target's CPU backend.
    pub fn isa_feature(self) -> &'static str {
        match self.0 {
            TargetId::WindowsX86_64 | TargetId::LinuxX86_64 => "x86",
            TargetId::LinuxAarch64 => "arm64",
        }
    }

    pub fn support(self) -> TargetSupport {
        match self.0 {
            TargetId::WindowsX86_64 | TargetId::LinuxX86_64 | TargetId::LinuxAarch64 => {
                TargetSupport {
                    objects: TargetLevel::Delivered,
                    executable: TargetLevel::Delivered,
                    runtime: TargetLevel::Delivered,
                }
            }
        }
    }

    pub(crate) fn call_conv(self) -> CallConv {
        match self.os() {
            TargetOs::Windows => CallConv::WindowsFastcall,
            TargetOs::Linux => CallConv::SystemV,
        }
    }

    pub fn level(self, stage: TargetStage) -> TargetLevel {
        match stage {
            TargetStage::Objects => self.support().objects,
            TargetStage::Executable => self.support().executable,
            TargetStage::Runtime => self.support().runtime,
        }
    }

    /// Admit one capability stage. An identified-only target is refused with
    /// its triple, the stage and the route that will deliver it
    /// (`mn.unsupported.target`) — it never falls back to another
    /// architecture's delivered stage.
    pub fn require(self, stage: TargetStage) -> Result<(), MnError> {
        if self.level(stage) == TargetLevel::Delivered {
            return Ok(());
        }
        let (what, route) = stage.handoff();
        Err(MnError::Unsupported(
            "target",
            format!(
                "`{}` is identified but its {what} are not delivered (PLAN-1385); due from {route}. \
                 Refusing — no fallback to another architecture",
                self.triple()
            ),
        ))
    }

    /// Admit this target into a Linux build door (the startup support
    /// object, the console ELF door, the direct-AC Linux doors). Being
    /// delivered is not enough: the Windows target is delivered too, but it
    /// has its own PE lane and never takes an ELF door — a request for it is
    /// refused here instead of being built as a Linux product.
    pub fn require_linux_door(self) -> Result<(), MnError> {
        match self.0 {
            TargetId::LinuxX86_64 => Ok(()),
            TargetId::LinuxAarch64 => self.require(TargetStage::Executable),
            TargetId::WindowsX86_64 => Err(MnError::Unsupported(
                "target",
                format!(
                    "`{}` is a Windows PE target: it has no Linux build door",
                    self.triple()
                ),
            )),
        }
    }

    /// Whether this BUILD compiled in the Cranelift backend of the target's
    /// CPU. A fact about the build, not a permission: `cranelift-codegen`'s
    /// default `host-arch` feature enables only the build host's backend, so
    /// this differs between an x86-64 and an AArch64 host. Whether anything
    /// may be emitted is [`Self::isa_builder`]'s decision.
    pub fn isa_backend_compiled_in(self) -> bool {
        self.triple()
            .parse::<Triple>()
            .is_ok_and(|triple| cranelift_codegen::isa::lookup(triple).is_ok())
    }

    /// The Cranelift ISA builder for object emission under this target. The
    /// capability decides first, then the backend: an identified-only target
    /// is refused even when its backend happens to be compiled in, and a
    /// delivered target whose backend is missing is diagnosed by triple and
    /// stage instead of falling back to the host ISA.
    pub fn isa_builder(self) -> Result<cranelift_codegen::isa::Builder, MnError> {
        self.require(TargetStage::Objects)?;
        let triple: Triple = self.triple().parse().map_err(|e| {
            MnError::Infra(format!(
                "admitted triple {} rejected by target-lexicon: {e:?}",
                self.triple()
            ))
        })?;
        isa_builder_with(self, triple, cranelift_codegen::isa::lookup)
    }

    /// The Linux kernel syscall numbers this target's emitters marshal, or
    /// `None` for a target without a Linux kernel boundary. Selected by the
    /// target: the x86-64 table stays x86-64 on an AArch64 build host and the
    /// AArch64 table is reachable on an x86-64 one.
    pub fn linux_syscalls(self) -> Option<LinuxSyscalls> {
        use ace_av_core::platform_io::{linux_sysno, linux_sysno_aarch64};
        match self.0 {
            TargetId::WindowsX86_64 => None,
            TargetId::LinuxX86_64 => Some(LinuxSyscalls {
                write: linux_sysno::WRITE,
                close: linux_sysno::CLOSE,
                mmap: linux_sysno::MMAP,
                munmap: linux_sysno::MUNMAP,
                openat: linux_sysno::OPENAT,
                exit_group: linux_sysno::EXIT_GROUP,
            }),
            TargetId::LinuxAarch64 => Some(LinuxSyscalls {
                write: linux_sysno_aarch64::WRITE,
                close: linux_sysno_aarch64::CLOSE,
                mmap: linux_sysno_aarch64::MMAP,
                munmap: linux_sysno_aarch64::MUNMAP,
                openat: linux_sysno_aarch64::OPENAT,
                exit_group: linux_sysno_aarch64::EXIT_GROUP,
            }),
        }
    }

    /// Admit one static runtime library for this target BEFORE anything is
    /// compiled against it. Every object-code member of the `ar` archive
    /// must carry this target's machine; a library of another architecture
    /// or file format — the x86-64 Linux runtimes handed to an AArch64
    /// request, a Windows `.lib` handed to a Linux one — is refused by
    /// member and machine, and a runtime stage that is not delivered yet is
    /// refused before the file is even opened.
    pub fn require_runtime_library(self, path: &Path) -> Result<(), MnError> {
        self.require(TargetStage::Runtime)?;
        let bytes = std::fs::read(path).map_err(|e| {
            MnError::Infra(format!(
                "PREPARATION_REQUIRED: runtime library {} cannot be read: {e}",
                path.display()
            ))
        })?;
        self.check_runtime_members(path, &bytes, |_| Ok(()))
    }

    /// Verify already-read static archive bytes for this target (no re-open TOCTOU).
    pub fn check_runtime_archive_bytes(self, path: &Path, bytes: &[u8]) -> Result<(), MnError> {
        self.require(TargetStage::Runtime)?;
        self.check_runtime_members(path, bytes, |_| Ok(()))
    }

    pub(crate) fn check_runtime_members(
        self,
        path: &Path,
        bytes: &[u8],
        mut inspect: impl FnMut(&[u8]) -> Result<(), MnError>,
    ) -> Result<(), MnError> {
        let refuse = |member: &str, found: &str| {
            Err::<(), MnError>(MnError::Unsupported(
                "target-runtime",
                format!(
                    "runtime library {}: member `{member}` is {found}, but target `{}` links {}; \
                     refusing before use",
                    path.display(),
                    self.triple(),
                    self.linked_object_code()
                ),
            ))
        };
        let Some(mut at) = bytes.strip_prefix(b"!<arch>\n") else {
            return refuse("<file>", "not an ar archive (static library)");
        };
        let mut objects = 0usize;
        while !at.is_empty() {
            let Some(header) = at.get(..60) else {
                return refuse("<trailer>", "a truncated archive member header");
            };
            if &header[58..60] != b"`\n" {
                return refuse("<header>", "not an ar member header");
            }
            let size: usize = std::str::from_utf8(&header[48..58])
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .ok_or_else(|| {
                    MnError::Infra(format!(
                        "runtime library {}: bad member size",
                        path.display()
                    ))
                })?;
            let Some(body) = at.get(60..60 + size) else {
                return refuse("<member>", "a member shorter than its header claims");
            };
            let name = String::from_utf8_lossy(&header[..16])
                .trim_end()
                .to_string();
            at = &at[60 + size..];
            at = at.strip_prefix(b"\n").unwrap_or(at);
            match member_object(body) {
                MemberObject::Other => continue,
                found if found.is_native_to(self) => inspect(body)?,
                found => return refuse(&name, &found.describe()),
            }
            objects += 1;
        }
        if objects == 0 {
            return refuse("<archive>", "an archive without object code");
        }
        Ok(())
    }

    /// How the admission names the object code this target links.
    fn linked_object_code(&self) -> String {
        match self.object_format() {
            ObjectFormat::Coff => format!(
                "COFF machine {:#06x} ({})",
                self.coff_machine(),
                self.arch().name()
            ),
            ObjectFormat::Elf => format!(
                "ELF machine {} ({})",
                self.elf_machine(),
                self.arch().name()
            ),
        }
    }
}

impl TargetArch {
    pub fn name(self) -> &'static str {
        match self {
            TargetArch::X86_64 => "x86-64",
            TargetArch::Aarch64 => "AArch64",
        }
    }
}

fn isa_builder_with(
    target: TargetDesc,
    triple: Triple,
    lookup: impl FnOnce(Triple) -> Result<cranelift_codegen::isa::Builder, LookupError>,
) -> Result<cranelift_codegen::isa::Builder, MnError> {
    lookup(triple).map_err(|reason| {
        let why = match reason {
            LookupError::SupportDisabled => format!(
                "its Cranelift `{}` backend is not compiled into this build (feature not enabled)",
                target.isa_feature()
            ),
            LookupError::Unsupported => "Cranelift has no backend for it".to_string(),
        };
        MnError::Unsupported(
            "target-isa",
            format!(
                "object emission for `{}` cannot select an ISA: {why}; refusing — no fallback to \
                 the host or default ISA",
                target.triple()
            ),
        )
    })
}

/// What the first bytes of an archive member say its object code is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MemberObject {
    /// Not object code (a symbol index, a long-name table, Rust metadata, ...).
    Other,
    /// An ELF object: `e_machine` at offset 18.
    Elf(u16),
    /// A COFF object or import member and its machine word; 0 when the
    /// member is too short to carry one.
    Coff(u16),
}

impl MemberObject {
    /// Whether this is the object code `target` links.
    fn is_native_to(self, target: TargetDesc) -> bool {
        match (self, target.object_format()) {
            (MemberObject::Elf(machine), ObjectFormat::Elf) => machine == target.elf_machine(),
            (MemberObject::Coff(machine), ObjectFormat::Coff) => machine == target.coff_machine(),
            _ => false,
        }
    }

    fn describe(self) -> String {
        match self {
            MemberObject::Other => "not object code".to_string(),
            MemberObject::Elf(62) => "ELF machine 62 (x86-64)".to_string(),
            MemberObject::Elf(183) => "ELF machine 183 (AArch64)".to_string(),
            MemberObject::Elf(m) => format!("ELF machine {m}"),
            MemberObject::Coff(0x8664) => "COFF machine 0x8664 (x86-64)".to_string(),
            MemberObject::Coff(0xAA64) => "COFF machine 0xaa64 (ARM64)".to_string(),
            MemberObject::Coff(m) => format!("COFF machine {m:#06x}"),
        }
    }
}

/// COFF machine words this admission can name (anything else is not object
/// code it would admit).
const COFF_MACHINES: [u16; 5] = [0x014C, 0x01C4, 0x8664, 0xAA64, 0x5064];

fn member_object(body: &[u8]) -> MemberObject {
    let word = |at: usize| {
        body.get(at..at + 2)
            .map(|m| u16::from_le_bytes([m[0], m[1]]))
            .unwrap_or(0)
    };
    if body.starts_with(b"\x7fELF") {
        return MemberObject::Elf(word(18));
    }
    // A COFF object header leads with its machine word; an import member
    // (Sig1 = 0x0000, Sig2 = 0xFFFF) keeps the machine at offset 6 instead.
    if COFF_MACHINES.contains(&word(0)) {
        return MemberObject::Coff(word(0));
    }
    if body.starts_with(&[0, 0, 0xFF, 0xFF]) {
        return MemberObject::Coff(word(6));
    }
    MemberObject::Other
}

#[cfg(test)]
#[path = "mn_target_plan1385_tests.rs"]
mod plan1385_tests;
