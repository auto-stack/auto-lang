//! Canonical stdlib/IO operation port contract bindings for `ace-a2x-python`.
//!
//! Mirrors `stdlib/contracts/operations.toml` identity, parameter directions,
//! error contract, and explicit resource-handle lifecycle requirements so that
//! the Python runtime helper never invents ad-hoc names or hardcodes outcomes.

use ace_core::runtime_contract::sha256_hex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParamDirection {
    View,
    Mut,
    Move,
}

impl ParamDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            ParamDirection::View => "View",
            ParamDirection::Mut => "Mut",
            ParamDirection::Move => "Move",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PortParamSpec {
    pub ty: &'static str,
    pub direction: ParamDirection,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PortContract {
    pub operation_id: &'static str,
    pub semantic_version: u32,
    pub module: &'static str,
    pub symbol: &'static str,
    pub params: Vec<PortParamSpec>,
    pub returns: &'static str,
    pub error_contract: &'static str,
    pub dependency_identity: String,
}

impl PortContract {
    pub fn signature_tag(&self) -> String {
        let p: Vec<String> = self
            .params
            .iter()
            .map(|x| format!("{}:{}", x.direction.as_str(), x.ty))
            .collect();
        format!(
            "{}@v{}({})->{}",
            self.operation_id,
            self.semantic_version,
            p.join(","),
            self.returns
        )
    }
}

#[derive(Clone, Debug)]
pub struct StdlibPortCatalog {
    pub runtime_version: &'static str,
    pub runtime_sha256: String,
    pub ports: Vec<PortContract>,
}

impl StdlibPortCatalog {
    pub fn verify_call(
        &self,
        operation_id: &str,
        semantic_version: u32,
        directions: &[ParamDirection],
        runtime_sha256: &str,
    ) -> Result<&PortContract, String> {
        if runtime_sha256 != self.runtime_sha256 {
            return Err(format!(
                "port dependency identity mismatch for `{operation_id}`: expected {}, got {runtime_sha256}",
                self.runtime_sha256
            ));
        }
        let port = self
            .ports
            .iter()
            .find(|p| p.operation_id == operation_id)
            .ok_or_else(|| format!("unknown stdlib port `{operation_id}`"))?;
        if port.semantic_version != semantic_version {
            return Err(format!(
                "port `{operation_id}` semantic_version mismatch: expected {}, got {semantic_version}",
                port.semantic_version
            ));
        }
        if port.params.len() != directions.len()
            || port
                .params
                .iter()
                .zip(directions.iter())
                .any(|(spec, got)| spec.direction != *got)
        {
            return Err(format!(
                "port `{operation_id}` parameter direction/arity mismatch"
            ));
        }
        Ok(port)
    }

    /// Deterministic SHA-256 fingerprint of runtime + full ordered stdlib port contract table.
    pub fn canonical_fingerprint(&self) -> String {
        let mut buf = format!("{}|{}|", self.runtime_version, self.runtime_sha256);
        for p in &self.ports {
            buf.push_str(&p.signature_tag());
            buf.push(';');
        }
        sha256_hex(buf.as_bytes())
    }
}

/// Default canonical port catalog bound to the given runtime helper source SHA-256.
pub fn default_stdlib_port_catalog(runtime_source: &str) -> StdlibPortCatalog {
    let runtime_sha256 = sha256_hex(runtime_source.as_bytes());
    let dep = format!("{}@{}", crate::runtime::PY_RUNTIME_VERSION, runtime_sha256);
    let mk = |operation_id, module, symbol, params, returns, error_contract| PortContract {
        operation_id,
        semantic_version: 1,
        module,
        symbol,
        params,
        returns,
        error_contract,
        dependency_identity: dep.clone(),
    };
    StdlibPortCatalog {
        runtime_version: crate::runtime::PY_RUNTIME_VERSION,
        runtime_sha256,
        ports: vec![
            mk(
                "math.private_square",
                "std.math",
                "square",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "Trap(Overflow)",
            ),
            mk(
                "math.private_cube",
                "std.math",
                "cube",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "Trap(Overflow)",
            ),
            mk(
                "text.byte_length",
                "std.text",
                "byte_len",
                vec![PortParamSpec {
                    ty: "str",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "text.equal",
                "std.text",
                "equal",
                vec![
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                ],
                "bool",
                "None",
            ),
            mk(
                "text.clone",
                "std.text",
                "owned",
                vec![PortParamSpec {
                    ty: "str",
                    direction: ParamDirection::View,
                }],
                "Str",
                "Trap(Resource)",
            ),
            // PLAN-1041: the common output capability's platform-operation
            // ports (the a2x realization of the reserved stdlib platform
            // calls). Errors are deterministic negative i32 codes — the
            // same contract as the AV/AC backends — never traps.
            mk(
                "io.stdout",
                "std.platform",
                "io_stdout",
                vec![],
                "int",
                "None",
            ),
            mk(
                "io.stderr",
                "std.platform",
                "io_stderr",
                vec![],
                "int",
                "None",
            ),
            mk(
                "io.console_kind",
                "std.platform",
                "io_console_kind",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "io.write_some_slice",
                "std.platform",
                "io_write_some_slice",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "io.console_write16",
                "std.platform",
                "io_console_write16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "io.last_error",
                "std.platform",
                "io_last_error",
                vec![],
                "int",
                "None",
            ),
            // PLAN-973 system-resource ports (python target runtime)
            mk(
                "io.stdin",
                "std.platform",
                "io_stdin",
                vec![],
                "int",
                "None",
            ),
            mk(
                "io.stdin_read_some",
                "std.platform",
                "io_stdin_read_some",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "mem.read_u8",
                "std.platform",
                "mem_read_u8",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.open_w16",
                "std.platform",
                "file_open_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.open_bytes",
                "std.platform",
                "file_open_bytes",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.read_some",
                "std.platform",
                "file_read_some",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.write_some",
                "std.platform",
                "file_write_some",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.seek",
                "std.platform",
                "file_seek",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.tell",
                "std.platform",
                "file_tell",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.hi",
                "std.platform",
                "file_hi",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.size",
                "std.platform",
                "file_size",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.mtime_ms",
                "std.platform",
                "file_mtime_ms",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.flush",
                "std.platform",
                "file_flush",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.close",
                "std.platform",
                "file_close",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.path_attrs_w16",
                "std.platform",
                "file_path_attrs_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.path_attrs_bytes",
                "std.platform",
                "file_path_attrs_bytes",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.delete_w16",
                "std.platform",
                "file_delete_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.delete_bytes",
                "std.platform",
                "file_delete_bytes",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.dir_create_w16",
                "std.platform",
                "file_dir_create_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.dir_create_bytes",
                "std.platform",
                "file_dir_create_bytes",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.dir_delete_w16",
                "std.platform",
                "file_dir_delete_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.dir_delete_bytes",
                "std.platform",
                "file_dir_delete_bytes",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.replace_w16",
                "std.platform",
                "file_replace_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.replace_bytes",
                "std.platform",
                "file_replace_bytes",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.canonical_w16",
                "std.platform",
                "file_canonical_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.canonical_bytes",
                "std.platform",
                "file_canonical_bytes",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.dir_open_w16",
                "std.platform",
                "file_dir_open_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.dir_next_w16",
                "std.platform",
                "file_dir_next_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "file.dir_close",
                "std.platform",
                "file_dir_close",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.dir_open_bytes",
                "std.platform",
                "file_dir_open_bytes",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "file.dir_fill_bytes",
                "std.platform",
                "file_dir_fill_bytes",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "env.get_w16",
                "std.platform",
                "env_get_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "env.set_w16",
                "std.platform",
                "env_set_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "env.remove_w16",
                "std.platform",
                "env_remove_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "env.get_bytes",
                "std.platform",
                "env_get_bytes",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "clock.unix_ms",
                "std.platform",
                "clock_unix_ms",
                vec![],
                "int",
                "None",
            ),
            mk(
                "clock.mono_ms",
                "std.platform",
                "clock_mono_ms",
                vec![],
                "int",
                "None",
            ),
            mk(
                "clock.hi",
                "std.platform",
                "clock_hi",
                vec![],
                "int",
                "None",
            ),
            mk(
                "clock.sleep_ms",
                "std.platform",
                "clock_sleep_ms",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "entropy.rand_fill",
                "std.platform",
                "entropy_rand_fill",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.spawn_w16",
                "std.platform",
                "process_spawn_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.spawn_bytes",
                "std.platform",
                "process_spawn_bytes",
                vec![
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.spawn_in_dir_w16",
                "std.platform",
                "process_spawn_in_dir_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.spawn_in_dir_bytes",
                "std.platform",
                "process_spawn_in_dir_bytes",
                vec![
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.pipe_read",
                "std.platform",
                "process_pipe_read",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.spawn_piped_w16",
                "std.platform",
                "process_spawn_piped_w16",
                vec![
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                ],
                "int",
                "None",
            ),
            mk(
                "process.spawn_piped_bytes",
                "std.platform",
                "process_spawn_piped_bytes",
                vec![PortParamSpec { ty: "str", direction: ParamDirection::View }],
                "int",
                "None",
            ),
            mk(
                "process.pipe_write",
                "std.platform",
                "process_pipe_write",
                vec![
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                ],
                "int",
                "None",
            ),
            mk(
                "process.pipe_close",
                "std.platform",
                "process_pipe_close",
                vec![
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                    PortParamSpec { ty: "int", direction: ParamDirection::View },
                ],
                "int",
                "None",
            ),
            mk(
                "process.try_wait",
                "std.platform",
                "process_try_wait",
                vec![PortParamSpec { ty: "int", direction: ParamDirection::View }],
                "int",
                "None",
            ),
            mk(
                "process.kill",
                "std.platform",
                "process_kill",
                vec![PortParamSpec { ty: "int", direction: ParamDirection::View }],
                "int",
                "None",
            ),
            mk(
                "signal.install",
                "std.platform",
                "signal_install",
                vec![PortParamSpec { ty: "int", direction: ParamDirection::View }],
                "int",
                "None",
            ),
            mk(
                "signal.poll",
                "std.platform",
                "signal_poll",
                vec![],
                "int",
                "None",
            ),
            mk(
                "signal.raise_self",
                "std.platform",
                "signal_raise_self",
                vec![PortParamSpec { ty: "int", direction: ParamDirection::View }],
                "int",
                "None",
            ),
            mk(
                "tty.is_tty",
                "std.platform",
                "tty_is_tty",
                vec![PortParamSpec { ty: "int", direction: ParamDirection::View }],
                "int",
                "None",
            ),
            mk(
                "tty.size",
                "std.platform",
                "tty_size",
                vec![PortParamSpec { ty: "int", direction: ParamDirection::View }],
                "int",
                "None",
            ),
            mk(
                "tty.set_raw",
                "std.platform",
                "tty_set_raw",
                vec![PortParamSpec { ty: "int", direction: ParamDirection::View }],
                "int",
                "None",
            ),
            mk(
                "process.wait",
                "std.platform",
                "process_wait",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.release",
                "std.platform",
                "process_release",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "process.exit",
                "std.platform",
                "process_exit",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "process.cmdline_w16",
                "std.platform",
                "process_cmdline_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.run_argv_w16",
                "std.platform",
                "process_run_argv_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.cmdline_fill_bytes",
                "std.platform",
                "process_cmdline_fill_bytes",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.cwd_w16",
                "std.platform",
                "process_cwd_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.cwd_bytes",
                "std.platform",
                "process_cwd_bytes",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.chdir_w16",
                "std.platform",
                "process_chdir_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "process.chdir_bytes",
                "std.platform",
                "process_chdir_bytes",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "mem.alloc",
                "std.platform",
                "mem_alloc",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            // PLAN-1147 T-04: the region length of a mem handle.
            mk(
                "mem.logical_len",
                "std.platform",
                "mem_logical_len",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            // PLAN-1147 T-07: publish a same-directory staging file.
            mk(
                "file.publish_w16",
                "std.platform",
                "file_publish_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            // PLAN-1180 T-03: absolute monotonic deadline I/O + staging register.
            mk(
                "file.read_some_deadline",
                "std.platform",
                "file_read_some_deadline",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View
                    };
                    6
                ],
                "int",
                "None",
            ),
            mk(
                "file.write_some_deadline",
                "std.platform",
                "file_write_some_deadline",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View
                    };
                    6
                ],
                "int",
                "None",
            ),
            mk(
                "net.tcp_read_into_deadline",
                "std.platform",
                "net_tcp_read_into_deadline",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View
                    };
                    6
                ],
                "int",
                "None",
            ),
            mk(
                "net.tcp_write_region_deadline",
                "std.platform",
                "net_tcp_write_region_deadline",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View
                    };
                    6
                ],
                "int",
                "None",
            ),
            mk(
                "file.stage_register_w16",
                "std.platform",
                "file_stage_register_w16",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View
                    };
                    3
                ],
                "int",
                "None",
            ),
            // PLAN-1147 T-06: the transfer budget (ledger state).
            mk(
                "transfer.begin",
                "std.platform",
                "transfer_begin",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "transfer.end",
                "std.platform",
                "transfer_end",
                vec![],
                "int",
                "None",
            ),
            mk(
                "transfer.stat",
                "std.platform",
                "transfer_stat",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            // PLAN-1147 T-05: TCP ports. `host` is a TEXT parameter — the
            // Str-parameter port ABI: it is declared `ty: "str"` with the
            // View direction and reaches the runtime as the lowered text
            // view (bytes / A2xOwnedStr); the handler decodes it strictly.
            mk(
                "net.tcp_connect",
                "std.platform",
                "net_tcp_connect",
                vec![
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "net.tcp_write_some",
                "std.platform",
                "net_tcp_write_some",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "net.tcp_write_region",
                "std.platform",
                "net_tcp_write_region",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "net.tcp_read_into",
                "std.platform",
                "net_tcp_read_into",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "net.tcp_close",
                "std.platform",
                "net_tcp_close",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "net.tcp_listen",
                "std.platform",
                "net_tcp_listen",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "net.tcp_local_port",
                "std.platform",
                "net_tcp_local_port",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "net.tcp_accept",
                "std.platform",
                "net_tcp_accept",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "net.tcp_listener_close",
                "std.platform",
                "net_tcp_listener_close",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "net.poll_ready",
                "std.platform",
                "net_poll_ready",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "net.tls_connect",
                "std.platform",
                "net_tls_connect",
                vec![
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "str",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "net.tls_write_region_deadline",
                "std.platform",
                "net_tls_write_region_deadline",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "net.tls_read_into_deadline",
                "std.platform",
                "net_tls_read_into_deadline",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "net.tls_cancel",
                "std.platform",
                "net_tls_cancel",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "net.tls_close",
                "std.platform",
                "net_tls_close",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            mk(
                "mem.write_u8",
                "std.platform",
                "mem_write_u8",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            mk(
                "mem.free",
                "std.platform",
                "mem_free",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            // PLAN-1147 T-03: byte-buffer state / checked-range port.
            mk(
                "mem.buf_stat",
                "std.platform",
                "mem_buf_stat",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "None",
            ),
            // PLAN-1147 T-03: byte-buffer state / checked-range port.
            mk(
                "mem.buf_set_len",
                "std.platform",
                "mem_buf_set_len",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "ByteCount",
            ),
            // PLAN-1147 T-03: byte-buffer state / checked-range port.
            mk(
                "mem.buf_set_pos",
                "std.platform",
                "mem_buf_set_pos",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "ByteCount",
            ),
            // PLAN-1147 T-03: byte-buffer state / checked-range port.
            mk(
                "mem.buf_epoch",
                "std.platform",
                "mem_buf_epoch",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            // PLAN-1147 T-03: byte-buffer state / checked-range port.
            mk(
                "mem.buf_reset",
                "std.platform",
                "mem_buf_reset",
                vec![PortParamSpec {
                    ty: "int",
                    direction: ParamDirection::View,
                }],
                "int",
                "None",
            ),
            // PLAN-1147 T-03: byte-buffer state / checked-range port.
            mk(
                "mem.view_check",
                "std.platform",
                "mem_view_check",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "ByteCount",
            ),
            // PLAN-1147 T-03: byte-buffer state / checked-range port.
            mk(
                "mem.view_read_u8",
                "std.platform",
                "mem_view_read_u8",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "ByteCount",
            ),
            // PLAN-1147 T-03: byte-buffer state / checked-range port.
            mk(
                "mem.view_write_u8",
                "std.platform",
                "mem_view_write_u8",
                vec![
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                    PortParamSpec {
                        ty: "int",
                        direction: ParamDirection::View,
                    },
                ],
                "int",
                "ByteCount",
            ),
            // PLAN-1255 T-02: remaining 48 ops for 157/157 PLATFORM_SOURCE_OPS parity.
            mk("io.write_some", "std.platform", "io_write_some", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("mem.page_size", "std.platform", "mem_page_size", vec![], "int", "Status"),
            mk("mem.alloc_granularity", "std.platform", "mem_alloc_granularity", vec![], "int", "Status"),
            mk("mem.mapped_len", "std.platform", "mem_mapped_len", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "ByteCount"),
            mk("mem.borrow", "std.platform", "mem_borrow", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("mem.unborrow", "std.platform", "mem_unborrow", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("probe.openat", "std.platform", "probe_openat", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("probe.write_fd", "std.platform", "probe_write_fd", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("probe.close", "std.platform", "probe_close", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("thread.query", "std.platform", "thread_query", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("thread.park_timeout", "std.platform", "thread_park_timeout", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("thread.unpark", "std.platform", "thread_unpark", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("thread.spawn_work", "std.platform", "thread_spawn_work", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("thread.join", "std.platform", "thread_join", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("thread.is_finished", "std.platform", "thread_is_finished", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("thread.release", "std.platform", "thread_release", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("atomic.new", "std.platform", "atomic_new", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("atomic.load", "std.platform", "atomic_load", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("atomic.store", "std.platform", "atomic_store", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("atomic.swap", "std.platform", "atomic_swap", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("atomic.cas", "std.platform", "atomic_cas", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("atomic.fetch_add", "std.platform", "atomic_fetch_add", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("atomic.wait", "std.platform", "atomic_wait", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("atomic.wake", "std.platform", "atomic_wake", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("atomic.release", "std.platform", "atomic_release", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("net.udp_bind", "std.platform", "net_udp_bind", vec![
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("net.udp_send_to", "std.platform", "net_udp_send_to", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("net.udp_recv_from", "std.platform", "net_udp_recv_from", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("net.udp_ctrl", "std.platform", "net_udp_ctrl", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("net.ipc_open", "std.platform", "net_ipc_open", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("net.ipc_accept", "std.platform", "net_ipc_accept", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("net.ipc_io", "std.platform", "net_ipc_io", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("net.dns_resolve", "std.platform", "net_dns_resolve", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("net.sock_opt", "std.platform", "net_sock_opt", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("net.tls_srv_open", "std.platform", "net_tls_srv_open", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("net.tls_srv_io", "std.platform", "net_tls_srv_io", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("file.link_op", "std.platform", "fs_link_op", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("file.attr_op", "std.platform", "fs_attr_op", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("file.lock_op", "std.platform", "fs_lock_op", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("file.mmap_open", "std.platform", "fs_mmap_open", vec![
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("file.mmap_ctrl", "std.platform", "fs_mmap_ctrl", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("file.watch_op", "std.platform", "fs_watch_op", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("sys.info_str", "std.platform", "sys_info_str", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "ByteCount"),
            mk("sys.info_i32", "std.platform", "sys_info_i32", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("dl.open", "std.platform", "dl_open", vec![PortParamSpec { ty: "str", direction: ParamDirection::View }], "int", "Status"),
            mk("dl.sym", "std.platform", "dl_sym", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("dl.call", "std.platform", "dl_call", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("dl.close", "std.platform", "dl_close", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("sqlite.open", "std.platform", "sqlite_open", vec![PortParamSpec { ty: "str", direction: ParamDirection::View }], "int", "Status"),
            mk("sqlite.close", "std.platform", "sqlite_close", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("sqlite.exec", "std.platform", "sqlite_exec", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("sqlite.prepare", "std.platform", "sqlite_prepare", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "str", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("sqlite.bind_int", "std.platform", "sqlite_bind_int", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("sqlite.bind_text", "std.platform", "sqlite_bind_text", vec![
                PortParamSpec { ty: "str", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("sqlite.bind_null", "std.platform", "sqlite_bind_null", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("sqlite.step", "std.platform", "sqlite_step", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("sqlite.column_count", "std.platform", "sqlite_column_count", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("sqlite.column_type", "std.platform", "sqlite_column_type", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("sqlite.column_int", "std.platform", "sqlite_column_int", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("sqlite.column_text_into", "std.platform", "sqlite_column_text_into", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk("sqlite.reset", "std.platform", "sqlite_reset", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("sqlite.finalize", "std.platform", "sqlite_finalize", vec![PortParamSpec { ty: "int", direction: ParamDirection::View }], "int", "Status"),
            mk("sqlite.last_error_into", "std.platform", "sqlite_last_error_into", vec![
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
                PortParamSpec { ty: "int", direction: ParamDirection::View },
            ], "int", "Status"),
            mk(
                "console.say",
                "std.io",
                "say",
                vec![PortParamSpec {
                    ty: "str",
                    direction: ParamDirection::View,
                }],
                "unit",
                "Trap(PortIo)",
            ),
            mk(
                "io.read_line",
                "std.io",
                "read_line",
                vec![],
                "str",
                "Trap(PortIo)",
            ),
            mk(
                "io.read_line_opt",
                "std.io",
                "read_line_opt",
                vec![],
                "Option<str>",
                "Trap(PortIo)",
            ),
            mk(
                "io.open_buffer",
                "std.io",
                "open_buffer",
                vec![PortParamSpec {
                    ty: "str",
                    direction: ParamDirection::View,
                }],
                "Handle<BufferReader>",
                "Trap(Resource)",
            ),
            mk(
                "io.read_line_handle",
                "std.io",
                "read_line_handle",
                vec![PortParamSpec {
                    ty: "Handle<BufferReader>",
                    direction: ParamDirection::Mut,
                }],
                "Option<str>",
                "Trap(ResourceClosed|PortIo)",
            ),
            mk(
                "io.close_handle",
                "std.io",
                "close_handle",
                vec![PortParamSpec {
                    ty: "Handle<BufferReader>",
                    direction: ParamDirection::Move,
                }],
                "unit",
                "Trap(DoubleClose|Resource)",
            ),
        ],
    }
}
