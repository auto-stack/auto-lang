//! PLAN-1172 (AC-HOST B layer): the host service call in the stateful
//! lane, and the suspension it can raise.
//!
//! A `PlatformCall`/`HttpCall` on a catalog service becomes "look the table
//! up in the root's host region, fill a [`HostFrame`] on the stack, call".
//! A pending answer (or a callee that came back suspended) marks the
//! attempt in the root and leaves through the function's suspend exit —
//! the status-failure block with word `1`, or a zero return when the frame
//! has no status channel. The entry wrapper rolls back and answers
//! [`SUSPENDED`](crate::acmod_host::SUSPENDED).

use super::*;
use crate::acmod_host::{self as host, Shape};
use crate::acmod_state::{HOST_FLAGS_OFF, HOST_FLAG_SUSPEND, HOST_SEQ_OFF, HOST_TABLE_OFF};
use ace_core::source::age_resources::{gfx_by_symbol, AgeGfxResult, AGE_PORT_FIELDS};
use ace_core::source::resolve::VT;

const KIND_TEXT: u64 = 1;
const KIND_I64: u64 = 2;
const KIND_F64: u64 = 3;
const KIND_BOOL: u64 = 4;

/// Offsets inside a `HostFrame` (`repr(C)`).
const F_ARGC: i32 = 0;
const F_ARGS: i32 = 8;
const F_OUT: i32 = 8 + 4 * 24;
const A_KIND: i32 = 0;
const A_A: i32 = 8;
const A_B: i32 = 16;
/// Offsets inside a `HostTable` (`repr(C)`).
const T_COUNT: i32 = 4;
const T_CTX: i32 = 8;
const T_CALL: i32 = 16;

impl<'a, 'b> FnLowerer<'a, 'b> {
    /// The root's host region: only a module with a host table has one.
    fn host_at(&mut self) -> Result<Value, String> {
        let state = self
            .state
            .ok_or_else(|| "host service call without a state root".to_string())?;
        // The region's offset comes from the root build (the MODULE's
        // layout), never from this unit's.
        let offset = crate::acmod_host::host_offset()
            .ok_or_else(|| "ac.host.no-table: the module declares no host service".to_string())?;
        Ok(self.fb.ins().iadd_imm(state, i64::from(offset)))
    }

    /// Leave through the suspend exit: the attempt is marked in the root
    /// first, then the function exits exactly as a failure does.
    fn go_suspend(&mut self) -> Result<(), String> {
        let flags = MemFlags::new();
        let host = self.host_at()?;
        let at = self.fb.ins().iadd_imm(host, i64::from(HOST_FLAGS_OFF));
        let word = self.fb.ins().load(types::I32, flags, at, 0);
        let marked = self.fb.ins().bor_imm(word, i64::from(HOST_FLAG_SUSPEND));
        self.fb.ins().store(flags, marked, at, 0);
        if self.status_channel {
            let fail = self.ensure_status_fail_block();
            let one = self.fb.ins().iconst(types::I32, i64::from(host::SUSPENDED));
            self.fb.ins().jump(fail, &[one.into()]);
        } else {
            let exit = *self
                .suspend_exit
                .get_or_insert_with(|| self.fb.create_block());
            self.fb.ins().jump(exit, &[]);
        }
        // The continuation is unreachable; the builder still needs a block.
        let dead = self.fb.create_block();
        self.fb.seal_block(dead);
        self.fb.switch_to_block(dead);
        Ok(())
    }

    /// After a call to a suspend-capable callee: did it suspend?
    pub(super) fn emit_suspend_check(&mut self) -> Result<(), String> {
        if self.mode != LowerMode::Stateful || self.state.is_none() {
            return Ok(());
        }
        let Some(offset) = crate::acmod_host::host_offset() else {
            return Ok(());
        };
        let flags = MemFlags::new();
        let at = self.fb.ins().iadd_imm(
            self.state.unwrap(),
            i64::from(offset) + i64::from(HOST_FLAGS_OFF),
        );
        let word = self.fb.ins().load(types::I32, flags, at, 0);
        let bit = self.fb.ins().band_imm(word, i64::from(HOST_FLAG_SUSPEND));
        let suspended = self.fb.ins().icmp_imm(IntCC::NotEqual, bit, 0);
        let continue_on = self.fb.create_block();
        let gone = self.fb.create_block();
        self.fb.ins().brif(suspended, gone, &[], continue_on, &[]);
        self.fb.seal_block(gone);
        self.fb.seal_block(continue_on);
        self.fb.switch_to_block(gone);
        self.go_suspend()?;
        self.fb.switch_to_block(continue_on);
        Ok(())
    }

    /// The suspend exit of a frame without a status channel: the same exit
    /// sweep as the failure block, then zero values.
    pub(super) fn finalize_suspend_exit(&mut self, f: &MirFunction) -> Result<(), String> {
        let Some(block) = self.suspend_exit.take() else {
            return Ok(());
        };
        self.fb.switch_to_block(block);
        self.fb.seal_block(block);
        self.emit_exit_sweep(None)
            .map_err(|e| format!("{}: suspend sweep: {e}", f.name))?;
        let widths: Vec<types::Type> = self
            .fb
            .func
            .signature
            .returns
            .iter()
            .map(|r| r.value_type)
            .collect();
        let rets: Vec<Value> = widths
            .into_iter()
            .map(|ty| match ty {
                types::F32 => self.fb.ins().f32const(0.0),
                types::F64 => self.fb.ins().f64const(0.0),
                other => self.fb.ins().iconst(other, 0),
            })
            .collect();
        self.fb.ins().return_(&rets);
        Ok(())
    }

    /// One host service call through the bound table.
    pub(super) fn emit_host_call(
        &mut self,
        service: u32,
        sig: u32,
        args: &[u32],
        dst: u32,
    ) -> Result<(), String> {
        let spec = &host::SERVICES[service as usize];
        let shape = spec.shape;
        let editor = service >= host::EDITOR_SERVICE_START;
        let state = self
            .state
            .ok_or_else(|| "host service call without a state root".to_string())?;
        let host_offset = crate::acmod_host::host_offset()
            .ok_or_else(|| "ac.host.no-table: the module declares no host service".to_string())?;
        let (max_args, frame_bytes) = match shape {
            Shape::Graphics => (host::GRAPHICS_MAX_ARGS, host::GRAPHICS_FRAME_BYTES),
            Shape::Image2DIdentity => (4, host::IMAGE2D_FRAME_BYTES),
            Shape::EditorAnchor | Shape::EditorWideText => {
                (host::EDITOR_MAX_ARGS, host::EDITOR_FRAME_BYTES)
            }
            _ => (4, host::FRAME_BYTES),
        };
        if args.len() > max_args {
            return Err(format!(
                "ac.host.frame: `{}` takes at most {max_args} arguments",
                spec.symbol
            ));
        }
        let flags = MemFlags::new();
        let host_region = self.fb.ins().iadd_imm(state, i64::from(host_offset));

        // The bound table, or the named unbound failure.
        let table = self
            .fb
            .ins()
            .load(types::I64, flags, host_region, HOST_TABLE_OFF);
        let unbound = self.fb.ins().icmp_imm(IntCC::Equal, table, 0);
        let fail = self.ensure_status_fail_block();
        let bound_block = self.fb.create_block();
        let unbound_word = self
            .fb
            .ins()
            .iconst(types::I32, i64::from(host::ST_UNBOUND));
        self.fb
            .ins()
            .brif(unbound, fail, &[unbound_word.into()], bound_block, &[]);
        self.fb.seal_block(bound_block);
        self.fb.switch_to_block(bound_block);

        // The service id must be inside the bound catalog.
        let count = self.fb.ins().load(types::I32, flags, table, T_COUNT as i32);
        let outside =
            self.fb
                .ins()
                .icmp_imm(IntCC::UnsignedLessThanOrEqual, count, i64::from(service));
        let in_range = self.fb.create_block();
        let unsupported = self
            .fb
            .ins()
            .iconst(types::I32, i64::from(host::ST_UNSUPPORTED));
        self.fb
            .ins()
            .brif(outside, fail, &[unsupported.into()], in_range, &[]);
        self.fb.seal_block(in_range);
        self.fb.switch_to_block(in_range);

        // The frame: zeroed, then the arguments by their MIR type.
        let frame_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
            frame_bytes,
            3,
        ));
        let frame = self.fb.ins().stack_addr(types::I64, frame_slot, 0);
        let zero64 = self.fb.ins().iconst(types::I64, 0);
        for word in 0..(frame_bytes / 8) {
            self.fb.ins().store(flags, zero64, frame, (word * 8) as i32);
        }
        let sig = self
            .unit
            .sig_of(sig)
            .ok_or_else(|| format!("host service `{}` signature missing", spec.symbol))?;
        let result_type = sig.result;
        // The catalog's shape and the call's MIR signature must agree.
        let wants_text = matches!(
            shape,
            Shape::TextText | Shape::Text2Text | Shape::TextIntText | Shape::TextJson
                | Shape::EditorText | Shape::EditorWideText
        );
        let is_text = matches!(
            self.mir_type(sig.result)?,
            MirType::Str | MirType::StrView | MirType::Dyn
        );
        if wants_text != is_text {
            return Err(format!(
                "ac.host.shape: `{}` is {} in the catalog but its result slot is {:?}",
                spec.symbol,
                if wants_text { "text" } else { "scalar" },
                self.mir_type(sig.result)?
            ));
        }
        if sig.params.len() != args.len() {
            return Err(format!(
                "ac.host.frame: `{}` takes {} arguments, the call has {}",
                spec.symbol,
                sig.params.len(),
                args.len()
            ));
        }
        if editor {
            let op = ace_core::source::widget_host_ops::by_symbol(spec.symbol)
                .ok_or_else(|| format!("ac.host.shape: missing editor signature for {}", spec.symbol))?;
            let fits = |vt: VT, ty: &MirType| matches!(
                (vt, ty),
                (VT::Str, MirType::Str | MirType::StrView)
                    | (VT::StrOwned, MirType::Str)
                    | (VT::Dyn, MirType::Dyn)
                    | (VT::I32, MirType::I32)
                    | (VT::I64, MirType::I64)
                    | (VT::F32, MirType::F32)
                    | (VT::Bool, MirType::Bool)
            );
            if op.params.len() != sig.params.len() || !fits(op.result, self.mir_type(result_type)?) {
                return Err(format!("ac.host.shape: invalid editor signature for {}", spec.symbol));
            }
            for (&vt, &ty) in op.params.iter().zip(&sig.params) {
                if !fits(vt, self.mir_type(ty)?) {
                    return Err(format!("ac.host.shape: invalid editor argument for {}", spec.symbol));
                }
            }
        }
        let argc = self.fb.ins().iconst(types::I32, args.len() as i64);
        self.fb.ins().store(flags, argc, frame, F_ARGC);
        for (index, (arg, pty)) in args.iter().zip(sig.params.iter()).enumerate() {
            let offset = if matches!(shape, Shape::EditorAnchor | Shape::EditorWideText) && index >= 4 {
                host::FRAME_BYTES + (index as u32 - 4) * host::ARG_BYTES
            } else {
                F_ARGS as u32 + index as u32 * host::ARG_BYTES
            };
            let at = self.fb.ins().iadd_imm(frame, i64::from(offset));
            let mir = self.mir_type(*pty)?.clone();
            let (kind, a, b): (u64, Value, Option<Value>) = match mir {
                MirType::Str | MirType::StrView => {
                    (KIND_TEXT, self.use_ptr(*arg)?, Some(self.use_len(*arg)?))
                }
                MirType::Bool if editor => {
                    let v = self.fb.use_var(self.v_scalar(*arg)?);
                    (KIND_BOOL, self.fb.ins().uextend(types::I64, v), None)
                }
                MirType::I32 | MirType::Bool | MirType::Char => {
                    let v = self.fb.use_var(self.v_scalar(*arg)?);
                    (KIND_I64, self.fb.ins().uextend(types::I64, v), None)
                }
                MirType::I64 | MirType::U64 => {
                    (KIND_I64, self.fb.use_var(self.v_wide(*arg)?), None)
                }
                MirType::F64 => (KIND_F64, self.fb.use_var(self.v_wide(*arg)?), None),
                MirType::F32 if shape == Shape::Graphics || editor => {
                    let value = self.v_num(*arg)?;
                    (
                        u64::from(host::GRAPHICS_F32),
                        self.fb.ins().uextend(types::I64, value),
                        None,
                    )
                }
                other => {
                    return Err(format!(
                        "ac.host.frame: argument type {other:?} of `{}` is outside the frame",
                        spec.symbol
                    ))
                }
            };
            let kind = self.fb.ins().iconst(types::I64, kind as i64);
            self.fb.ins().store(flags, kind, at, A_KIND);
            self.fb.ins().store(flags, a, at, A_A);
            if let Some(b) = b {
                self.fb.ins().store(flags, b, at, A_B);
            }
        }

        // Every call takes the next sequence number of this attempt.
        let seq_at = self.fb.ins().iadd_imm(host_region, i64::from(HOST_SEQ_OFF));
        let seq = self.fb.ins().load(types::I32, flags, seq_at, 0);
        let next = self.fb.ins().iadd_imm(seq, 1);
        self.fb.ins().store(flags, next, seq_at, 0);

        // call(ctx, service, seq, frame)
        let signature = Signature {
            call_conv: self.conv,
            params: vec![
                AbiParam::new(types::I64),
                AbiParam::new(types::I32),
                AbiParam::new(types::I32),
                AbiParam::new(types::I64),
            ],
            returns: vec![AbiParam::new(types::I32)],
        };
        let sig_ref = self.fb.func.import_signature(signature);
        let ctx = self.fb.ins().load(types::I64, flags, table, T_CTX);
        let call = self.fb.ins().load(types::I64, flags, table, T_CALL);
        let service = self.fb.ins().iconst(types::I32, i64::from(service));
        // The call carries the number it took, not the previous one.
        let inst = self
            .fb
            .ins()
            .call_indirect(sig_ref, call, &[ctx, service, next, frame]);
        let status = self.fb.inst_results(inst)[0];

        // `1` is pending: the attempt suspends here.
        if spec.suspend {
            let pending =
                self.fb
                    .ins()
                    .icmp_imm(IntCC::Equal, status, i64::from(host::HOST_PENDING));
            let answered = self.fb.create_block();
            let gone = self.fb.create_block();
            self.fb.ins().brif(pending, gone, &[], answered, &[]);
            self.fb.seal_block(gone);
            self.fb.seal_block(answered);
            self.fb.switch_to_block(gone);
            self.go_suspend()?;
            self.fb.switch_to_block(answered);
        }
        // A negative answer is the call's named failure.
        let fail = self.ensure_status_fail_block();
        let ok = self.fb.create_block();
        let failed = self.fb.ins().icmp_imm(IntCC::SignedLessThan, status, 0);
        self.fb.ins().brif(failed, fail, &[status.into()], ok, &[]);
        self.fb.seal_block(ok);
        self.fb.switch_to_block(ok);

        // Adopt the result by the service's shape.
        if shape == Shape::Graphics {
            return self.emit_graphics_result(spec.symbol, dst, result_type, status, frame);
        }
        let out = self.fb.ins().iadd_imm(frame, i64::from(F_OUT));
        let a = self.fb.ins().load(types::I64, flags, out, A_A);
        if editor {
            // Editor services are synchronous. Check the tag and full-width
            // words before adopting text or narrowing a boolean result.
            let kind = self.fb.ins().load(types::I32, flags, out, A_KIND);
            let b = self.fb.ins().load(types::I64, flags, out, A_B);
            let tag = if wants_text {
                KIND_TEXT
            } else if matches!(shape, Shape::EditorInt | Shape::EditorI64) {
                KIND_I64
            } else {
                KIND_BOOL
            };
            let bad_kind = self.fb.ins().icmp_imm(IntCC::NotEqual, kind, tag as i64);
            let bad_status = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
            let bad_word = if wants_text {
                let big = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, b, i64::from(i32::MAX));
                let null = self.fb.ins().icmp_imm(IntCC::Equal, a, 0);
                let nonempty = self.fb.ins().icmp_imm(IntCC::NotEqual, b, 0);
                let missing = self.fb.ins().band(null, nonempty);
                self.fb.ins().bor(big, missing)
            } else if shape == Shape::EditorI64 {
                self.fb.ins().icmp_imm(IntCC::NotEqual, b, 0)
            } else if shape == Shape::EditorInt {
                // Accept either zero- or sign-extension of a single i32.
                let large = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, a, u32::MAX as i64);
                let not_signed = self.fb.ins().icmp_imm(IntCC::UnsignedLessThan, a, i32::MIN as i64);
                let invalid = self.fb.ins().band(large, not_signed);
                let extra = self.fb.ins().icmp_imm(IntCC::NotEqual, b, 0);
                self.fb.ins().bor(invalid, extra)
            } else {
                let range = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, a, 1);
                let extra = self.fb.ins().icmp_imm(IntCC::NotEqual, b, 0);
                self.fb.ins().bor(range, extra)
            };
            let bad = self.fb.ins().bor(bad_kind, bad_status);
            let invalid = self.fb.ins().bor(bad, bad_word);
            let fail = self.ensure_status_fail_block();
            let valid = self.fb.create_block();
            let reason = self.fb.ins().iconst(types::I32, i64::from(host::ST_FRAME));
            self.fb.ins().brif(invalid, fail, &[reason.into()], valid, &[]);
            self.fb.seal_block(valid);
            self.fb.switch_to_block(valid);
        }
        match shape {
            Shape::TextText | Shape::Text2Text | Shape::TextIntText
            | Shape::EditorText | Shape::EditorWideText => {
                let len = self.fb.ins().load(types::I32, flags, out, A_B);
                let (ptr, len) =
                    self.abic_call("ac_rt_own_from_lit", &[types::I64, types::I32], &[a, len])?;
                self.negative_guard(len)?;
                self.replace_owned_text(dst, ptr, len)?;
            }
            Shape::TextJson => {
                let len = self.fb.ins().load(types::I32, flags, out, A_B);
                let (words, _, _) = self.json_statics()?;
                let out_addr = self.agg_addr(dst)?;
                let r = self.coll_i32_call(
                    "mn_json_parse",
                    &[types::I64, types::I32, types::I64, types::I64],
                    &[a, len, out_addr, words],
                )?;
                self.negative_guard_reason(r, 32)?;
            }
            Shape::EditorI64 => self.def_wide(dst, a)?,
            Shape::TextInt | Shape::EditorInt => {
                let v = self.fb.ins().ireduce(types::I32, a);
                self.def_scalar(dst, v)?;
            }
            Shape::TextBool | Shape::Text2Bool | Shape::TextIntBool
            | Shape::EditorBool | Shape::EditorAnchor => {
                let bit = self.fb.ins().band_imm(a, 1);
                let v = self.fb.ins().ireduce(types::I32, bit);
                self.def_scalar(dst, v)?;
            }
            Shape::Text2Unit | Shape::IntUnit => {
                let zero = self.fb.ins().iconst(types::I32, 0);
                self.def_scalar(dst, zero)?;
            }
            Shape::AssetIdentity { port } => {
                self.emit_asset_identity(dst, result_type, port, status, out, a)?;
            }
            Shape::Image2DIdentity => {
                self.emit_image2d_identity(dst, result_type, status, frame, out, a)?;
            }
            Shape::Graphics => unreachable!("graphics frames are handled above"),
        }
        Ok(())
    }

    fn emit_graphics_result(
        &mut self,
        symbol: &str,
        dst: u32,
        result_type: u32,
        status: Value,
        frame: Value,
    ) -> Result<(), String> {
        let spec =
            gfx_by_symbol(symbol).ok_or_else(|| format!("missing graphics signature {symbol}"))?;
        let result_type_info = self.mir_type(result_type)?.clone();
        let flags = MemFlags::new();
        let fields = match spec.result {
            AgeGfxResult::Port(port) => {
                let MirType::Record(record) = &result_type_info else {
                    return Err(format!("ac.host.shape: {symbol} must return {port}"));
                };
                let expected = AGE_PORT_FIELDS
                    .iter()
                    .find(|(name, _)| *name == port)
                    .map(|(_, fields)| *fields)
                    .ok_or_else(|| format!("unknown graphics port {port}"))?;
                if record.name != format!("t_rec_{port}") || record.fields.len() != expected.len() {
                    return Err(format!("ac.host.shape: invalid graphics record {port}"));
                }
                for (field, (name, ty)) in record.fields.iter().zip(expected) {
                    if field.name != *name
                        || !matches!(
                            (self.mir_type(field.ty)?, *ty),
                            (MirType::I32, "i32") | (MirType::Bool, "bool") | (MirType::F32, "f32")
                        )
                    {
                        return Err(format!(
                            "ac.host.shape: invalid graphics field {port}.{name}"
                        ));
                    }
                }
                let layout =
                    layout::record_layout(self.unit, result_type, record, &mut self.layouts)
                        .map_err(|error| format!("graphics record layout: {error:?}"))?;
                Some(layout.field_off)
            }
            AgeGfxResult::Scalar(ty) => {
                if !matches!(
                    (result_type_info, ty),
                    (MirType::I32, VT::I32) | (MirType::Bool, VT::Bool) | (MirType::F32, VT::F32)
                ) {
                    return Err(format!(
                        "ac.host.shape: invalid graphics scalar result for {symbol}"
                    ));
                }
                None
            }
        };
        let expected = fields.as_ref().map_or(1, |fields| fields.len()) as i64;
        let count = self.fb.ins().load(types::I32, flags, frame, 4);
        let bad_count = self.fb.ins().icmp_imm(IntCC::NotEqual, count, expected);
        let bad_status = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
        let invalid = self.fb.ins().bor(bad_count, bad_status);
        let fail = self.ensure_status_fail_block();
        let valid = self.fb.create_block();
        let reason = self.fb.ins().iconst(types::I32, i64::from(host::ST_FRAME));
        self.fb
            .ins()
            .brif(invalid, fail, &[reason.into()], valid, &[]);
        self.fb.seal_block(valid);
        self.fb.switch_to_block(valid);
        if let Some(fields) = fields {
            let address = self.agg_addr(dst)?;
            for (index, field) in fields.into_iter().enumerate() {
                let value = self.fb.ins().load(
                    types::I32,
                    flags,
                    frame,
                    host::GRAPHICS_RESULT_OFFSET + (4 * index) as i32,
                );
                self.fb.ins().store(flags, value, address, field as i32);
            }
        } else {
            let value = self
                .fb
                .ins()
                .load(types::I32, flags, frame, host::GRAPHICS_RESULT_OFFSET);
            if matches!(spec.result, AgeGfxResult::Scalar(VT::F32)) {
                self.def_num(dst, value)?;
            } else {
                self.def_scalar(dst, value)?;
            }
        }
        Ok(())
    }

    fn emit_asset_identity(
        &mut self,
        dst: u32,
        result_type: u32,
        port: &str,
        status: Value,
        out: Value,
        digest: Value,
    ) -> Result<(), String> {
        let MirType::Record(record) = self.mir_type(result_type)?.clone() else {
            return Err(format!(
                "ac.host.shape: {port} must return a nominal record"
            ));
        };
        let [sha, byte_length] = record.fields.as_slice() else {
            return Err(format!(
                "ac.host.shape: {port} must return exactly two fields"
            ));
        };
        if record.name != format!("t_rec_{port}")
            || sha.name != "sha256"
            || byte_length.name != "byte_length"
            || !matches!(self.mir_type(sha.ty)?, MirType::Str)
            || !matches!(self.mir_type(byte_length.ty)?, MirType::I32)
        {
            return Err(format!("ac.host.shape: invalid {port} result {record:?}"));
        }
        let flags = MemFlags::new();
        let kind = self.fb.ins().load(types::I32, flags, out, A_KIND);
        let length = self.fb.ins().load(types::I64, flags, out, A_B);
        let bad_kind = self.fb.ins().icmp_imm(
            IntCC::NotEqual,
            kind,
            i64::from(host::ASSET_IDENTITY_RESULT),
        );
        let null_digest = self.fb.ins().icmp_imm(IntCC::Equal, digest, 0);
        let bad_length =
            self.fb
                .ins()
                .icmp_imm(IntCC::UnsignedGreaterThan, length, i64::from(i32::MAX));
        let bad_status = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
        let invalid = self.fb.ins().bor(bad_kind, null_digest);
        let invalid = self.fb.ins().bor(invalid, bad_length);
        let invalid = self.fb.ins().bor(invalid, bad_status);
        let fail = self.ensure_status_fail_block();
        let valid = self.fb.create_block();
        let reason = self.fb.ins().iconst(types::I32, i64::from(host::ST_FRAME));
        self.fb
            .ins()
            .brif(invalid, fail, &[reason.into()], valid, &[]);
        self.fb.seal_block(valid);
        self.fb.switch_to_block(valid);

        let digest_len = self
            .fb
            .ins()
            .iconst(types::I32, i64::from(host::ASSET_DIGEST_BYTES));
        let (owned_digest, owned_len) = self.abic_call(
            "ac_rt_own_from_lit",
            &[types::I64, types::I32],
            &[digest, digest_len],
        )?;
        self.negative_guard(owned_len)?;
        let layout = layout::record_layout(self.unit, result_type, &record, &mut self.layouts)
            .map_err(|error| format!("asset identity layout: {error:?}"))?;
        let address = self.agg_addr(dst)?;
        let len32 = self.fb.ins().ireduce(types::I32, length);
        let hash_off = layout.field_off[0] as i32;
        self.fb.ins().store(flags, owned_digest, address, hash_off);
        self.fb.ins().store(flags, owned_len, address, hash_off + 8);
        self.fb
            .ins()
            .store(flags, len32, address, layout.field_off[1] as i32);
        Ok(())
    }

    fn emit_image2d_identity(
        &mut self,
        dst: u32,
        result_type: u32,
        status: Value,
        frame: Value,
        out: Value,
        digest: Value,
    ) -> Result<(), String> {
        let MirType::Record(record) = self.mir_type(result_type)?.clone() else {
            return Err("ac.host.shape: Image2D must return a nominal record".into());
        };
        let expected = AGE_PORT_FIELDS
            .iter()
            .find_map(|(name, fields)| (*name == "Image2D").then_some(*fields))
            .ok_or_else(|| "unknown Image2D port".to_string())?;
        if record.name != "t_rec_Image2D" || record.fields.len() != expected.len() {
            return Err(format!("ac.host.shape: invalid Image2D result {record:?}"));
        }
        for (field, (name, ty)) in record.fields.iter().zip(expected) {
            if field.name != *name
                || !matches!(
                    (self.mir_type(field.ty)?, *ty),
                    (MirType::Str, "Str") | (MirType::I32, "i32")
                )
            {
                return Err(format!(
                    "ac.host.shape: invalid Image2D field Image2D.{name}"
                ));
            }
        }
        let flags = MemFlags::new();
        let kind = self.fb.ins().load(types::I32, flags, out, A_KIND);
        let length = self.fb.ins().load(types::I64, flags, out, A_B);
        let width = self
            .fb
            .ins()
            .load(types::I32, flags, frame, host::IMAGE2D_WIDTH_OFFSET);
        let height = self
            .fb
            .ins()
            .load(types::I32, flags, frame, host::IMAGE2D_HEIGHT_OFFSET);
        let bad_kind = self.fb.ins().icmp_imm(
            IntCC::NotEqual,
            kind,
            i64::from(host::IMAGE2D_IDENTITY_RESULT),
        );
        let null_digest = self.fb.ins().icmp_imm(IntCC::Equal, digest, 0);
        let zero_length = self.fb.ins().icmp_imm(IntCC::Equal, length, 0);
        let over_length =
            self.fb
                .ins()
                .icmp_imm(IntCC::UnsignedGreaterThan, length, i64::from(i32::MAX));
        // Signed `<= 0` rejects both zero and values above `i32::MAX`.
        let bad_width = self
            .fb
            .ins()
            .icmp_imm(IntCC::SignedLessThanOrEqual, width, 0);
        let bad_height = self
            .fb
            .ins()
            .icmp_imm(IntCC::SignedLessThanOrEqual, height, 0);
        let bad_status = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
        let invalid = self.fb.ins().bor(bad_kind, null_digest);
        let invalid = self.fb.ins().bor(invalid, zero_length);
        let invalid = self.fb.ins().bor(invalid, over_length);
        let invalid = self.fb.ins().bor(invalid, bad_width);
        let invalid = self.fb.ins().bor(invalid, bad_height);
        let invalid = self.fb.ins().bor(invalid, bad_status);
        let fail = self.ensure_status_fail_block();
        let valid = self.fb.create_block();
        let reason = self.fb.ins().iconst(types::I32, i64::from(host::ST_FRAME));
        self.fb
            .ins()
            .brif(invalid, fail, &[reason.into()], valid, &[]);
        self.fb.seal_block(valid);
        self.fb.switch_to_block(valid);

        let digest_len = self
            .fb
            .ins()
            .iconst(types::I32, i64::from(host::ASSET_DIGEST_BYTES));
        let (owned_digest, owned_len) = self.abic_call(
            "ac_rt_own_from_lit",
            &[types::I64, types::I32],
            &[digest, digest_len],
        )?;
        self.negative_guard(owned_len)?;
        let layout = layout::record_layout(self.unit, result_type, &record, &mut self.layouts)
            .map_err(|error| format!("Image2D identity layout: {error:?}"))?;
        let address = self.agg_addr(dst)?;
        let len32 = self.fb.ins().ireduce(types::I32, length);
        let hash_off = layout.field_off[0] as i32;
        self.fb.ins().store(flags, owned_digest, address, hash_off);
        self.fb.ins().store(flags, owned_len, address, hash_off + 8);
        self.fb
            .ins()
            .store(flags, len32, address, layout.field_off[1] as i32);
        self.fb
            .ins()
            .store(flags, width, address, layout.field_off[2] as i32);
        self.fb
            .ins()
            .store(flags, height, address, layout.field_off[3] as i32);
        Ok(())
    }
}
