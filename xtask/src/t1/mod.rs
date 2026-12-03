//! T1: CPU suites run in-process against `sidra-cpu`, and the Lorenz suite against
//! `sidra-machine` (spec §4).

pub mod dormann;
pub mod lorenz;
pub mod nestest;

use std::path::Path;

/// Runs every in-scope Dormann suite from `verification/suites.toml`, nestest and the Lorenz
/// suite, and reports one line per suite or program, excluded ones included. The flag is false when any suite failed.
pub fn run(root: &Path) -> Result<(Vec<String>, bool), String> {
    let suites = crate::read_toml(&root.join("verification/suites.toml"))?;
    let dormann = suites
        .get("dormann")
        .and_then(|d| d.as_table())
        .ok_or("suites.toml: missing [dormann]")?;
    let dir = root.join(
        dormann
            .get("path")
            .and_then(|p| p.as_str())
            .ok_or("suites.toml: missing dormann.path")?,
    );
    let empty = toml::Table::new();
    let nmos = dormann
        .get("nmos_traps")
        .and_then(|n| n.as_table())
        .unwrap_or(&empty);
    let mut lines = Vec::new();
    let mut ok = true;
    for name in dormann
        .get("in_scope")
        .and_then(|s| s.as_array())
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str())
    {
        let traps: Vec<u16> = nmos
            .get(name)
            .and_then(|t| t.as_array())
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_integer().and_then(|t| u16::try_from(t).ok()))
            .collect();
        let result = dormann::check(&dir, name, &traps).unwrap_or_else(|err| {
            ok = false;
            err
        });
        lines.push(format!("verify t1: dormann {name}: {result}"));
    }
    for (name, reason) in dormann
        .get("excluded")
        .and_then(|e| e.as_table())
        .into_iter()
        .flatten()
    {
        let reason = reason.as_str().unwrap_or_default();
        lines.push(format!("verify t1: dormann {name}: excluded ({reason})"));
    }
    let nestest = nestest::check(root).unwrap_or_else(|e| {
        ok = false;
        e
    });
    lines.push(format!("verify t1: nestest: {nestest}"));
    let (lorenz, passed) =
        lorenz::check(root).unwrap_or_else(|e| (vec![format!("verify t1: lorenz: {e}")], false));
    lines.extend(lorenz);
    Ok((lines, ok && passed))
}
