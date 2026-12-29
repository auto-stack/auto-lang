//! Local, cold, Linux-only experiments. No standard preparation or generation
//! manifests are consumed or emitted. A receipt commits to every predecessor.
use super::{sha256_hex, Entry, TargetFormat};
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const SEED: &str = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124";
const RECEIPT: &str = "experiment.json";
type Failure = (&'static str, String);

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
    fs::read(path).map_err(|e| err(format!("{path:?}: {e}")))
}

fn sha(path: &Path) -> Result<String, Failure> {
    Ok(sha256_hex(&read(path)?))
}

fn compare(path: &Path, expected: &Value) -> Result<String, Failure> {
    let bytes = read(path)?;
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

// Recheck actual module bytes, including the five generated modules. The
// generator's binary, standard-library closure and Cargo.lock are bound too.
fn generation(dir: &Path, parent: &str, entry: Entry) -> Result<Value, Failure> {
    let inventory = read(&dir.join("inventory.txt"))?;
    let modules: Vec<_> = std::str::from_utf8(&inventory)
        .map_err(err)?
        .lines()
        .map(String::from)
        .collect();
    if modules.first().map(String::as_str) != Some("main")
        || modules
            .iter()
            .any(|s| s.is_empty() || s.contains("..") || s.starts_with('/'))
        || modules[1..].windows(2).any(|w| w[0] >= w[1])
    {
        return Err(err("invalid inventory"));
    }
    let project = dir.join("s-project");
    for module in &modules {
        absolute(&project.join(format!("{module}.at")))?;
    }
    let sources = super::read_project_inputs(&project, &modules).map_err(err)?;
    let (image, verification) = match entry {
        Entry::Compiler => {
            let probe = read(&dir.join("compiler-smoke/s.abc"))?;
            (
                "compiler.elf",
                format!("compiler-smoke={}", blake3::hash(&probe)),
            )
        }
        Entry::Boot => (
            "boot.elf",
            format!(
                "boot-exit={}",
                ace_aac_gen1_conformance::expected_boot_reduction()
            ),
        ),
    };
    Ok(json!({
        "schema":"aace-native-generation/2", "directory":dir, "image":image,
        "parent_sha256":parent, "image_sha256":sha(&dir.join(image))?,
        "abc_sha256":sha(&dir.join("s.abc"))?, "inventory_sha256":sha256_hex(&inventory),
        "link_sha256":sha(&dir.join("experiment-link.txt"))?,
        "report_sha256":sha(&dir.join("compile-report.txt"))?,
        "source":sources.source.to_hex().to_string(), "grammar":sources.grammar.to_hex().to_string(),
        "stdlib":sources.stdlib.to_hex().to_string(), "probe":verification
    }))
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
    entry: Entry,
    parent_digest: String,
}

impl Chain {
    pub(super) fn bridge(&self) -> PathBuf {
        self.root.join("seed/bridge")
    }

    fn verify(&self) -> Result<String, Failure> {
        let seed = self.root.join("seed");
        if sha(&seed.join("compiler.elf"))? != SEED {
            return Err(err("historical seed digest differs from PLAN-1515"));
        }
        let tools = json!({
            "schema":"aace-native-seed/1", "directory":seed,
            "seed_sha256":SEED, "bridge_sha256":sha(&self.bridge())?,
            "gen_next_sha256":sha(&env::current_exe().map_err(err)?)?,
            "runtime_sha256":sha(&variable("ACE_AAC_COLLECTIONS_LIB")?)?,
            "lld_sha256":sha(&variable("ACE_LINUX_ELF_LINKER")?)?,
            "rust_lld_sha256":sha(&variable("ACE_LINUX_ELF_LINKER")?.parent().and_then(Path::parent).ok_or_else(|| err("missing rust-lld"))?.join("rust-lld"))?,
            "lock_sha256":sha256_hex(include_bytes!("../../../../../Cargo.lock")),
        });
        let mut parent = compare(&seed.join(RECEIPT), &tools)?;
        for n in 1..=self.depth {
            let dir = compiler_dir(&self.root, n);
            parent = compare(
                &dir.join(RECEIPT),
                &generation(&dir, &parent, Entry::Compiler)?,
            )?;
        }
        Ok(parent)
    }

    pub(super) fn admit(
        parent: &Path,
        child: &Path,
        file: &Path,
        target: TargetFormat,
        no_cache: bool,
        entry: Entry,
    ) -> Result<Self, Failure> {
        if !cfg!(all(target_os = "linux", target_arch = "aarch64"))
            || target != TargetFormat::ElfAarch64
            || !no_cache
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
        if !root.starts_with(&scope) || root == scope {
            return Err(err("outside experiment scope"));
        }
        let depth = (0..=32)
            .find(|d| compiler_dir(&root, *d) == parent)
            .ok_or_else(|| err("parent must be seed or a numbered compiler"))?;
        let kind = if entry == Entry::Compiler {
            "compiler"
        } else {
            "boot"
        };
        if child != root.join(format!("{kind}-{}", depth + 1)) || child.try_exists().map_err(err)? {
            return Err(err("expected fresh next generation in this experiment"));
        }
        let mut result = Self {
            root,
            depth,
            entry,
            parent_digest: String::new(),
        };
        result.parent_digest = result.verify()?;
        Ok(result)
    }

    pub(super) fn publish(
        &self,
        child: &Path,
        image: &Path,
        link: &Path,
        inventory: &str,
        checked: Checked<'_>,
    ) -> Result<(), Failure> {
        if self.verify()? != self.parent_digest || read(&child.join("s.abc"))? != checked.abc {
            return Err(err("parent, tools or ABC changed during generation"));
        }
        let name = if self.entry == Entry::Compiler {
            "compiler.elf"
        } else {
            "boot.elf"
        };
        fs::write(child.join("inventory.txt"), inventory).map_err(err)?;
        fs::rename(link, child.join("experiment-link.txt")).map_err(err)?;
        fs::rename(image, child.join(name)).map_err(err)?;
        let fields = generation(child, &self.parent_digest, self.entry)?;
        checked.check(&fields, inventory)?;
        super::write_atomic(
            &child.join(RECEIPT),
            &serde_json::to_vec_pretty(&fields).map_err(err)?,
        )
        .map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
