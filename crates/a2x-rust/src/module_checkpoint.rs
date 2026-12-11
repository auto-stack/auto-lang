use std::fmt::Write;

use ace_a2x_core::Ty;

use crate::lower::RustProgram;

pub const CHECKPOINT_SYMBOL: &str = "a2r.w2.checkpoint.v1";
pub const FINISH_SYMBOL: &str = "a2r.w2.finish.v1";
pub const RELEASE_SYMBOL: &str = "a2r.w2.release.v1";

pub(crate) fn emit(out: &mut String, program: &RustProgram) {
    out.push_str(include_str!("module_checkpoint.txt"));
    if program.coll {
        out.push_str(
            r#"
impl<T: A2xCollElem> Wave2Value for T {
    fn checkpoint_copy(&self) -> A2xResult<Self> { self.a2x_elem_deep_clone() }
    fn checkpoint_free(&mut self) { self.a2x_elem_free(); }
}
"#,
        );
    } else {
        out.push_str(
            r#"
macro_rules! wave2_copy {
    ($($ty:ty),*) => { $(impl Wave2Value for $ty {
        fn checkpoint_copy(&self) -> A2xResult<Self> { Ok(*self) }
    })* };
}
wave2_copy!(bool, char, i8, u8, i32, u32, i64, u64, f32, f64, (), &str);
impl Wave2Value for A2xStr {
    fn checkpoint_copy(&self) -> A2xResult<Self> { a2x_str_clone(self.as_str()) }
    fn checkpoint_free(&mut self) { a2x_str_free(self); }
}
"#,
        );
        for record in &program.records {
            writeln!(out, "impl Wave2Value for {} {{", record.name).unwrap();
            out.push_str("    fn checkpoint_copy(&self) -> A2xResult<Self> {\n");
            for (field, _) in &record.fields {
                writeln!(
                    out,
                    "        let mut {field} = Wave2Owned::capture(&self.{field})?;"
                )
                .unwrap();
            }
            out.push_str("        Ok(Self {\n");
            for (field, _) in &record.fields {
                writeln!(out, "            {field}: {field}.take(),").unwrap();
            }
            out.push_str("        })\n    }\n    fn checkpoint_free(&mut self) {\n");
            for (field, _) in &record.fields {
                writeln!(out, "        self.{field}.checkpoint_free();").unwrap();
            }
            out.push_str("    }\n}\n");
        }
    }
    out.push_str("struct Wave2State {\n");
    for (index, cell) in program.statics.iter().enumerate() {
        let storage = cell.storage.as_deref().unwrap_or_else(|| match cell.ty {
            Ty::Str | Ty::StrOwned => "A2xStr",
            Ty::Unit => "()",
            other => other.as_str(),
        });
        writeln!(out, "    c{index}: Wave2Owned<{storage}>,").unwrap();
    }
    out.push_str("}\n");
    writeln!(out, "#[export_name = {CHECKPOINT_SYMBOL:?}]").unwrap();
    out.push_str(
        r#"pub extern "C" fn wave2_checkpoint() -> *mut std::ffi::c_void {
    let value = || -> A2xResult<Wave2State> {
        Ok(Wave2State {
"#,
    );
    for (index, cell) in program.statics.iter().enumerate() {
        writeln!(
            out,
            "            c{index}: Wave2Owned::capture(unsafe {{ &*std::ptr::addr_of!({}) }})?,",
            cell.name
        )
        .unwrap();
    }
    out.push_str(
        r#"        })
    };
    match value() {
        Ok(state) => Box::into_raw(Box::new(state)).cast(),
        Err(_) => std::ptr::null_mut(),
    }
}
"#,
    );
    writeln!(out, "#[export_name = {FINISH_SYMBOL:?}]").unwrap();
    out.push_str(
        r#"pub extern "C" fn wave2_finish(checkpoint: *mut std::ffi::c_void, commit: i32) {
    if checkpoint.is_null() { return; }
    let mut state = unsafe { Box::from_raw(checkpoint.cast::<Wave2State>()) };
    if commit == 0 {
"#,
    );
    for (index, cell) in program.statics.iter().enumerate() {
        writeln!(out, "        unsafe {{ std::ptr::swap(std::ptr::addr_of_mut!({}), state.c{index}.0.as_mut().unwrap()); }}", cell.name).unwrap();
    }
    out.push_str("    }\n}\n");
    writeln!(out, "#[export_name = {RELEASE_SYMBOL:?}]").unwrap();
    out.push_str("pub extern \"C\" fn wave2_release() {\n");
    for cell in &program.statics {
        writeln!(
            out,
            "    unsafe {{ (&mut *std::ptr::addr_of_mut!({})).checkpoint_free(); }}",
            cell.name
        )
        .unwrap();
    }
    out.push_str("}\n");
}
