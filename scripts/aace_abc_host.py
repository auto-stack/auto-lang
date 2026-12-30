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


def _once(source: str, needle: str, replacement: str) -> str:
    if source.count(needle) != 1:
        raise ValueError(f"unrecognized AA2R AAV binding site {needle!r}")
    return source.replace(needle, replacement)


def _bind_calls(source: str) -> str:
    # Thread the module identity through the actual AAV invocation. No mutable
    # global "current module" and no cache borrow can survive a reentrant call.
    for name, params, args in (
        ("exec_module_mode", "abc_module: usize, abc_args: crate::aa2r_rt::Aa2rList<i32>, ",
         "usize::MAX, crate::aa2r_rt::list_new(), "),
        ("exec_core_with_state", "abc_module: usize, ", "abc_module, "),
    ):
        decl = f"pub fn {name}("
        call = f"crate::exec::{name}("
        source = _once(source, decl, decl + params)
        source = _once(source, call, call + args)
    source = _once(source, "init_args = Some(crate::aa2r_rt::list_new::<i32>());",
                   "init_args = Some(abc_args);")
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
    &funcs, &types, &aux, f_slots.as_ref().unwrap(),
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

std::thread_local! {
    static ABC_IMAGES: Vec<std::cell::OnceCell<AbcImage>> =
        ABC_BYTES.iter().map(|_| std::cell::OnceCell::new()).collect();
}

fn abc_decode_image(bytes: &[u8]) -> AbcImage {
    let input = aa2r_rt::list_new();
    input.borrow_mut().extend(bytes.iter().copied().map(i32::from));
    let image: AbcImage = std::array::from_fn(|_| aa2r_rt::list_new());
    let [meta, types, consts, pool, funcs, slots, blocks, code, aux] = image.clone();
    let rc = abc_decode::decode_abc_bytes(input, meta, types, consts, pool, funcs,
        slots, blocks, code, aux).expect("AAV ABC decoder trap");
    assert_eq!(rc, 0, "ABC rejected by AAV: {:?}", abc_decode::reject_code_str(rc));
    image
}

fn abc_integer_signature(funcs: &AbcList, types: &AbcList, aux: &AbcList,
                         entry: i32, argc: i32) -> Result<bool, aa2r_rt::Aa2rTrap> {
    use self::aa2r_rt::list_get as get;
    let sig = get(funcs, entry * 8)? * 4;
    let integer = abc_decode::ty_i32()?;
    if get(types, sig)? != abc_decode::ty_fn()? || get(types, sig+1)? != argc
        || get(types, get(types, sig+2)? * 4)? != integer { return Ok(false); }
    let offset = get(types, sig+3)?;
    for i in 0..argc {
        if get(types, get(aux, offset+i)? * 4)? != integer { return Ok(false); }
    }
    Ok(true)
}

fn abc_dispatch(module: usize, entry: i32, argc: i32, offset: i32, base: i32,
                funcs: &AbcList, types: &AbcList, aux: &AbcList, slots: &AbcList)
                -> Result<Option<i32>, aa2r_rt::Aa2rTrap> {
    use self::aa2r_rt::list_get as get;
    if module == usize::MAX || !abc_integer_signature(funcs, types, aux, entry, argc)? {
        return Ok(None);
    }
    let mut args = Vec::with_capacity(argc as usize);
    for i in 0..argc {
        let at = (base + get(aux, offset+i)?) * 3;
        if get(slots, at)? != value::v_i32()? { return Ok(None); }
        args.push(get(slots, at+1)?);
    }
    Ok(host_call(module, entry, &args))
}

pub fn run_abc(module: usize, entry: i32, args: &[i32]) -> i32 {
    let [meta, types, consts, pool, funcs, slots, blocks, code, aux] =
        ABC_IMAGES.with(|cache| cache[module].get_or_init(||
            abc_decode_image(ABC_BYTES[module])).clone());
    assert!(entry >= 0 && entry < aa2r_rt::list_len(&funcs)/8 &&
            abc_integer_signature(&funcs, &types, &aux, entry, args.len() as i32)
                .expect("invalid ABC signature"),
            "expected an integer ABC entry m{module} f{entry} arity {}", args.len());
    let init = aa2r_rt::list_new();
    let tag = value::v_i32().unwrap();
    for &n in args { init.borrow_mut().extend([tag, n, 0]); }
    let status = aa2r_rt::list_new();
    let result = exec::exec_module_mode(module, init, meta, types, consts, pool, funcs,
        slots, blocks, code, aux, entry, 200_000_000, 0, status.clone())
        .expect("AAV execution trap");
    let st = status.borrow();
    assert!(st.len() == 4 && st[0] == 0 && st[1] == 0 && st[3] == 0,
            "AAV m{module} f{entry} failed: {st:?}");
    result.strip_prefix("i32:").and_then(|s| s.parse().ok()).expect("non-i32 AAV result")
}
"""


def emit_vm(src_dir: Path, modules: list[Path]) -> str:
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
    chunks.extend(["];\n", _RUNTIME])
    return "".join(chunks)
