//! Compile application service modules separately from AGE components.
use ace_core::source::{ast::*, cst::FrontBudget, packages::parse_web_package_source};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf};
fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
mod body;
mod coff;
mod routes;
fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let dir = args.next().expect("service source directory");
    let out = args.next().expect("output");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|x| x.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "at"))
        .collect();
    files.sort();
    let mut prog = body::Program::default();
    let mut functions = BTreeMap::new();
    let mut modules = BTreeMap::new();
    let mut errors = 0;
    for path in &files {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let s = fs::read_to_string(path).unwrap();
        modules.insert(format!("back::{name}"), sha(s.as_bytes()));
        let src = prepare(&s);
        let ast = match parse_web_package_source(&src, FrontBudget::WORK_OWNED_64MIB) {
            Ok(v) => v,
            Err(v) => {
                eprintln!("{name}: {:?}", v.first());
                errors += 1;
                continue;
            }
        };
        for imp in &ast.imports {
            let path = imp.path.iter().map(String::as_str).collect::<Vec<_>>();
            if let [m, n] | ["auto" | "std", m, n] = path.as_slice() {
                prog.aliases
                    .insert(format!("{name}.{}", imp.bound_name()), format!("{m}.{n}"));
            }
        }
        for it in ast.program.items {
            match it {
                Item::Fn(f) => {
                    let key = format!("{}.{}", name, f.name.name);
                    assert!(functions.insert(key, f).is_none());
                }
                Item::Type(_) => {}
                other => {
                    eprintln!("unexpected {name}: {:?}", std::mem::discriminant(&other));
                    errors += 1;
                }
            }
        }
    }
    for (id, (name, f)) in functions.iter().enumerate() {
        prog.functions.insert(
            name.clone(),
            (id, f.params.iter().map(|p| p.name.name.clone()).collect()),
        );
    }
    let mut lowered = BTreeMap::new();
    for (name, f) in &functions {
        match body::Body::build(&mut prog, name.split('.').next().unwrap(), f) {
            Ok(ops) => {
                lowered.insert(name.clone(), ops);
            }
            Err(e) => {
                eprintln!("{name}: {e}");
                errors += 1
            }
        }
    }
    fs::write(
        out.with_extension("calls.json"),
        serde_json::to_vec_pretty(&prog.imports).unwrap(),
    )
    .unwrap();
    println!(
        "{} files, {} functions, {errors} errors",
        files.len(),
        functions.len()
    );
    if errors > 0 {
        std::process::exit(1)
    }
    if let Some(flag) = args.next() {
        assert!(flag == PathBuf::from("--routes"), "expected --routes FILE");
        let file = args.next().expect("route list");
        assert!(args.next().is_none(), "unexpected argument");
        let entries = serde_json::from_slice(&fs::read(file).unwrap()).expect("route list JSON");
        if let Err(e) = routes::retain(&mut prog, &mut lowered, entries) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        println!("{} functions reachable from declared routes", lowered.len());
    }
    let code = coff::emit(&prog, &lowered).unwrap();
    fs::write(out.with_extension("obj"), &code).unwrap();
    let meta = serde_json::json!({
        "abi":"ac.services/2",
        "target":"x86_64-pc-windows-msvc",
        "object_sha256":sha(&code),
        "modules":modules,
        "functions":prog.functions,
        "imports":prog.imports,
        "constants":prog.literals,
    });
    fs::write(
        out.with_extension("services.json"),
        serde_json::to_vec(&meta).unwrap(),
    )
    .unwrap();
}
fn prepare(src: &str) -> String {
    src.replace("\r\n", "\n")
        .lines()
        .map(|l| if l.trim().starts_with("#[api") { "" } else { l })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use body::{Body, Inst, Program, NONE};

    fn lower(source: &str) -> Result<(Program, u32, Vec<Inst>), String> {
        let ast = parse_web_package_source(&prepare(source), FrontBudget::WORK_OWNED_64MIB)
            .map_err(|err| format!("{err:?}"))?;
        let Item::Fn(f) = &ast.program.items[0] else {
            panic!("expected service")
        };
        let mut prog = Program::default();
        prog.functions.insert(
            "api.run".into(),
            (0, f.params.iter().map(|p| p.name.name.clone()).collect()),
        );
        let (slots, code) = Body::build(&mut prog, "api", f)?;
        Ok((prog, slots, code))
    }

    #[test]
    fn leap_year_tail_is_returned_after_short_circuit() {
        let (prog, slots, code) = lower("pub fn run(year int) bool {\n (year % 4 == 0 && year % 100 != 0) || year % 400 == 0\n}").unwrap();
        assert!(matches!(code.last(), Some(Inst::Return(v)) if *v != NONE));
        assert_eq!(code.iter().filter(|v| matches!(v, Inst::If(..))).count(), 2);
        let bytes =
            coff::emit(&prog, &BTreeMap::from([("api.run".into(), (slots, code))])).unwrap();
        assert_eq!(&bytes[..2], &[0x64, 0x86]);
        assert!(bytes
            .windows(b"ac_service_op_Rem_v2".len())
            .any(|s| s == b"ac_service_op_Rem_v2"));
    }

    #[test]
    fn incorrect_recursive_arity_stops_before_linking() {
        let err = lower("pub fn run(n int) int { return run() }")
            .err()
            .unwrap();
        assert!(err.contains("takes 1 arguments"), "{err}");
    }

    #[test]
    fn loop_body_does_not_become_a_tail_return() {
        let (_, _, code) = lower(
            "pub fn run(n int) int {\n var i int = 0\n while i < n {\n i = i + 1\n }\n return i\n}",
        )
        .unwrap();
        assert_eq!(
            code.iter().filter(|i| matches!(i, Inst::Return(_))).count(),
            1
        );
    }
}
