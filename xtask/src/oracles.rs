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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Oracles {
    pub sidplayfp: Artifact,
    pub libsidplayfp: Artifact,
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

/// Parses `oracles.toml`.
pub fn load(path: &Path) -> Result<Oracles, String> {
    let doc = crate::read_toml(path)?;
    let python = section(&doc, "python")?;
    let packages = python
        .get("packages")
        .and_then(toml::Value::as_array)
        .ok_or("[python] is missing `packages`")?
        .iter()
        .map(|p| {
            p.as_str()
                .map(str::to_owned)
                .ok_or("[python] packages must be strings")
        })
        .collect::<Result<_, _>>()?;
    Ok(Oracles {
        sidplayfp: artifact(&doc, "sidplayfp")?,
        libsidplayfp: artifact(&doc, "libsidplayfp")?,
        python: Python {
            interpreter: string(python, "python", "interpreter")?,
            packages,
        },
    })
}

/// Fails unless `file`'s SHA-256 equals the pinned one.
pub fn verify_artifact(artifact: &Artifact, file: &Path) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let actual: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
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

/// Downloads `artifact` into `src` unless it is already there, then verifies it.
fn fetch(artifact: &Artifact, src: &Path) -> Result<std::path::PathBuf, String> {
    let tarball = src.join(format!("{}-{}.tar.gz", artifact.name, artifact.version));
    if !tarball.is_file() {
        let partial = tarball.with_extension("part");
        run(std::process::Command::new("curl")
            .args(["-fsSL", "-o"])
            .arg(&partial)
            .arg(&artifact.url))?;
        std::fs::rename(&partial, &tarball).map_err(|e| e.to_string())?;
    }
    verify_artifact(artifact, &tarball)?;
    Ok(tarball)
}

/// Extracts a verified tarball and runs `./configure && make && make install`.
fn build(
    tarball: &Path,
    src: &Path,
    configure: &[&str],
    env: &[(&str, &Path)],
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
    let mut configure_cmd = std::process::Command::new("./configure");
    configure_cmd.args(configure).current_dir(&dir);
    for (key, value) in env {
        configure_cmd.env(key, value);
    }
    run(&mut configure_cmd)?;
    run(std::process::Command::new("make")
        .arg(format!("-j{jobs}"))
        .current_dir(&dir))?;
    run(std::process::Command::new("make")
        .arg("install")
        .current_dir(&dir))
}

/// Installs the pinned T2 oracles under `root/.tools/` (spec §4.2).
///
/// Every tarball is verified against `verification/oracles.toml` before
/// anything is extracted, installed or built.
pub fn install(root: &Path) -> Result<(), String> {
    let pins = load(&root.join("verification/oracles.toml"))?;
    let tools = root.join(".tools");
    let src = tools.join("src");
    std::fs::create_dir_all(&src).map_err(|e| e.to_string())?;
    let lib_tarball = fetch(&pins.libsidplayfp, &src)?;
    let cli_tarball = fetch(&pins.sidplayfp, &src)?;

    // VICE stays a brew install until backlog issue 05 pins its tarball.
    run(std::process::Command::new("brew").args([
        "install",
        "--quiet",
        "vice",
        "pkg-config",
        &pins.python.interpreter,
    ]))?;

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
            &[("PKG_CONFIG_LIBDIR", &prefix.join("lib/pkgconfig"))],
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
        let version = pins
            .python
            .interpreter
            .strip_prefix("python@")
            .ok_or("[python] interpreter must look like python@3.13")?;
        let output = std::process::Command::new("brew")
            .args(["--prefix", &pins.python.interpreter])
            .output()
            .map_err(|e| e.to_string())?;
        let brew_prefix = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        run(
            std::process::Command::new(format!("{brew_prefix}/bin/python{version}"))
                .args(["-m", "venv"])
                .arg(&venv),
        )?;
        run(std::process::Command::new(venv.join("bin/pip"))
            .args(["install", "--quiet"])
            .args(&pins.python.packages))?;
    }
    Ok(())
}
