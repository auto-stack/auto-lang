use crate::experiment::{
    blake3_file_hex, verify_experiment_response, write_witness_noclobber, AdmittedExperiment,
    ExperimentConfig, ExperimentWitness, EXPERIMENT_WITNESS_SCHEMA,
};
use crate::protocol::{
    read_frame, read_frame_stream, write_frame, Frame, REQUEST_MAGIC, RESPONSE_MAGIC,
};
use crate::{Failure, ForeignPermit, Outcome, Request, Response, REQUEST_CAP, RESPONSE_CAP};
use auto_tool_execution::{
    run_bounded, run_bounded_cancellable, BoundedError, BoundedPolicy, ExecutionSpec, ExitKind,
    StdioPolicy, TreeScope,
};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const STDERR_CAP: usize = 64 * 1024;
const CLEANUP_BUDGET: Duration = Duration::from_secs(1);

/// PLAN-1586: Persistent resident bridge session frame header magic.
/// Followed by `flags: u8`, `witness_path_len: u32 LE`, `witness_path` UTF-8 bytes,
/// and a standard `AQ01` request frame. Clean EOF before `AS01` closes the session.
pub const SESSION_MAGIC: &[u8; 4] = b"AS01";
pub const SESSION_FLAG_FORBID_EMIT: u8 = 1 << 0;
pub const SESSION_FLAG_NO_CACHE: u8 = 1 << 1;
const MAX_WITNESS_PATH_BYTES: usize = 4096;

/// One request on an owned pipe. Partial or malformed framing cannot produce
/// a success reply and the transport closes after a single exchange.
pub fn serve(input: impl Read, output: impl Write) -> Result<(), Failure> {
    serve_inner(input, output, None)
}

pub fn serve_with_foreign(
    input: impl Read,
    output: impl Write,
    permit: &ForeignPermit,
) -> Result<(), Failure> {
    serve_inner(input, output, Some(permit))
}

/// PLAN-1521: isolated experimental codegen worker entrypoint.
/// Never reads inherited env vars; binds executable digest, AQ01 request,
/// per-unit ObjectModule ISA readback, and writes an independent witness
/// without clobbering any existing file.
pub fn serve_with_experiment(
    input: impl Read,
    mut output: impl Write,
    experiment: &AdmittedExperiment,
    witness_path: &Path,
) -> Result<(), Failure> {
    let exe =
        std::env::current_exe().map_err(|e| Failure::tool("bridge.executable", e.to_string()))?;
    let exe_digest = blake3_file_hex(&exe)?;
    if exe_digest != experiment.config.bridge_blake3 {
        return Err(Failure::admission(
            "bridge.experiment-tool-mismatch",
            format!(
                "bridge executable digest `{exe_digest}` differs from expected `{}`",
                experiment.config.bridge_blake3
            ),
        ));
    }
    let started = Instant::now();
    let frame = read_frame::<Request>(input, REQUEST_MAGIC, REQUEST_CAP)?;
    let req = frame.metadata.clone();
    let request_hash = frame.hash;
    let abc_blake3 = blake3::hash(&frame.bytes).to_hex().to_string();
    let cfg_blake3 = blake3::Hash::from(experiment.config_hash)
        .to_hex()
        .to_string();
    let (outcome, payload, witness) = match crate::execution::run_with_experiment(
        frame.metadata,
        frame.bytes,
        started,
        experiment,
    ) {
        Ok((outcome, payload, report)) => {
            let isa = experiment.native.identity().clone();
            let isa_digest = isa.digest();
            let witness = ExperimentWitness {
                schema: EXPERIMENT_WITNESS_SCHEMA.into(),
                status: "ok".into(),
                failure_code: None,
                failure_message: None,
                config_blake3: cfg_blake3,
                purpose: experiment.config.purpose.clone(),
                request_id: req.id,
                request_hash,
                abc_blake3,
                mode: req.mode,
                domains: req.domains,
                mir_schema: req.mir_schema,
                capabilities: req.capabilities,
                inputs: req.inputs,
                mir_rules_version: experiment.config.mir_rules_version.clone(),
                bridge_blake3: experiment.config.bridge_blake3.clone(),
                tool_digest: experiment.config.tool_digest.clone(),
                runtime_blake3: experiment.config.runtime_blake3.clone(),
                isa_identity: Some(isa),
                isa_identity_blake3: Some(isa_digest),
                readback: Some(report.readback),
                collection_units: report.collection_units,
                non_applicable_objects: report.non_applicable_objects,
                wrapper: Some(report.wrapper),
                runtime: Some(report.runtime),
                fn_cache: report.fn_cache,
                parallel: report.parallel,
            };
            (outcome, payload, witness)
        }
        Err(error) => {
            let witness = ExperimentWitness {
                schema: EXPERIMENT_WITNESS_SCHEMA.into(),
                status: "failure".into(),
                failure_code: Some(error.code.clone()),
                failure_message: Some(error.message.clone()),
                config_blake3: cfg_blake3,
                purpose: experiment.config.purpose.clone(),
                request_id: req.id,
                request_hash,
                abc_blake3,
                mode: req.mode,
                domains: req.domains,
                mir_schema: req.mir_schema,
                capabilities: req.capabilities,
                inputs: req.inputs,
                mir_rules_version: experiment.config.mir_rules_version.clone(),
                bridge_blake3: experiment.config.bridge_blake3.clone(),
                tool_digest: experiment.config.tool_digest.clone(),
                runtime_blake3: experiment.config.runtime_blake3.clone(),
                isa_identity: None,
                isa_identity_blake3: None,
                readback: None,
                collection_units: Vec::new(),
                non_applicable_objects: Vec::new(),
                wrapper: None,
                runtime: None,
                fn_cache: None,
                parallel: None,
            };
            (Outcome::Failure { error }, Vec::new(), witness)
        }
    };
    write_witness_noclobber(witness_path, &witness)?;
    let response = Response {
        id: req.id,
        request_hash,
        outcome,
    };
    write_response_frame(&mut output, response, &payload, RESPONSE_CAP)
}

/// PLAN-1586: Persistent resident bridge session loop (`--worker-session`).
/// Verifies the bridge executable BLAKE3 digest ONCE at session startup, then
/// serves an unbounded sequence of `(AS01 header + AQ01 request) -> AR01 response`
/// exchanges over stdin/stdout until clean EOF. Never mutates the base admitted
/// configuration across requests; per-request `forbid_emit` and `no_cache` flags
/// apply strictly to the current request.
pub fn serve_with_session(
    mut input: impl Read,
    mut output: impl Write,
    experiment: &AdmittedExperiment,
) -> Result<(), Failure> {
    let exe =
        std::env::current_exe().map_err(|e| Failure::tool("bridge.executable", e.to_string()))?;
    let exe_digest = blake3_file_hex(&exe)?;
    if exe_digest != experiment.config.bridge_blake3 {
        return Err(Failure::admission(
            "bridge.experiment-tool-mismatch",
            format!(
                "bridge executable digest `{exe_digest}` differs from expected `{}`",
                experiment.config.bridge_blake3
            ),
        ));
    }
    let cfg_blake3 = blake3::Hash::from(experiment.config_hash)
        .to_hex()
        .to_string();

    loop {
        let mut first = [0u8; 1];
        match input.read(&mut first) {
            Ok(0) => return Ok(()),
            Ok(1) => {}
            Ok(_) => unreachable!(),
            Err(e) => return Err(Failure::tool("bridge.session-io", e.to_string())),
        }
        let mut rest_hdr = [0u8; 8];
        input
            .read_exact(&mut rest_hdr)
            .map_err(|e| Failure::admission("bridge.session-frame", e.to_string()))?;
        let magic = [first[0], rest_hdr[0], rest_hdr[1], rest_hdr[2]];
        if &magic != SESSION_MAGIC {
            return Err(Failure::admission(
                "bridge.session-magic",
                "expected AS01 session request header",
            ));
        }
        let flags = rest_hdr[3];
        let wit_len = u32::from_le_bytes([rest_hdr[4], rest_hdr[5], rest_hdr[6], rest_hdr[7]])
            as usize;
        if wit_len > MAX_WITNESS_PATH_BYTES {
            return Err(Failure::admission(
                "bridge.session-witness-path",
                "session witness path exceeds maximum length",
            ));
        }
        let witness_path = if wit_len > 0 {
            let mut wb = vec![0u8; wit_len];
            input
                .read_exact(&mut wb)
                .map_err(|e| Failure::admission("bridge.session-frame", e.to_string()))?;
            let ws = String::from_utf8(wb).map_err(|e| {
                Failure::admission("bridge.session-witness-path", e.to_string())
            })?;
            Some(PathBuf::from(ws))
        } else {
            None
        };

        let started = Instant::now();
        let frame = read_frame_stream::<Request>(&mut input, REQUEST_MAGIC, REQUEST_CAP)?;
        let req = frame.metadata.clone();
        let request_hash = frame.hash;
        let is_collections = matches!(
            req.mode,
            crate::Mode::NativeHostedCollections | crate::Mode::NativeCollections
        );

        let (outcome, payload) = if is_collections {
            let abc_blake3 = blake3::hash(&frame.bytes).to_hex().to_string();
            let mut req_cfg = experiment.config.clone();
            req_cfg.mode = req.mode;
            req_cfg.abi = req.domains.abi.clone();
            if (flags & SESSION_FLAG_NO_CACHE) != 0 {
                req_cfg.fn_cache = None;
            } else if (flags & SESSION_FLAG_FORBID_EMIT) != 0 {
                if let Some(ref mut fc) = req_cfg.fn_cache {
                    fc.forbid_emit = true;
                }
            }
            let req_exp = AdmittedExperiment {
                config: req_cfg,
                config_hash: experiment.config_hash,
                native: experiment.native.clone(),
            };
            let (outcome, payload, witness) = match crate::execution::run_with_experiment(
                frame.metadata,
                frame.bytes,
                started,
                &req_exp,
            ) {
                Ok((outcome, payload, report)) => {
                    let isa = req_exp.native.identity().clone();
                    let isa_digest = isa.digest();
                    let witness = ExperimentWitness {
                        schema: EXPERIMENT_WITNESS_SCHEMA.into(),
                        status: "ok".into(),
                        failure_code: None,
                        failure_message: None,
                        config_blake3: cfg_blake3.clone(),
                        purpose: req_exp.config.purpose.clone(),
                        request_id: req.id,
                        request_hash,
                        abc_blake3,
                        mode: req.mode,
                        domains: req.domains,
                        mir_schema: req.mir_schema,
                        capabilities: req.capabilities,
                        inputs: req.inputs,
                        mir_rules_version: req_exp.config.mir_rules_version.clone(),
                        bridge_blake3: req_exp.config.bridge_blake3.clone(),
                        tool_digest: req_exp.config.tool_digest.clone(),
                        runtime_blake3: req_exp.config.runtime_blake3.clone(),
                        isa_identity: Some(isa),
                        isa_identity_blake3: Some(isa_digest),
                        readback: Some(report.readback),
                        collection_units: report.collection_units,
                        non_applicable_objects: report.non_applicable_objects,
                        wrapper: Some(report.wrapper),
                        runtime: Some(report.runtime),
                        fn_cache: report.fn_cache,
                        parallel: report.parallel,
                    };
                    (outcome, payload, witness)
                }
                Err(error) => {
                    let witness = ExperimentWitness {
                        schema: EXPERIMENT_WITNESS_SCHEMA.into(),
                        status: "failure".into(),
                        failure_code: Some(error.code.clone()),
                        failure_message: Some(error.message.clone()),
                        config_blake3: cfg_blake3.clone(),
                        purpose: req_exp.config.purpose.clone(),
                        request_id: req.id,
                        request_hash,
                        abc_blake3,
                        mode: req.mode,
                        domains: req.domains,
                        mir_schema: req.mir_schema,
                        capabilities: req.capabilities,
                        inputs: req.inputs,
                        mir_rules_version: req_exp.config.mir_rules_version.clone(),
                        bridge_blake3: req_exp.config.bridge_blake3.clone(),
                        tool_digest: req_exp.config.tool_digest.clone(),
                        runtime_blake3: req_exp.config.runtime_blake3.clone(),
                        isa_identity: None,
                        isa_identity_blake3: None,
                        readback: None,
                        collection_units: Vec::new(),
                        non_applicable_objects: Vec::new(),
                        wrapper: None,
                        runtime: None,
                        fn_cache: None,
                        parallel: None,
                    };
                    (Outcome::Failure { error }, Vec::new(), witness)
                }
            };
            if let Some(ref wp) = witness_path {
                write_witness_noclobber(wp, &witness)?;
            }
            (outcome, payload)
        } else {
            crate::execution::run(frame.metadata, frame.bytes, started, None)
                .unwrap_or_else(|error| (Outcome::Failure { error }, Vec::new()))
        };

        let response = Response {
            id: req.id,
            request_hash,
            outcome,
        };
        write_response_frame(&mut output, response, &payload, RESPONSE_CAP)?;
        output
            .flush()
            .map_err(|e| Failure::tool("bridge.session-flush", e.to_string()))?;
    }
}

fn serve_inner(
    input: impl Read,
    output: impl Write,
    permit: Option<&ForeignPermit>,
) -> Result<(), Failure> {
    serve_inner_with_cap(input, output, permit, RESPONSE_CAP)
}

fn serve_inner_with_cap(
    input: impl Read,
    mut output: impl Write,
    permit: Option<&ForeignPermit>,
    response_cap: usize,
) -> Result<(), Failure> {
    let started = Instant::now();
    let frame = read_frame::<Request>(input, REQUEST_MAGIC, REQUEST_CAP)?;
    let id = frame.metadata.id;
    let request_hash = frame.hash;
    let (outcome, payload) = crate::execution::run(frame.metadata, frame.bytes, started, permit)
        .unwrap_or_else(|error| (Outcome::Failure { error }, Vec::new()));
    let response = Response {
        id,
        request_hash,
        outcome,
    };
    write_response_frame(&mut output, response, &payload, response_cap)
}

fn write_response_frame(
    mut output: impl Write,
    mut response: Response,
    payload: &[u8],
    response_cap: usize,
) -> Result<(), Failure> {
    match write_frame(
        &mut output,
        RESPONSE_MAGIC,
        response_cap,
        &response,
        payload,
    ) {
        Ok(_) => {}
        // Frame bounds are checked before any writer call. A typed resource
        // failure preserves the request binding even when objects plus
        // metadata exceed the aggregate output cap.
        Err(error) if error.kind == crate::FailureKind::Resource => {
            response.outcome = Outcome::Failure { error };
            write_frame(&mut output, RESPONSE_MAGIC, RESPONSE_CAP, &response, &[])?;
        }
        Err(error) => return Err(error),
    }
    Ok(())
}

/// A client selects the bridge executable from trusted SDK configuration.
/// A program's IR cannot supply executables, environment overrides or paths.
pub struct Client {
    bridge: PathBuf,
    provider: Option<(PathBuf, [u8; 32])>,
}

impl Client {
    pub fn new(bridge: &Path) -> Result<Self, Failure> {
        if !bridge.is_absolute() {
            return Err(Failure::admission(
                "bridge.executable",
                "expected an absolute SDK bridge executable path",
            ));
        }
        let bridge = bridge
            .canonicalize()
            .map_err(|error| Failure::tool("bridge.executable", error.to_string()))?;
        if !bridge.is_file() {
            return Err(Failure::tool(
                "bridge.executable",
                "configured bridge executable is not a file",
            ));
        }
        Ok(Self {
            bridge,
            provider: None,
        })
    }

    pub fn with_foreign_provider(mut self, config: &Path, hash: [u8; 32]) -> Result<Self, Failure> {
        ForeignPermit::read(config, hash)?;
        self.provider = Some((
            config
                .canonicalize()
                .map_err(|error| Failure::tool("bridge.foreign-config-path", error.to_string()))?,
            hash,
        ));
        Ok(self)
    }

    pub fn run(&self, request: &Request, abc: &[u8]) -> Result<(Response, Vec<u8>), Failure> {
        self.run_inner(request, abc, None)
    }

    pub fn run_cancellable(
        &self,
        request: &Request,
        abc: &[u8],
        cancel: &AtomicBool,
    ) -> Result<(Response, Vec<u8>), Failure> {
        self.run_inner(request, abc, Some(cancel))
    }

    /// PLAN-1521: Execute one request in an isolated `--worker-experiment`
    /// subprocess, verifying AR01 framing, request ID/hash, payload digests,
    /// and the independent execution witness before returning any objects.
    pub fn run_experiment(
        &self,
        request: &Request,
        abc: &[u8],
        config_path: &Path,
        config_hash: [u8; 32],
        witness_path: &Path,
    ) -> Result<(Response, Vec<u8>, ExperimentWitness), Failure> {
        self.run_experiment_inner(request, abc, config_path, config_hash, witness_path, None)
    }

    /// PLAN-1489: Cancellable variant of `run_experiment` sharing the exact
    /// bounded process-tree reaping and cancellation semantics as `run_cancellable`.
    pub fn run_experiment_cancellable(
        &self,
        request: &Request,
        abc: &[u8],
        config_path: &Path,
        config_hash: [u8; 32],
        witness_path: &Path,
        cancel: &AtomicBool,
    ) -> Result<(Response, Vec<u8>, ExperimentWitness), Failure> {
        self.run_experiment_inner(
            request,
            abc,
            config_path,
            config_hash,
            witness_path,
            Some(cancel),
        )
    }

    fn run_experiment_inner(
        &self,
        request: &Request,
        abc: &[u8],
        config_path: &Path,
        config_hash: [u8; 32],
        witness_path: &Path,
        cancel: Option<&AtomicBool>,
    ) -> Result<(Response, Vec<u8>, ExperimentWitness), Failure> {
        let admitted = ExperimentConfig::read(config_path, config_hash)?;
        let actual_bridge = blake3_file_hex(&self.bridge)?;
        if actual_bridge != admitted.config.bridge_blake3 {
            return Err(Failure::admission(
                "bridge.experiment-tool-mismatch",
                "configured bridge binary digest does not match experiment config",
            ));
        }
        let started = Instant::now();
        let mut encoded = Vec::new();
        let hash = write_frame(&mut encoded, REQUEST_MAGIC, REQUEST_CAP, request, abc)?;
        let max = request
            .mode
            .build_budget(abc.len())
            .min(Duration::from_millis(u64::from(
                request.options.remaining_ms,
            )));
        let remaining = max.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(Failure::resource(
                "bridge.deadline",
                "the request has no remaining wall budget",
            ));
        }
        let argv: Vec<std::ffi::OsString> = vec![
            self.bridge.clone().into_os_string(),
            "--worker-experiment".into(),
            config_path.as_os_str().to_os_string(),
            blake3::Hash::from(config_hash).to_hex().to_string().into(),
            witness_path.as_os_str().to_os_string(),
        ];
        let mut spec = ExecutionSpec::new(argv);
        spec.env_remove = vec![
            crate::FOREIGN_CONFIG_ENV.into(),
            crate::FOREIGN_CONFIG_HASH_ENV.into(),
        ];
        spec.stdin = StdioPolicy::Piped;
        spec.stdin_data = Some(encoded);
        spec.tree_scope = TreeScope::ProcessTree;
        let policy = BoundedPolicy {
            exec_deadline: remaining,
            cleanup_deadline: CLEANUP_BUDGET,
            stdout_cap: Some(RESPONSE_CAP),
            stderr_cap: Some(STDERR_CAP),
        };
        let proc_res = match cancel {
            Some(cancel) => run_bounded_cancellable(&spec, &policy, cancel),
            None => run_bounded(&spec, &policy),
        }
        .map_err(transport_failure)?;
        if proc_res.kind == ExitKind::Cancelled {
            return Err(Failure::new(
                crate::FailureKind::Cancelled,
                "bridge.cancelled",
                "owned experimental bridge request was cancelled and reaped",
            ));
        }
        if proc_res.kind != ExitKind::Success {
            return Err(Failure::tool(
                "bridge.worker-exit",
                format!(
                    "experimental bridge worker exited {:?}: {}",
                    proc_res.kind,
                    String::from_utf8_lossy(proc_res.stderr.as_deref().unwrap_or_default())
                ),
            ));
        }
        let stdout = proc_res.stdout.ok_or_else(|| {
            Failure::tool(
                "bridge.worker-stdout",
                "experimental worker did not produce a response stream",
            )
        })?;
        let (response, payload) = accept_response(request, hash, &stdout)?;
        if let Outcome::Failure { ref error } = response.outcome {
            let witness = crate::experiment::read_witness(witness_path)?;
            if witness.status != "failure"
                || witness.request_id != request.id
                || witness.request_hash != hash
                || witness.failure_code.as_deref() != Some(error.code.as_str())
            {
                return Err(Failure::admission(
                    "bridge.experiment-witness-failure",
                    "failure witness does not match AR01 failure outcome",
                ));
            }
            return Ok((response, payload, witness));
        }
        let witness = verify_experiment_response(
            request,
            hash,
            abc,
            &response,
            &payload,
            &admitted.config,
            config_hash,
            witness_path,
        )?;
        Ok((response, payload, witness))
    }

    fn run_inner(
        &self,
        request: &Request,
        abc: &[u8],
        cancel: Option<&AtomicBool>,
    ) -> Result<(Response, Vec<u8>), Failure> {
        let started = Instant::now();
        let mut encoded = Vec::new();
        let hash = write_frame(&mut encoded, REQUEST_MAGIC, REQUEST_CAP, request, abc)?;
        let abc_bytes = abc.len();
        self.run_encoded(request, abc_bytes, encoded, hash, started, cancel)
    }

    /// File transport into the same contained worker exchange. The caller
    /// owns the stage directory and passes absolute paths for this request.
    /// A valid response is published atomically without replacing a result
    /// that already occupies the requested path.
    pub fn exchange_file(&self, input: &Path, target: &Path) -> Result<(), Failure> {
        let started = Instant::now();
        if !input.is_absolute() || !target.is_absolute() {
            return Err(Failure::admission(
                "bridge.stage",
                "request and response must be absolute paths",
            ));
        }
        if target
            .try_exists()
            .map_err(|error| Failure::tool("bridge.stage", error.to_string()))?
        {
            return Err(Failure::admission(
                "bridge.stage",
                "response already exists",
            ));
        }
        let file = std::fs::File::open(input)
            .map_err(|error| Failure::tool("bridge.stage", error.to_string()))?;
        let mut encoded = Vec::new();
        file.take((REQUEST_CAP + 1) as u64)
            .read_to_end(&mut encoded)
            .map_err(|error| Failure::tool("bridge.stage", error.to_string()))?;
        if encoded.len() > REQUEST_CAP {
            return Err(Failure::resource(
                "bridge.frame-size",
                "request file exceeds the input cap",
            ));
        }
        let Frame {
            metadata,
            hash,
            ref bytes,
            ..
        } = read_frame::<Request>(encoded.as_slice(), REQUEST_MAGIC, REQUEST_CAP)?;
        let (response, payload) =
            self.run_encoded(&metadata, bytes.len(), encoded, hash, started, None)?;
        let parent = target.parent().ok_or_else(|| {
            Failure::admission("bridge.stage", "response path has no parent directory")
        })?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)
            .map_err(|error| Failure::tool("bridge.stage", error.to_string()))?;
        write_frame(
            staged.as_file_mut(),
            RESPONSE_MAGIC,
            RESPONSE_CAP,
            &response,
            &payload,
        )?;
        staged
            .persist_noclobber(target)
            .map_err(|error| Failure::tool("bridge.publish", error.error.to_string()))?;
        Ok(())
    }

    fn run_encoded(
        &self,
        request: &Request,
        abc_bytes: usize,
        encoded: Vec<u8>,
        hash: [u8; 32],
        started: Instant,
        cancel: Option<&AtomicBool>,
    ) -> Result<(Response, Vec<u8>), Failure> {
        // The process wall is the same size-tiered ceiling the worker applies
        // to its execution, bounded by the caller's remaining deadline.
        let max = request
            .mode
            .build_budget(abc_bytes)
            .min(Duration::from_millis(u64::from(
                request.options.remaining_ms,
            )));
        let remaining = max.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(Failure::resource(
                "bridge.deadline",
                "the request has no remaining wall budget",
            ));
        }
        let mut argv = vec![self.bridge.clone().into_os_string()];
        if let Some((path, digest)) = self
            .provider
            .as_ref()
            .filter(|_| request.external_provider.is_some())
        {
            argv.push("--worker-foreign".into());
            argv.push(path.clone().into_os_string());
            argv.push(blake3::Hash::from(*digest).to_hex().to_string().into());
        } else {
            argv.push("--worker".into());
        }
        let mut spec = ExecutionSpec::new(argv);
        spec.env_remove = vec![
            crate::FOREIGN_CONFIG_ENV.into(),
            crate::FOREIGN_CONFIG_HASH_ENV.into(),
        ];
        spec.stdin = StdioPolicy::Piped;
        spec.stdin_data = Some(encoded);
        spec.tree_scope = TreeScope::ProcessTree;
        let policy = BoundedPolicy {
            exec_deadline: remaining,
            cleanup_deadline: CLEANUP_BUDGET,
            stdout_cap: Some(RESPONSE_CAP),
            stderr_cap: Some(STDERR_CAP),
        };
        let response = match cancel {
            Some(cancel) => run_bounded_cancellable(&spec, &policy, cancel),
            None => run_bounded(&spec, &policy),
        }
        .map_err(transport_failure)?;
        if response.kind == ExitKind::Cancelled {
            return Err(Failure::new(
                crate::FailureKind::Cancelled,
                "bridge.cancelled",
                "owned bridge request was cancelled and reaped",
            ));
        }
        if response.kind != ExitKind::Success {
            return Err(Failure::tool(
                "bridge.worker-exit",
                format!(
                    "bridge worker exited {:?}: {}",
                    response.kind,
                    String::from_utf8_lossy(response.stderr.as_deref().unwrap_or_default())
                ),
            ));
        }
        let stdout = response.stdout.ok_or_else(|| {
            Failure::tool(
                "bridge.worker-stdout",
                "worker did not produce a response stream",
            )
        })?;
        accept_response(request, hash, &stdout)
    }
}

pub fn accept_response_bytes(
    request: &Request,
    hash: [u8; 32],
    stdout: &[u8],
) -> Result<(Response, Vec<u8>), Failure> {
    accept_response(request, hash, stdout)
}

fn accept_response(
    request: &Request,
    hash: [u8; 32],
    stdout: &[u8],
) -> Result<(Response, Vec<u8>), Failure> {
    let frame = read_frame::<Response>(stdout, RESPONSE_MAGIC, RESPONSE_CAP)?;
    if request.id != frame.metadata.id || hash != frame.metadata.request_hash {
        return Err(Failure::admission(
            "bridge.response-identity",
            "response belongs to a different request",
        ));
    }
    use crate::{Mode, NativeRuntime};
    match (&frame.metadata.outcome, request.mode) {
        (Outcome::Failure { .. }, _)
        | (
            Outcome::Objects {
                runtime: NativeRuntime::None | NativeRuntime::Text,
                ..
            },
            Mode::NativeObjects,
        )
        | (
            Outcome::Objects {
                runtime: NativeRuntime::Collections,
                ..
            },
            Mode::NativeCollections | Mode::NativeHostedCollections,
        )
        | (
            Outcome::Objects {
                runtime: NativeRuntime::Scheduler,
                ..
            },
            Mode::NativeScheduler,
        )
        | (Outcome::Value { .. }, Mode::CompileTime) => {}
        _ => {
            return Err(Failure::admission(
                "bridge.response-mode",
                "response belongs to a different operation",
            ))
        }
    }
    frame.metadata.outcome.verify_payload(&frame.bytes)?;
    Ok((frame.metadata, frame.bytes))
}

fn transport_failure(error: BoundedError) -> Failure {
    match &error {
        BoundedError::ExecDeadline { cleanup, .. } if cleanup.completed => {
            Failure::resource("bridge.deadline", error.to_string())
        }
        BoundedError::StreamCap { cleanup, .. } if cleanup.completed => {
            Failure::resource("bridge.output", error.to_string())
        }
        _ => Failure::tool("bridge.worker", error.to_string()),
    }
}

#[cfg(all(
    test,
    any(
        all(windows, target_arch = "x86_64", target_env = "msvc"),
        all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
    )
))]
mod tests {
    use super::*;
    use crate::execution::EXECUTION_ENTRIES;
    use crate::{Domains, InputIdentity, Mode, Options, Value};
    use ace_av_core::contract::MIR_SCHEMA;
    use ace_av_core::mir::{
        FnSig, MirBlock, MirConst, MirFunction, MirInstr, MirModule, MirSlot, MirType, OwnerScope,
        SlotKind, Terminator,
    };

    fn fixture(mode: Mode) -> (Request, MirModule) {
        let owner = OwnerScope {
            schema: MIR_SCHEMA.into(),
            module: "framing".into(),
        };
        let mut mir = MirModule::new(owner.clone());
        let scalar = mir.intern_type(MirType::I32);
        let sig = mir.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: scalar,
        }));
        mir.consts.push(MirConst::I32(7));
        mir.funcs.push(MirFunction {
            owner: owner.clone(),
            name: "main".into(),
            sig,
            slots: vec![MirSlot {
                kind: SlotKind::Temp,
                ty: scalar,
                name: None,
            }],
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        let request = Request {
            id: [1; 16],
            mode,
            #[cfg(windows)]
            domains: Domains::windows(mode),
            #[cfg(target_os = "linux")]
            domains: Domains::spark(mode).unwrap(),
            inputs: InputIdentity {
                source: [1; 32],
                grammar: [2; 32],
                passes: [3; 32],
                stdlib: [4; 32],
                dependencies: [5; 32],
            },
            owner: owner.module,
            mir_schema: owner.schema,
            options: Options {
                remaining_ms: 2000,
                lang_nonce: if cfg!(target_os = "linux") && mode == Mode::NativeObjects {
                    11
                } else {
                    0
                },
                ..Default::default()
            },
            capabilities: vec![],
            external_provider: None,
            globals: vec![],
            initializers: vec![],
        };
        (request, mir)
    }

    fn frame(request: &Request, mir: &MirModule) -> (Vec<u8>, [u8; 32]) {
        let abc = ace_av_core::encode_abc(mir).unwrap().to_flat();
        let mut encoded = Vec::new();
        let hash = write_frame(&mut encoded, REQUEST_MAGIC, REQUEST_CAP, request, &abc).unwrap();
        (encoded, hash)
    }

    #[test]
    fn gate_rejects_bad_frames_and_owner_reference_before_either_executor() {
        let start = Instant::now();
        for mode in [Mode::CompileTime, Mode::NativeObjects] {
            EXECUTION_ENTRIES.set(0);
            let (req, mut original) = fixture(mode);
            let (valid, hash) = frame(&req, &original);

            let mut wrong_version = valid.clone();
            wrong_version[3] = b'0';
            let mut oversize = valid.clone();
            oversize[8..12].copy_from_slice(&(REQUEST_CAP as u32 + 1).to_le_bytes());
            let mut bad_digest = valid.clone();
            bad_digest[12] ^= 1;
            let mut extra = valid.clone();
            extra.push(0);
            let mut forged_metadata = serde_json::to_value(&req).unwrap();
            forged_metadata["checked"] = true.into();
            let abc = ace_av_core::encode_abc(&original).unwrap().to_flat();
            let mut forged = Vec::new();
            write_frame(
                &mut forged,
                REQUEST_MAGIC,
                REQUEST_CAP,
                &forged_metadata,
                &abc,
            )
            .unwrap();

            for (bytes, code) in [
                (&wrong_version[..], "bridge.frame-version"),
                (&oversize, "bridge.frame-size"),
                (&bad_digest, "bridge.frame-checksum"),
                (&extra, "bridge.frame-trailing"),
                (&forged, "bridge.frame-metadata"),
            ] {
                let mut out = Vec::new();
                assert_eq!(serve(bytes, &mut out).unwrap_err().code, code);
                assert!(out.is_empty());
                assert_eq!(EXECUTION_ENTRIES.get(), 0);
            }

            let mut out = Vec::new();
            serve(valid.as_slice(), &mut out).unwrap();
            let (response, payload) = accept_response(&req, hash, &out).unwrap();
            assert_executor_output(mode, response.outcome, payload);
            assert_eq!(EXECUTION_ENTRIES.get(), 1);

            original.funcs[0].blocks[0].instrs[0] = MirInstr::Const { dst: 0, value: 63 };
            let (bad_ref, bad_hash) = frame(&req, &original);
            out.clear();
            serve(bad_ref.as_slice(), &mut out).unwrap();
            let (response, payload) = accept_response(&req, bad_hash, &out).unwrap();
            assert!(
                matches!(response.outcome, Outcome::Failure { error } if error.code == "mir.const-ref")
            );
            assert!(payload.is_empty());
            assert_eq!(EXECUTION_ENTRIES.get(), 1);

            out.clear();
            serve(valid.as_slice(), &mut out).unwrap();
            let (response, payload) = accept_response(&req, hash, &out).unwrap();
            assert_executor_output(mode, response.outcome, payload);
            assert_eq!(EXECUTION_ENTRIES.get(), 2);
        }
        eprintln!(
            "gate_rejects_bad_frames_and_owner_reference_before_either_executor {:?}",
            start.elapsed()
        );
    }

    fn assert_executor_output(mode: Mode, outcome: Outcome, payload: Vec<u8>) {
        if mode == Mode::CompileTime {
            assert!(
                matches!(outcome, Outcome::Value { value: Value::I32(7), facts } if facts.root_frames == 1 && facts.live_text == 0)
            );
            assert!(payload.is_empty());
        } else {
            assert!(matches!(outcome, Outcome::Objects { .. }));
            #[cfg(windows)]
            assert_eq!(payload.get(..2), Some(&[0x64, 0x86][..]));
            #[cfg(target_os = "linux")]
            {
                assert_eq!(&payload[..4], b"\x7fELF");
                assert_eq!(&payload[18..20], &183u16.to_le_bytes());
            }
        }
    }

    #[test]
    fn a_previous_valid_response_cannot_bind_to_a_new_id_or_request_digest() {
        let start = Instant::now();
        let (mut req, mir) = fixture(Mode::CompileTime);
        let (original, hash) = frame(&req, &mir);
        let mut response = Vec::new();
        serve(original.as_slice(), &mut response).unwrap();
        assert_executor_output(
            req.mode,
            accept_response(&req, hash, &response).unwrap().0.outcome,
            vec![],
        );
        req.id[0] ^= 1;
        assert_eq!(
            accept_response(&req, hash, &response).unwrap_err().code,
            "bridge.response-identity"
        );
        req.id[0] ^= 1;
        req.inputs.source[0] ^= 1;
        let (next, next_hash) = frame(&req, &mir);
        assert_ne!(hash, next_hash);
        assert_eq!(
            accept_response(&req, next_hash, &response)
                .unwrap_err()
                .code,
            "bridge.response-identity"
        );
        response.clear();
        serve(next.as_slice(), &mut response).unwrap();
        assert_executor_output(
            req.mode,
            accept_response(&req, next_hash, &response)
                .unwrap()
                .0
                .outcome,
            vec![],
        );
        eprintln!(
            "a_previous_valid_response_cannot_bind_to_a_new_id_or_request_digest {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn oversized_response_emits_single_bound_failure_frame_and_broken_pipe_is_tool_error() {
        let start = Instant::now();
        let (req, mir) = fixture(Mode::NativeObjects);
        let (valid, hash) = frame(&req, &mir);

        let mut exact_out = Vec::new();
        serve(valid.as_slice(), &mut exact_out).unwrap();
        let exact_len = exact_out.len();
        let (exact_resp, exact_payload) = accept_response(&req, hash, &exact_out).unwrap();
        assert!(matches!(exact_resp.outcome, Outcome::Objects { .. }));
        assert!(!exact_payload.is_empty());

        // Exact cap == frame length succeeds with identical response.
        let mut at_cap = Vec::new();
        serve_inner_with_cap(valid.as_slice(), &mut at_cap, None, exact_len).unwrap();
        assert_eq!(at_cap, exact_out);

        // Cap == frame length - 1 emits ONLY a single bound AR01 failure frame (zero success prefix).
        let mut over_cap = Vec::new();
        serve_inner_with_cap(valid.as_slice(), &mut over_cap, None, exact_len - 1).unwrap();
        let (fail_resp, fail_payload) = accept_response(&req, hash, &over_cap).unwrap();
        assert_eq!(fail_resp.id, req.id);
        assert_eq!(fail_resp.request_hash, hash);
        assert!(fail_payload.is_empty());
        assert!(matches!(
            fail_resp.outcome,
            Outcome::Failure { ref error }
                if error.kind == crate::FailureKind::Resource && error.code == "bridge.frame-size"
        ));

        // Tampering an object byte and recomputing AR01 frame checksum is caught by accept_response.
        let mut tampered_payload = exact_payload.clone();
        tampered_payload[0] ^= 0xff;
        let mut tampered_wire = Vec::new();
        write_frame(
            &mut tampered_wire,
            RESPONSE_MAGIC,
            RESPONSE_CAP,
            &exact_resp,
            &tampered_payload,
        )
        .unwrap();
        assert_eq!(
            accept_response(&req, hash, &tampered_wire)
                .unwrap_err()
                .code,
            "bridge.response-object"
        );

        // Broken write pipe returns FailureKind::Tool (bridge.write), distinct from business Failure.
        struct BrokenPipeWriter;
        impl Write for BrokenPipeWriter {
            fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "simulated broken pipe",
                ))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let err = serve(valid.as_slice(), BrokenPipeWriter).unwrap_err();
        assert_eq!(err.kind, crate::FailureKind::Tool);
        assert_eq!(err.code, "bridge.write");

        eprintln!(
            "oversized_response_emits_single_bound_failure_frame_and_broken_pipe_is_tool_error {:?}",
            start.elapsed()
        );
    }
}
