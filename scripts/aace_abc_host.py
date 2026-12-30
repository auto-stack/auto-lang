"""Embed an AA2R emission of the Auto AAV core and self-contained ABC modules.

Place the fragment inside a module containing
    fn host_call(module: usize, entry: i32, args: &[i32]) -> Option<i32>
Only a Some result intercepts an ordinary integer call. All other calls keep
AAV's frame, argument, control flow and return handling.
"""
import hashlib
import json
from pathlib import Path


_CORE = ("aa2r_rt", "std_bytes", "std_conv", "num", "value", "abc_decode", "exec")
_PER_ENTRY = (
    "frames", "f_slots", "f_wbs", "g_vals", "inner_out", "h_stats", "h_strs",
    "h_str_bytes", "h_views", "h_recs", "h_rec_fields", "h_lists", "h_list_elems",
    "h_vars", "h_places", "h_clos", "h_clos_fields", "h_objs", "h_obj_entries", "h_dyns",
)
# Each of these output lists is read only within one instruction, before the
# next iteration of the AAV loop. Keep one distinct buffer per output site.
_PER_INSTRUCTION = ("bout", "cout", "aa2r_l172_avals", "aa2r_l107_co")


def _once(source: str, needle: str, replacement: str) -> str:
    if source.count(needle) != 1:
        raise ValueError(f"unrecognized AA2R AAV binding site {needle!r}")
    return source.replace(needle, replacement)


def _bind_slots(source: str) -> str:
    # Preserve the generated paths for ownership, writebacks and closures.
    # An integer-only call may have many empty temporaries. Zero the new
    # portion of the slot stack at once and discard it in bulk on return.
    init = "slot_base = Some(crate::aa2r_rt::checked_div_i32(crate::aa2r_rt::list_len(&(f_slots.clone())), 3i32)?);"
    source = _once(source, init, init + """
    if n_slots >= 0 {
        let count = crate::aa2r_rt::checked_mul_i32(n_slots, 3)?;
        let mut data = f_slots.borrow_mut();
        let len = data.len();
        data.resize(len + count as usize, 0);
        drop(data);
        let base = slot_base.unwrap();
        frames.borrow_mut().extend([func_idx, entry_blk, 0, base, n_slots, ret_dst, closure_env, wb_off]);
        return Ok(base);
    }""")
    before_wb = "__agg_sc_0 = Some(apply_wb.clone());"
    source = _once(source, before_wb, """
    if clos_env.unwrap() < 0 && wb_off.unwrap() < 0 && slot_base.unwrap() >= 0 && n_slots.unwrap() >= 0 {
        let mut data = f_slots.borrow_mut();
        let lo = slot_base.unwrap() as usize * 3;
        if lo + n_slots.unwrap() as usize * 3 == data.len() &&
           data[lo..].chunks_exact(3).all(|slot| super::abc_plain(slot[0])) {
            data.truncate(lo);
            frames.borrow_mut().truncate(fbase.unwrap() as usize);
            return Ok(0);
        }
    }
    """ + before_wb)
    # val_release is a no-op for plain values. Use a single mutable borrow
    # only after checking the destination and its old tag.
    old = "old_tag = Some(crate::aa2r_rt::list_get(&(f_slots.clone()), idx."
    return _once(source, old, """
    {
        let mut data = f_slots.borrow_mut();
        if let Some(dest) = data.get_mut(idx.unwrap() as usize..).and_then(|s| s.get_mut(..3)) {
            if super::abc_plain(dest[0]) {
                dest.copy_from_slice(&[tag, p0, p1]);
                return Ok(0);
            }
        }
    }
    """ + old)


def _bind_calls(source: str) -> str:
    # Thread the module identity through the actual AAV invocation. No mutable
    # global "current module" and no cache borrow can survive a reentrant call.
    for name, args in (
        ("exec_module_mode", "usize::MAX, &super::AbcFrame::default(), "),
        ("exec_core_with_state", "abc_module, abc_frame, "),
    ):
        params = "abc_module: usize, abc_frame: &super::AbcFrame, "
        decl = f"pub fn {name}("
        call = f"crate::exec::{name}("
        source = _once(source, decl, decl + params)
        source = _once(source, call, call + args)
    source = _once(source, "init_args = Some(crate::aa2r_rt::list_new::<i32>());",
                   "init_args = Some(abc_frame.args.clone());")
    for i, var in enumerate(_PER_ENTRY + _PER_INSTRUCTION):
        expr = f"abc_frame.buffers[{i}].clone()" if var in _PER_ENTRY else f"abc_frame.reset({i})"
        source = _once(source, f" {var} = Some(crate::aa2r_rt::list_new::<i32>());",
                       f" {var} = Some({expr});")
    # Only replace formatting for an integer returned from the outer frame.
    # AAV still releases the value and runs all cleanup and trap handling.
    output = "ret_str = Some({ let __a0 = aa2r_l239_rt."
    source = _once(source, output, """if abc_module != usize::MAX
                            && aa2r_l239_rt == Some(crate::value::v_i32()?) {
                            abc_frame.integer.set(aa2r_l240_rp0);
                        } else { """ + output)
    tail = "crate::value::format_value(__a0, __a1, __a2, __a3, __a4, __a5, __a6, __a7)? });"
    source = _once(source, tail, tail + " }")
    # Insert after AAV rejects a nonzero closure layout and before it pushes
    # the callee frame. Returning None falls through to the unmodified body.
    branch = ("if (op.as_ref().ok_or(crate::aa2r_rt::Aa2rTrap::VariantBranch)?.clone()"
              " == crate::abc_decode::op_call()?) {")
    if source.count(branch) != 1:
        raise ValueError("missing or ambiguous AAV op_call dispatch")
    prefix, tail = source.split(branch)
    gate = "if (crate::aa2r_rt::checked_div_i32(crate::aa2r_rt::list_len(&(frames."
    if gate not in tail[:1600] or "trap_unsupported" not in tail[:tail.index(gate)]:
        raise ValueError("unexpected AAV op_call frame guard")
    return prefix + branch + tail.replace(gate, _HOST_CALL + gate, 1)


_HOST_CALL = r"""
if let Some(result) = super::abc_dispatch(
    abc_module, b.unwrap(), d.unwrap(), e.unwrap(), sbase.unwrap(),
    &aux, f_slots.as_ref().unwrap(),
)? {
    crate::value::slot_set(
        f_slots.as_ref().unwrap().clone(), sbase.unwrap(), a.unwrap(),
        crate::value::v_i32()?, result, 0, h_stats.clone(), h_strs.clone(),
        h_views.clone(), h_recs.clone(), h_rec_fields.clone(), h_lists.clone(),
        h_list_elems.clone(), h_vars.clone(), h_clos.clone(), h_clos_fields.clone(),
        h_objs.clone(), h_obj_entries.clone(), h_dyns.clone(),
    )?;
} else """


_RUNTIME = r"""
type AbcList = aa2r_rt::Aa2rList<i32>;
type AbcImage = [AbcList; 9];
#[inline]
fn abc_plain(tag: i32) -> bool {
    tag == value::v_uninit().unwrap() || tag == value::v_i32().unwrap() || tag == value::v_bool().unwrap()
}
struct AbcModule {
    image: AbcImage,
    integer_arities: Vec<Option<i32>>,
}

// Each live invocation owns separate slot, writeback and scratch vectors.
#[derive(Default)]
struct AbcFrame {
    args: AbcList,
    status: AbcList,
    integer: std::cell::Cell<Option<i32>>,
    buffers: [AbcList; ABC_BUFFER_COUNT],
}

impl AbcFrame {
    fn reset(&self, i: usize) -> AbcList {
        self.buffers[i].borrow_mut().clear();
        self.buffers[i].clone()
    }

    fn recycle(self) {
        // Bound retained Vec payloads to 128 KiB per entry per thread. A
        // trap or panic skips recycling; no partial state can be reused.
        let mut words = 0;
        for list in self.buffers.iter().chain([&self.args, &self.status]) {
            if std::rc::Rc::strong_count(list) != 1 { return; }
            let mut buf = list.borrow_mut();
            words += buf.capacity();
            if words > 32768 { return; }
            buf.clear();
        }
        self.integer.set(None);
        ABC_FREE.with(|pool| {
            let mut free = pool.borrow_mut();
            if free.len() < 16 { free.push(self); }
        });
    }
}

std::thread_local! {
    static ABC_IMAGES: Vec<std::cell::OnceCell<AbcModule>> =
        ABC_BYTES.iter().map(|_| std::cell::OnceCell::new()).collect();
    static ABC_FREE: std::cell::RefCell<Vec<AbcFrame>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn abc_decode_image(bytes: &[u8]) -> AbcModule {
    let input = aa2r_rt::list_new();
    input.borrow_mut().extend(bytes.iter().copied().map(i32::from));
    let image: AbcImage = std::array::from_fn(|_| aa2r_rt::list_new());
    let [meta, types, consts, pool, funcs, slots, blocks, code, aux] = image.clone();
    let rc = abc_decode::decode_abc_bytes(input, meta, types, consts, pool, funcs,
        slots, blocks, code, aux).expect("AAV ABC decoder trap");
    assert_eq!(rc, 0, "ABC rejected by AAV: {:?}", abc_decode::reject_code_str(rc));
    let funcs = &image[4];
    let integer_arities = (0..aa2r_rt::list_len(funcs)/8)
        .map(|entry| abc_integer_signature(funcs, &image[1], &image[8], entry)
             .expect("invalid ABC signature"))
        .collect();
    AbcModule { image, integer_arities }
}

fn abc_integer_signature(funcs: &AbcList, types: &AbcList, aux: &AbcList,
                         entry: i32) -> Result<Option<i32>, aa2r_rt::Aa2rTrap> {
    use self::aa2r_rt::list_get as get;
    let sig = get(funcs, entry * 8)? * 4;
    let integer = abc_decode::ty_i32()?;
    if get(types, sig)? != abc_decode::ty_fn()?
        || get(types, get(types, sig+2)? * 4)? != integer { return Ok(None); }
    let argc = get(types, sig+1)?;
    let offset = get(types, sig+3)?;
    for i in 0..argc {
        if get(types, get(aux, offset+i)? * 4)? != integer { return Ok(None); }
    }
    Ok(Some(argc))
}

fn abc_dispatch(module: usize, entry: i32, argc: i32, offset: i32, base: i32,
                aux: &AbcList, slots: &AbcList)
                -> Result<Option<i32>, aa2r_rt::Aa2rTrap> {
    use self::aa2r_rt::list_get as get;
    if module == usize::MAX || !abc_is_import(entry) || argc < 0 ||
        !ABC_IMAGES.with(|cache| cache[module].get().unwrap()
            .integer_arities.get(entry as usize) == Some(&Some(argc))) {
        return Ok(None);
    }
    let mut small = [0; 4];
    let mut large;
    let args = if argc <= 4 { &mut small[..argc as usize] } else {
        large = vec![0; argc as usize];
        &mut large[..]
    };
    for i in 0..argc {
        let at = (base + get(aux, offset+i)?) * 3;
        if get(slots, at)? != value::v_i32()? { return Ok(None); }
        args[i as usize] = get(slots, at+1)?;
    }
    Ok(host_call(module, entry, args))
}

pub fn run_abc(module: usize, entry: i32, args: &[i32]) -> i32 {
    let [meta, types, consts, pool, funcs, slots, blocks, code, aux] =
        ABC_IMAGES.with(|cache| {
            let item = cache[module].get_or_init(|| abc_decode_image(ABC_BYTES[module]));
            assert_eq!(item.integer_arities.get(entry as usize), Some(&Some(args.len() as i32)),
                "expected an integer ABC entry m{module} f{entry} arity {}", args.len());
            item.image.clone()
        });
    // Drop the TLS borrow before invoking AAV. A host callback may recursively
    // execute another module, including the same function in the same module.
    let frame = ABC_FREE.with(|pool| pool.borrow_mut().pop()).unwrap_or_default();
    let tag = value::v_i32().unwrap();
    for &n in args { frame.args.borrow_mut().extend([tag, n, 0]); }
    exec::exec_module_mode(module, &frame, meta, types, consts, pool, funcs,
        slots, blocks, code, aux, entry, 200_000_000, 0, frame.status.clone())
        .expect("AAV execution trap");
    let st = frame.status.borrow();
    assert!(st.len() == 4 && st[0] == 0 && st[1] == 0 && st[3] == 0,
            "AAV m{module} f{entry} failed: {st:?}");
    drop(st);
    let result = frame.integer.get().expect("non-i32 AAV result");
    frame.recycle();
    result
}
"""


def emit_vm(src_dir: Path, modules: list[Path], *, host_entries=None) -> str:
    """Return a relocatable Rust module body with zero runtime file dependencies."""
    if not modules:
        raise ValueError("at least one ABC module is required")
    manifest = json.loads((src_dir.parent / "aa2r.manifest.json").read_bytes())
    if manifest["emitter"] != "aa2r-pure-auto/1" or manifest["package"] != "aav_ui_recovered":
        raise ValueError("expected AA2R output of AAV UI")
    digests = {item["path"]: item["sha256"] for item in manifest["files"]}
    chunks = []
    for name in _CORE:
        raw = (src_dir / f"{name}.rs").read_bytes()
        if hashlib.sha256(raw).hexdigest() != digests.get(f"src/{name}.rs"):
            raise ValueError(f"AAV source does not match AA2R manifest: {name}")
        text = raw.decode("utf-8")
        if name == "exec":
            text = _bind_calls(text)
        if name == "value":
            text = _bind_slots(text)
        # The AA2R emitter initializes every SSA temporary to None before
        # writing its value. Keep this lint local to the generated core.
        chunks.append("#[allow(unused_assignments)]\nmod " + name + " {\n"
                      + text.replace("crate::", "super::") + "\n}\n")
    chunks.append("static ABC_BYTES: &[&[u8]] = &[\n")
    for path in modules:
        data = path.read_bytes()
        if not 40 <= len(data) <= 8388608 or data[:4] not in (b"AVAD", b"AVAB"):
            raise ValueError(f"unexpected ABC envelope: {path}")
        chunks.append('b"\\x' + data.hex(" ").replace(" ", "\\x") + '",\n')
    if host_entries is None:
        guard = "fn abc_is_import(_: i32) -> bool { true }"
    else:
        if not host_entries or any(type(e) != int or not 0 <= e < 2**31 for e in host_entries):
            raise ValueError("expected nonnegative ABC import indices")
        guard = "fn abc_is_import(entry:i32) -> bool { matches!(entry, " + " | ".join(
            str(e) for e in sorted(set(host_entries))) + ") }"
    count = len(_PER_ENTRY) + len(_PER_INSTRUCTION)
    chunks.extend(["];\n", guard, f"\nconst ABC_BUFFER_COUNT: usize = {count};\n", _RUNTIME])
    return "".join(chunks)
