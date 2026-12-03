//! Pinned reference oracles (`verification/oracles.toml`, spec §4.2).

use std::path::Path;

/// A source tarball pinned by version and SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    pub name: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// The Python interpreter and package pins for the T2 metrics venv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Python {
    pub interpreter: String,
    pub packages: Vec<String>,
}

/// A subset of the VICE testprogs SVN tree, pinned by revision and tree hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Testprogs {
    pub url: String,
    pub revision: u32,
    pub paths: Vec<String>,
    pub tree_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Oracles {
    pub sidplayfp: Artifact,
    pub libsidplayfp: Artifact,
    pub vice: Artifact,
    pub testprogs: Testprogs,
    pub python: Python,
}

fn string(table: &toml::Table, section: &str, key: &str) -> Result<String, String> {
    table
        .get(key)
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("[{section}] is missing `{key}`"))
}

fn section<'a>(doc: &'a toml::Table, name: &str) -> Result<&'a toml::Table, String> {
    doc.get(name)
        .and_then(toml::Value::as_table)
        .ok_or_else(|| format!("missing [{name}]"))
}

fn artifact(doc: &toml::Table, name: &str) -> Result<Artifact, String> {
    let table = section(doc, name)?;
    Ok(Artifact {
        name: name.to_owned(),
        version: string(table, name, "version")?,
        url: string(table, name, "url")?,
        sha256: string(table, name, "sha256")?,
    })
}

fn strings(table: &toml::Table, section: &str, key: &str) -> Result<Vec<String>, String> {
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .ok_or_else(|| format!("[{section}] is missing `{key}`"))?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("[{section}] `{key}` must be strings"))
        })
        .collect()
}

/// Parses `oracles.toml`.
pub fn load(path: &Path) -> Result<Oracles, String> {
    let doc = crate::read_toml(path)?;
    let python = section(&doc, "python")?;
    let testprogs = section(&doc, "testprogs")?;
    let revision = testprogs
        .get("revision")
        .and_then(toml::Value::as_integer)
        .and_then(|r| u32::try_from(r).ok())
        .ok_or("[testprogs] is missing `revision`")?;
    Ok(Oracles {
        sidplayfp: artifact(&doc, "sidplayfp")?,
        libsidplayfp: artifact(&doc, "libsidplayfp")?,
        vice: artifact(&doc, "vice")?,
        testprogs: Testprogs {
            url: string(testprogs, "testprogs", "url")?,
            revision,
            paths: strings(testprogs, "testprogs", "paths")?,
            tree_sha256: string(testprogs, "testprogs", "tree_sha256")?,
        },
        python: Python {
            interpreter: string(python, "python", "interpreter")?,
            packages: strings(python, "python", "packages")?,
        },
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Fails unless `file`'s SHA-256 equals the pinned one.
pub fn verify_artifact(artifact: &Artifact, file: &Path) -> Result<(), String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let actual = sha256_hex(&bytes);
    if actual == artifact.sha256 {
        Ok(())
    } else {
        Err(format!(
            "{} {}: SHA-256 mismatch for {}: expected {}, got {actual}",
            artifact.name,
            artifact.version,
            file.display(),
            artifact.sha256
        ))
    }
}

fn files_under(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|n| format!("{n:?}: not UTF-8"))?;
        let path = format!("{prefix}{name}");
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            files_under(&entry.path(), &format!("{path}/"), out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

/// SHA-256 of the `shasum -a 256` manifest of every file under `dir`,
/// sorted bytewise by relative path.
fn tree_sha256(dir: &Path) -> Result<String, String> {
    let mut paths = Vec::new();
    files_under(dir, "", &mut paths)?;
    paths.sort();
    let mut manifest = String::new();
    for path in paths {
        let bytes = std::fs::read(dir.join(&path)).map_err(|e| format!("{path}: {e}"))?;
        manifest.push_str(&format!("{}  {path}\n", sha256_hex(&bytes)));
    }
    Ok(sha256_hex(manifest.as_bytes()))
}

/// Fails unless the tree hash of `dir` equals `expected`.
pub fn verify_tree(name: &str, expected: &str, dir: &Path) -> Result<(), String> {
    let actual = tree_sha256(dir)?;
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "{name}: tree SHA-256 mismatch for {}: expected {expected}, got {actual}",
            dir.display()
        ))
    }
}

fn run(cmd: &mut std::process::Command) -> Result<(), String> {
    let status = cmd
        .status()
        .map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?} failed with {status}"))
    }
}

/// Downloads `artifact` to `file` unless it is already there, then verifies it.
fn fetch_to(artifact: &Artifact, file: &Path) -> Result<(), String> {
    if !file.is_file() {
        let mut partial = file.as_os_str().to_owned();
        partial.push(".part");
        run(std::process::Command::new("curl")
            .args(["-fsSL", "-o"])
            .arg(&partial)
            .arg(&artifact.url))?;
        std::fs::rename(&partial, file).map_err(|e| e.to_string())?;
    }
    verify_artifact(artifact, file)
}

/// Downloads a source tarball into `src` unless it is already there, then verifies it.
fn fetch(artifact: &Artifact, src: &Path) -> Result<std::path::PathBuf, String> {
    let tarball = src.join(format!("{}-{}.tar.gz", artifact.name, artifact.version));
    fetch_to(artifact, &tarball)?;
    Ok(tarball)
}

/// Fetches and verifies every non-committed suite in `verification/suites.toml`
/// into its `path` (spec §4.2).
pub fn fetch_suites(root: &Path) -> Result<(), String> {
    let doc = crate::read_toml(&root.join("verification/suites.toml"))?;
    for (suite, entry) in &doc {
        let Some(files) = entry.get("files").and_then(toml::Value::as_array) else {
            continue;
        };
        let table = entry
            .as_table()
            .ok_or_else(|| format!("[{suite}] must be a table"))?;
        let dir = root.join(string(table, suite, "path")?);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for file in files {
            let file = file
                .as_table()
                .ok_or_else(|| format!("[{suite}] files must be tables"))?;
            let name = string(file, suite, "name")?;
            let artifact = Artifact {
                name: suite.clone(),
                version: name.clone(),
                url: string(file, suite, "url")?,
                sha256: string(file, suite, "sha256")?,
            };
            fetch_to(&artifact, &dir.join(&name))?;
        }
    }
    Ok(())
}

/// Extracts a verified tarball and runs `./configure && make && make install`.
fn build(
    tarball: &Path,
    src: &Path,
    configure: &[&str],
    env: &[(&str, std::ffi::OsString)],
) -> Result<(), String> {
    run(std::process::Command::new("tar")
        .arg("xzf")
        .arg(tarball)
        .current_dir(src))?;
    let name = tarball
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".tar.gz"))
        .ok_or("tarball name must end in .tar.gz")?;
    let dir = src.join(name);
    let jobs = std::thread::available_parallelism().map_or(1, |n| n.get());
    let step = |program: &str, args: &[&str]| {
        let mut cmd = std::process::Command::new(program);
        cmd.args(args).current_dir(&dir);
        for (key, value) in env {
            cmd.env(key, value);
        }
        run(&mut cmd)
    };
    step("./configure", configure)?;
    step("make", &[&format!("-j{jobs}")])?;
    step("make", &["install"])
}

fn output(cmd: &mut std::process::Command) -> Result<String, String> {
    let out = cmd
        .output()
        .map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!("{cmd:?} failed with {}", out.status))
    }
}

/// Build tools from brew on macOS; elsewhere they must already be on `PATH`.
/// Brew is only invoked for formulas that are missing, so a fully provisioned
/// machine makes no network access here.
fn ensure_tools(python: &str) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        let formulas = [
            "pkg-config",
            "dos2unix",
            "xa",
            "texinfo",
            "subversion",
            python,
        ];
        let missing: Vec<_> = formulas
            .into_iter()
            .filter(|f| {
                !std::process::Command::new("brew")
                    .args(["list", "--versions", f])
                    .stdout(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
            })
            .collect();
        if !missing.is_empty() {
            run(std::process::Command::new("brew")
                .args(["install", "--quiet"])
                .args(&missing))?;
        }
        return Ok(());
    }
    let interpreter = python_command(python)?;
    let commands = [
        "curl",
        "tar",
        "make",
        "cc",
        "svn",
        "dos2unix",
        "xa",
        "makeinfo",
        "pkg-config",
        &interpreter,
    ];
    let missing: Vec<_> = commands
        .into_iter()
        .filter(|c| {
            !std::process::Command::new("sh")
                .args(["-c", &format!("command -v {c}")])
                .stdout(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "missing tools (install them with your package manager): {}",
            missing.join(", ")
        ))
    }
}

/// `python@3.13` → `python3.13`, from brew on macOS and `PATH` elsewhere.
fn python_command(interpreter: &str) -> Result<String, String> {
    let version = interpreter
        .strip_prefix("python@")
        .ok_or("[python] interpreter must look like python@3.13")?;
    if cfg!(target_os = "macos") {
        let prefix = output(std::process::Command::new("brew").args(["--prefix", interpreter]))?;
        Ok(format!("{prefix}/bin/python{version}"))
    } else {
        Ok(format!("python{version}"))
    }
}

/// Exports the pinned testprogs subset into `cache` unless it is already
/// there, then verifies its tree hash.
pub(crate) fn fetch_testprogs(testprogs: &Testprogs, cache: &Path) -> Result<(), String> {
    let name = format!("vice-testprogs-r{}", testprogs.revision);
    let dir = cache.join(&name);
    if !dir.is_dir() {
        let partial = cache.join(format!("{name}.part"));
        if partial.exists() {
            std::fs::remove_dir_all(&partial).map_err(|e| e.to_string())?;
        }
        for path in &testprogs.paths {
            let target = partial.join(path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            run(std::process::Command::new("svn")
                .args(["export", "--quiet", "-r", &testprogs.revision.to_string()])
                .arg(format!("{}/{path}", testprogs.url))
                .arg(&target))?;
        }
        verify_tree(&name, &testprogs.tree_sha256, &partial)?;
        std::fs::rename(&partial, &dir).map_err(|e| e.to_string())?;
    }
    verify_tree(&name, &testprogs.tree_sha256, &dir)
}

/// Installs the pinned oracles (spec §4.2): sidplayfp and VICE under
/// `root/.tools/`, the VICE testprogs subset and fetched suites under
/// `root/.cache/`, and the T2 metrics venv.
///
/// Every tarball is verified against `verification/oracles.toml` before any
/// tool is installed or anything is extracted or built.
pub fn install(root: &Path) -> Result<(), String> {
    let pins = load(&root.join("verification/oracles.toml"))?;
    let tools = root.join(".tools");
    let src = tools.join("src");
    let cache = root.join(".cache");
    std::fs::create_dir_all(&src).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let lib_tarball = fetch(&pins.libsidplayfp, &src)?;
    let cli_tarball = fetch(&pins.sidplayfp, &src)?;
    let vice_tarball = fetch(&pins.vice, &src)?;

    ensure_tools(&pins.python.interpreter)?;
    fetch_testprogs(&pins.testprogs, &cache)?;
    fetch_suites(root)?;

    let prefix = tools.join(format!("sidplayfp-{}", pins.sidplayfp.version));
    if !prefix.join("bin/sidplayfp").is_file() {
        let prefix_arg = format!("--prefix={}", prefix.display());
        build(
            &lib_tarball,
            &src,
            &[
                &prefix_arg,
                "--disable-shared",
                "--without-gcrypt",
                "--without-exsid",
                "--without-usbsid",
            ],
            &[],
        )?;
        // PKG_CONFIG_LIBDIR replaces the default search path, so brew's
        // libsidplayfp 3.x can never be picked up.
        build(
            &cli_tarball,
            &src,
            &[&prefix_arg],
            &[("PKG_CONFIG_LIBDIR", prefix.join("lib/pkgconfig").into())],
        )?;
    }

    let vice = tools.join(format!("vice-{}", pins.vice.version));
    if !vice.join("bin/vsid").is_file() {
        let mut path = std::ffi::OsString::new();
        if cfg!(target_os = "macos") {
            // brew's texinfo (makeinfo) is keg-only
            path.push(output(
                std::process::Command::new("brew").args(["--prefix", "texinfo"]),
            )?);
            path.push("/bin:");
        }
        path.push(std::env::var_os("PATH").unwrap_or_default());
        build(
            &vice_tarball,
            &src,
            &[
                &format!("--prefix={}", vice.display()),
                "--enable-headlessui",
                "--without-fastsid",
                "--with-resid",
                "--disable-html-docs",
                "--disable-pdf-docs",
                "--without-pulse",
                "--without-alsa",
                "--without-png",
                "--without-libcurl",
                "--disable-hardsid",
                "--disable-realdevice",
            ],
            &[("PATH", path)],
        )?;
    }

    let config = tools.join("sidplayfp-config/sidplayfp");
    std::fs::create_dir_all(&config).map_err(|e| e.to_string())?;
    let rom = root.join("files/ROM");
    std::fs::write(
        config.join("sidplayfp.ini"),
        format!(
            "[SIDPlayfp]\nKernal Rom = {}\nBasic Rom = {}\nChargen Rom = {}\n",
            rom.join("kernal.901227-03.bin").display(),
            rom.join("basic.901226-01.bin").display(),
            rom.join("characters.901225-01.bin").display(),
        ),
    )
    .map_err(|e| e.to_string())?;

    let venv = tools.join("venv");
    if !venv.join("bin/python").is_file() {
        run(
            std::process::Command::new(python_command(&pins.python.interpreter)?)
                .args(["-m", "venv"])
                .arg(&venv),
        )?;
        run(std::process::Command::new(venv.join("bin/pip"))
            .args(["install", "--quiet"])
            .args(&pins.python.packages))?;
    }
    Ok(())
}
