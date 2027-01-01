//! Local, cold, Linux-only experiments. No standard preparation or generation
//! manifests are consumed or emitted. A receipt commits to every predecessor.
use super::{sha256_hex, Entry, TargetFormat};
use ace_native::link_driver::{ElfLink, ObjectInput};
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const SEED: &str = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124";
const RECEIPT: &str = "experiment.json";
const PARENT_PIN: &str = "ACE_EXPERIMENT_PARENT_SHA256";
const PREPARATION_SECS: u64 = 3600;
type Failure = (&'static str, String);

fn parent_seconds(preparation: bool, number: u32) -> u64 {
    if preparation && number > 1 {
        PREPARATION_SECS
    } else {
        900
    }
}

fn err(reason: impl ToString) -> Failure {
    ("gen-next.experiment", reason.to_string())
}

fn absolute(path: &Path) -> Result<(), Failure> {
    if !path.is_absolute() || path.canonicalize().map_err(err)? != path {
        return Err(err(format!("noncanonical path {path:?}")));
    }
    Ok(())
}

fn variable(name: &str) -> Result<PathBuf, Failure> {
    let path = PathBuf::from(env::var_os(name).ok_or_else(|| err(format!("missing {name}")))?);
    absolute(&path)?;
    Ok(path)
}

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    absolute(path)?;
    if !path.is_file() {
        return Err(err(format!("expected regular file {path:?}")));
    }
    fs::read(path).map_err(|e| err(format!("{path:?}: {e}")))
}

fn sha(path: &Path) -> Result<String, Failure> {
    Ok(sha256_hex(&read(path)?))
}

fn compare(dir: &Path, expected: &Value) -> Result<String, Failure> {
    for name in [
        super::COMPILE_MANIFEST,
        super::TOOLS_MANIFEST,
        "generation.manifest",
    ] {
        if dir.join(name).try_exists().map_err(err)? {
            return Err(err(format!("normal manifest present in {dir:?}")));
        }
    }
    let path = dir.join(RECEIPT);
    let bytes = read(&path)?;
    let actual: Value = serde_json::from_slice(&bytes).map_err(err)?;
    if &actual != expected {
        let key = expected
            .as_object()
            .unwrap()
            .keys()
            .find(|k| actual[*k] != expected[*k])
            .map_or("extra field", String::as_str);
        return Err(err(format!("identity mismatch at {path:?} field {key}")));
    }
    Ok(sha256_hex(&bytes))
}

fn compiler_dir(root: &Path, depth: u32) -> PathBuf {
    if depth == 0 {
        root.join("seed")
    } else {
        root.join(format!("compiler-{depth}"))
    }
}

// Never derive the expected closure from the generation under inspection.
// Inventory order is part of the compiler's module numbering contract.
fn subject(entry: Entry) -> Vec<(String, String)> {
    use ace_aac_gen1_conformance::{gen1_compile_modules, gen1_modules};
    let (mut files, main) = match entry {
        Entry::Compiler => (gen1_compile_modules(), super::COMPILE_DRIVER_SOURCE),
        Entry::Boot => (gen1_modules(), super::GEN1_MAIN_SOURCE),
    };
    for (name, _) in &mut files {
        if let Some(stem) = name.strip_suffix(".at") {
            name.truncate(stem.len());
        }
    }
    files.retain(|(name, _)| name != "ct_domains_win");
    files.extend(
        super::subject_std_modules(TargetFormat::ElfAarch64)
            .into_iter()
            .map(|(name, source)| (format!("std/{name}"), source)),
    );
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files.insert(0, ("main".to_owned(), main.to_owned()));
    files
}

fn check_project(
    project: &Path,
    inventory: &[u8],
    entry: Entry,
) -> Result<super::ProjectInputs, Failure> {
    let (names, sources): (Vec<_>, Vec<_>) = subject(entry).into_iter().unzip();
    if names.join("\n").as_bytes() != inventory {
        return Err(err(format!("wrong inventory for {project:?}")));
    }
    // Every expected file must exist at its own canonical path. Counting
    // both directories then also rejects unlisted modules and extra trees.
    for (name, source) in names.iter().zip(sources) {
        let path = project.join(format!("{name}.at"));
        if read(&path)? != source.as_bytes() {
            return Err(err(format!("source differs from current module {path:?}")));
        }
    }
    let count = fs::read_dir(project).map_err(err)?.count()
        + fs::read_dir(project.join("std")).map_err(err)?.count();
    if count != names.len() + 1 {
        return Err(err(format!("unexpected source in {project:?}")));
    }
    super::read_project_inputs(project, &names).map_err(err)
}

fn report(abc_len: usize) -> String {
    format!("MIR aac.base-mir/1 {abc_len}\n")
}

pub(super) fn check_report(dir: &Path, abc_len: usize) -> Result<String, Failure> {
    let bytes = read(&dir.join("compile-report.txt"))?;
    if bytes != report(abc_len).as_bytes() {
        return Err(err(format!("report does not bind ABC in {dir:?}")));
    }
    Ok(sha256_hex(&bytes))
}

fn compiler_probe(dir: &Path) -> Result<String, Failure> {
    if read(&dir.join("main.at"))? != super::COMPILER_SMOKE_SOURCE.as_bytes() {
        return Err(err(format!("wrong compiler probe source in {dir:?}")));
    }
    let bytes = read(&dir.join("s.abc"))?;
    check_report(dir, bytes.len())?;
    Ok(format!("compiler-smoke={}", blake3::hash(&bytes)))
}

// Bind the actual Bridge response and library to the linker's input receipt.
// The ELF identity comes directly from the in-memory, pre-publication audit.
pub(super) fn checked_link(
    link: &ElfLink,
    image: &[u8],
    runtime: &str,
    objects: &[ObjectInput],
    wrapper: &[u8],
) -> Result<(String, String), Failure> {
    let digest = blake3::hash(image);
    if link.arm_digest() != Some(digest) {
        return Err(err("image differs from audited linker output"));
    }
    let bytes = read(&link.receipt_path)?;
    let text = std::str::from_utf8(&bytes).map_err(err)?;
    let linker = variable("ACE_LINUX_ELF_LINKER")?;
    check_link_receipt(text, &linker, digest, runtime, objects, wrapper)?;
    Ok((sha256_hex(image), sha256_hex(&bytes)))
}

fn check_link_receipt(
    text: &str,
    linker: &Path,
    digest: blake3::Hash,
    runtime: &str,
    objects: &[ObjectInput],
    wrapper: &[u8],
) -> Result<(), Failure> {
    let mut lines = text.lines();
    if lines.next() != Some("PLAN-1040 elf link receipt")
        || lines.next() != Some(format!("linker: {}", linker.display()).as_str())
        || lines.next() != Some("entry: _start")
        || lines.next() != Some(format!("objs: {}", objects.len() + 1).as_str())
        || lines.next() != Some("plan1404-linux-language")
    {
        return Err(err("wrong linker or object count"));
    }
    for (name, data) in std::iter::once(("ac_start", wrapper)).chain(
        objects
            .iter()
            .map(|o| (o.name.as_str(), o.bytes.as_slice())),
    ) {
        let input = format!("input {name:?} blake3={}", blake3::hash(data));
        if lines.next() != Some(input.as_str()) {
            return Err(err(format!("link input differs from Bridge object {name}")));
        }
    }
    if lines.next() != Some(format!("runtime blake3={runtime}").as_str())
        || !text.ends_with(&format!(" image blake3={digest}\n"))
    {
        return Err(err("link receipt runtime or image differs"));
    }
    Ok(())
}

fn generation(
    dir: &Path,
    parent: &str,
    entry: Entry,
    preparation: bool,
    number: u32,
) -> Result<Value, Failure> {
    let inventory = read(&dir.join("inventory.txt"))?;
    let sources = check_project(&dir.join("s-project"), &inventory, entry)?;
    let abc = read(&dir.join("s.abc"))?;
    let report_digest = check_report(dir, abc.len())?;
    let (image, verification) = match entry {
        Entry::Compiler => ("compiler.elf", compiler_probe(&dir.join("compiler-smoke"))?),
        Entry::Boot => (
            "boot.elf",
            format!(
                "boot-exit={}",
                ace_aac_gen1_conformance::expected_boot_reduction()
            ),
        ),
    };
    let mut fields = json!({
        "schema":"aace-native-generation/2", "directory":dir, "image":image,
        "parent_sha256":parent, "image_sha256":sha(&dir.join(image))?,
        "abc_sha256":sha256_hex(&abc), "inventory_sha256":sha256_hex(&inventory),
        "link_sha256":sha(&dir.join("experiment-link.txt"))?,
        "report_sha256":report_digest,
        "source":sources.source.to_hex().to_string(), "grammar":sources.grammar.to_hex().to_string(),
        "stdlib":sources.stdlib.to_hex().to_string(), "probe":verification
    });
    if preparation {
        fields["schema"] = json!("aace-preparation-generation/1");
        fields["preparation"] = json!({
            "parent_compile_seconds":parent_seconds(preparation, number),
            "timing_eligible":false,
        });
    }
    Ok(fields)
}

pub(super) struct Checked<'a> {
    pub abc: &'a [u8],
    pub project: &'a super::ProjectInputs,
    pub link: (String, String),
    pub validation: &'a str,
}

impl Checked<'_> {
    // Compare the generation about to be recorded with the bytes actually
    // compiled, audited and executed, not just a second read of the directory.
    fn check(&self, fields: &Value, inventory: &str) -> Result<(), Failure> {
        let wanted = [
            ("source", self.project.source.to_string()),
            ("grammar", self.project.grammar.to_string()),
            ("stdlib", self.project.stdlib.to_string()),
            ("inventory_sha256", sha256_hex(inventory.as_bytes())),
            ("abc_sha256", sha256_hex(self.abc)),
            (
                "report_sha256",
                sha256_hex(report(self.abc.len()).as_bytes()),
            ),
            ("image_sha256", self.link.0.clone()),
            ("link_sha256", self.link.1.clone()),
            ("probe", self.validation.to_owned()),
        ];
        for (key, expected) in wanted {
            if fields[key] != expected {
                return Err(err(format!("changed before publication: {key}")));
            }
        }
        Ok(())
    }
}

pub(super) struct Chain {
    root: PathBuf,
    depth: u32,
    preparation: bool,
    entry: Entry,
    parent_digest: String,
}

impl Chain {
    pub(super) fn parent_budget(&self) -> std::time::Duration {
        std::time::Duration::from_secs(parent_seconds(self.preparation, self.depth + 1))
    }

    pub(super) fn bridge(&self) -> PathBuf {
        self.root.join("seed/bridge")
    }

    pub(super) fn check_runtime(&self, libraries: &[PathBuf]) -> Result<(), Failure> {
        if libraries != [self.root.join("seed/collections.a")] {
            return Err(err("expected the admitted collections archive"));
        }
        Ok(())
    }

    fn verify(&self) -> Result<(), Failure> {
        let seed = self.root.join("seed");
        let driver = env::current_exe().map_err(err)?;
        if driver != self.root.join("gen-next") {
            return Err(err("gen-next is outside the experiment"));
        }
        let runtime = variable("ACE_AAC_COLLECTIONS_LIB")?;
        self.check_runtime(std::slice::from_ref(&runtime))?;
        let lld = variable("ACE_LINUX_ELF_LINKER")?;
        let rust_lld = lld
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| err("missing rust-lld"))?
            .join("rust-lld");
        if sha(&seed.join("compiler.elf"))? != SEED {
            return Err(err("historical seed digest differs from PLAN-1515"));
        }
        let mut tools = json!({
            "schema":"aace-native-seed/1", "directory":seed,
            "seed_sha256":SEED, "bridge_sha256":sha(&self.bridge())?,
            "gen_next_sha256":sha(&driver)?, "runtime_sha256":sha(&runtime)?,
            "lld_sha256":sha(&lld)?, "rust_lld_sha256":sha(&rust_lld)?,
            "lock_sha256":sha256_hex(include_bytes!("../../../../../Cargo.lock")),
        });
        if self.preparation {
            tools["schema"] = json!("aace-preparation-seed/1");
            tools["preparation"] = json!({
                "descendant_compile_seconds":PREPARATION_SECS,
                "timing_eligible":false,
            });
        }
        self.verify_receipts(&tools)
    }

    // The driver retains the exact bytes' digest from prepare or the previous
    // successful publication. A replacement ELF plus matching adjacent
    // receipt (even a fully rewritten chain) cannot supply this expectation.
    fn verify_receipts(&self, tools: &Value) -> Result<(), Failure> {
        let mut parent = compare(&self.root.join("seed"), tools)?;
        for n in 1..=self.depth {
            let dir = compiler_dir(&self.root, n);
            let fields = generation(&dir, &parent, Entry::Compiler, self.preparation, n)?;
            parent = compare(&dir, &fields)?;
        }
        if parent != self.parent_digest {
            return Err(err("independent parent receipt SHA-256 mismatch"));
        }
        Ok(())
    }

    pub(super) fn admit(
        parent: &Path,
        child: &Path,
        file: &Path,
        target: TargetFormat,
        no_cache: bool,
        allow_exp_cache: bool,
        entry: Entry,
        preparation: bool,
    ) -> Result<Self, Failure> {
        if !cfg!(all(target_os = "linux", target_arch = "aarch64"))
            || target != TargetFormat::ElfAarch64
            || (!no_cache && !allow_exp_cache)
            || file != parent.join(RECEIPT)
        {
            return Err(err(
                "requires Spark, --target linux-arm64, --no-cache and parent/experiment.json",
            ));
        }
        absolute(parent)?;
        let root = parent
            .parent()
            .ok_or_else(|| err("no experiment root"))?
            .to_owned();
        let scope = variable("AUTO_PLAN_ARTIFACTS")?;
        let scope_name = scope.file_name().and_then(|s| s.to_str());
        if !matches!(
            scope_name,
            Some(
                "plan-1520"
                    | "plan-1521"
                    | "plan-1561"
                    | "plan-1562"
                    | "plan-1583"
                    | "plan-1584"
                    | "plan-1585"
                    | "plan-1586"
                    | "plan-1485"
                    | "plan-1486"
                    | "plan-1488"
                    | "plan-1489"
                    | "plan-1492"
                    | "plan-1522"
            )
        ) || !root.starts_with(&scope)
            || root == scope
        {
            return Err(err("outside experiment scope"));
        }
        let depth = (0..=32)
            .find(|d| compiler_dir(&root, *d) == parent)
            .ok_or_else(|| err("parent must be seed or a numbered compiler"))?;
        if root.ends_with("preparation-3600") != preparation || (preparation && depth > 2) {
            return Err(err("wrong preparation root, mode or generation"));
        }
        let kind = if entry == Entry::Compiler {
            "compiler"
        } else {
            "boot"
        };
        if child != root.join(format!("{kind}-{}", depth + 1)) || child.try_exists().map_err(err)? {
            return Err(err("expected fresh next generation in this experiment"));
        }
        let result = Self {
            root,
            depth,
            preparation,
            entry,
            parent_digest: env::var(PARENT_PIN)
                .map_err(|_| err(format!("missing {PARENT_PIN}")))?,
        };
        result.verify()?;
        Ok(result)
    }

    pub(super) fn publish(
        &self,
        child: &Path,
        image: &Path,
        link: &Path,
        inventory: &str,
        checked: Checked<'_>,
    ) -> Result<String, Failure> {
        self.verify()?;
        let name = if self.entry == Entry::Compiler {
            "compiler.elf"
        } else {
            "boot.elf"
        };
        fs::write(child.join("inventory.txt"), inventory).map_err(err)?;
        fs::rename(link, child.join("experiment-link.txt")).map_err(err)?;
        fs::rename(image, child.join(name)).map_err(err)?;
        let fields = generation(
            child,
            &self.parent_digest,
            self.entry,
            self.preparation,
            self.depth + 1,
        )?;
        checked.check(&fields, inventory)?;
        let bytes = serde_json::to_vec_pretty(&fields).map_err(err)?;
        super::write_atomic(&child.join(RECEIPT), &bytes).map_err(err)?;
        Ok(sha256_hex(&bytes))
    }

    /// PLAN-1521: publish an experimental-codegen child generation whose
    /// `experiment.json` records the verified Bridge ISA identity and witness
    /// digest without changing ordinary 1520 generation schemas.
    pub(super) fn publish_with_codegen(
        &self,
        child: &Path,
        image: &Path,
        link: &Path,
        inventory: &str,
        checked: Checked<'_>,
        codegen_record: Value,
    ) -> Result<String, Failure> {
        self.verify()?;
        let name = if self.entry == Entry::Compiler {
            "compiler.elf"
        } else {
            "boot.elf"
        };
        fs::write(child.join("inventory.txt"), inventory).map_err(err)?;
        fs::rename(link, child.join("experiment-link.txt")).map_err(err)?;
        fs::rename(image, child.join(name)).map_err(err)?;
        let mut fields = generation(
            child,
            &self.parent_digest,
            self.entry,
            self.preparation,
            self.depth + 1,
        )?;
        checked.check(&fields, inventory)?;
        fields["codegen_experiment"] = codegen_record;
        let bytes = serde_json::to_vec_pretty(&fields).map_err(err)?;
        super::write_atomic(&child.join(RECEIPT), &bytes).map_err(err)?;
        Ok(sha256_hex(&bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_prepared_descendants_get_the_long_parent_window() {
        for preparation in [false, true] {
            for entry in [Entry::Compiler, Entry::Boot] {
                for depth in 0..=2 {
                    let chain = Chain {
                        root: PathBuf::new(),
                        depth,
                        entry,
                        preparation,
                        parent_digest: String::new(),
                    };
                    let expected = if preparation && depth != 0 { 3600 } else { 900 };
                    assert_eq!(chain.parent_budget().as_secs(), expected);
                }
            }
        }
    }

    #[test]
    fn receipt_requires_the_audited_inputs_and_executed_image() {
        let project = super::super::ProjectInputs {
            source: blake3::hash(b"source"),
            grammar: blake3::hash(b"grammar"),
            stdlib: blake3::hash(b"stdlib"),
        };
        let checked = Checked {
            abc: b"abc",
            project: &project,
            link: (sha256_hex(b"image"), sha256_hex(b"link")),
            validation: "compiler-smoke=verified",
        };
        let recorded = json!({
            "source": project.source.to_string(),
            "grammar": project.grammar.to_string(),
            "stdlib": project.stdlib.to_string(),
            "inventory_sha256": sha256_hex(b"main"),
            "abc_sha256": sha256_hex(b"abc"),
            "report_sha256": sha256_hex(b"MIR aac.base-mir/1 3\n"),
            "image_sha256": sha256_hex(b"image"),
            "link_sha256": sha256_hex(b"link"),
            "probe": "compiler-smoke=verified",
        });
        checked.check(&recorded, "main").unwrap();
        for key in recorded.as_object().unwrap().keys() {
            let mut changed = recorded.clone();
            changed[key] = json!("different");
            let (stage, reason) = checked.check(&changed, "main").unwrap_err();
            assert_eq!(stage, "gen-next.experiment");
            assert!(reason.ends_with(key));
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    fn link_receipt_binds_bridge_objects_and_runtime() {
        let image = blake3::hash(b"output");
        let runtime = blake3::hash(b"library").to_string();
        let objects = [ObjectInput {
            name: "f".to_owned(),
            bytes: b"code".to_vec(),
        }];
        let receipt = format!(
            "PLAN-1040 elf link receipt\nlinker: /ld.lld\nentry: _start\nobjs: 2\nplan1404-linux-language\n\
             input \"ac_start\" blake3={}\ninput \"f\" blake3={}\nruntime blake3={runtime}\n\
             target=aarch64-unknown-linux-gnu argv=[]\nversion=LLD\nentry=0x10 page=4096 image blake3={image}\n",
            blake3::hash(b"wrapper"), blake3::hash(b"code")
        );
        let check = |text: &str| {
            check_link_receipt(
                text,
                Path::new("/ld.lld"),
                image,
                &runtime,
                &objects,
                b"wrapper",
            )
        };
        check(&receipt).unwrap();
        for part in [
            "linker: /ld.lld",
            "objs: 2",
            "input \"ac_start\"",
            "input \"f\"",
            "runtime blake3=",
            "image blake3=",
        ] {
            assert!(
                check(&receipt.replace(part, "different")).is_err(),
                "{part}"
            );
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    fn parent_check_rejects_rewritten_receipt_and_unlisted_sources() {
        let root = ace_aac_gen1_conformance::scratch("experiment-chain")
            .canonicalize()
            .unwrap();
        let seed = root.join("seed");
        let dir = compiler_dir(&root, 1);
        let project = dir.join("s-project");
        let smoke = dir.join("compiler-smoke");
        fs::create_dir(&seed).unwrap();
        fs::create_dir_all(project.join("std")).unwrap();
        fs::create_dir(&smoke).unwrap();
        let tools = json!({"bridge_sha256":sha256_hex(b"bridge")});
        let seed_bytes = serde_json::to_vec(&tools).unwrap();
        fs::write(seed.join(RECEIPT), &seed_bytes).unwrap();
        let mut names = Vec::new();
        for (name, source) in subject(Entry::Compiler) {
            fs::write(project.join(format!("{name}.at")), source).unwrap();
            names.push(name);
        }
        fs::write(dir.join("inventory.txt"), names.join("\n")).unwrap();
        fs::write(dir.join("compiler.elf"), b"ELF").unwrap();
        fs::write(dir.join("experiment-link.txt"), b"link").unwrap();
        fs::write(smoke.join("main.at"), "fn main() int { return 42 }\n").unwrap();
        for out in [&dir, &smoke] {
            fs::write(out.join("s.abc"), b"abc").unwrap();
            fs::write(out.join("compile-report.txt"), b"MIR aac.base-mir/1 3\n").unwrap();
        }
        let record = || {
            let fields =
                generation(&dir, &sha256_hex(&seed_bytes), Entry::Compiler, false, 1).unwrap();
            let bytes = serde_json::to_vec_pretty(&fields).unwrap();
            fs::write(dir.join(RECEIPT), &bytes).unwrap();
            sha256_hex(&bytes)
        };
        let chain = Chain {
            root,
            depth: 1,
            preparation: false,
            entry: Entry::Compiler,
            parent_digest: record(),
        };
        chain.verify_receipts(&tools).unwrap();
        let wrong = json!({"bridge_sha256":sha256_hex(b"other")});
        assert!(chain
            .verify_receipts(&wrong)
            .unwrap_err()
            .1
            .contains("bridge_sha256"));
        for (file, value, reason) in [
            ("s.abc", "bad", "abc_sha256"),
            ("experiment-link.txt", "bad", "link_sha256"),
            ("compile-report.txt", "MIR aac.base-mir/1 3 \n", "report"),
            (
                "compiler-smoke/main.at",
                "fn main() int { return 43 }\n",
                "probe source",
            ),
            (
                "compiler-smoke/compile-report.txt",
                "MIR aac.base-mir/1 4\n",
                "report",
            ),
            ("compiler-smoke/s.abc", "bad", "probe"),
            ("s-project/main.at", "wrong", "source"),
            ("s-project/std/file.at", "wrong", "source"),
            ("inventory.txt", "main", "inventory"),
        ] {
            let path = dir.join(file);
            let saved = fs::read(&path).unwrap();
            fs::write(&path, value).unwrap();
            let failure = chain.verify_receipts(&tools).unwrap_err().1;
            assert!(failure.contains(reason), "{file}: {failure}");
            fs::write(path, saved).unwrap();
        }
        let extra = project.join("extra.at");
        fs::write(&extra, b"extra").unwrap();
        assert!(chain
            .verify_receipts(&tools)
            .unwrap_err()
            .1
            .contains("unexpected source"));
        fs::remove_file(extra).unwrap();
        fs::write(dir.join("compiler.elf"), b"old").unwrap();
        assert!(chain
            .verify_receipts(&tools)
            .unwrap_err()
            .1
            .contains("image_sha256"));
        assert_ne!(record(), chain.parent_digest);
        assert!(chain
            .verify_receipts(&tools)
            .unwrap_err()
            .1
            .contains("independent parent"));
        fs::remove_dir_all(chain.root).unwrap();
    }
}
