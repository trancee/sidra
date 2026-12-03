//! Provenance headers of the pinned format copies in `docs/`.

/// The first line of a pinned copy:
/// `Source: <url> (fetched YYYY-MM-DD; <version>). Normative for sidra.`
#[derive(Debug, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    pub fetched: String,
    pub version: String,
}

/// Parses the `Source:` header on the first line of `text`.
pub fn source(text: &str) -> Result<Source, String> {
    let line = text.lines().next().unwrap_or_default();
    let err = || format!("malformed Source header: {line:?}");
    let rest = line.strip_prefix("Source: ").ok_or_else(err)?;
    let (url, rest) = rest.split_once(" (fetched ").ok_or_else(err)?;
    let (fetched, rest) = rest.split_once("; ").ok_or_else(err)?;
    let version = rest
        .strip_suffix("). Normative for sidra.")
        .ok_or_else(err)?;
    let date = fetched.as_bytes();
    let is_date = date.len() == 10
        && date.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if url.is_empty() || version.is_empty() || !is_date {
        return Err(err());
    }
    Ok(Source {
        url: url.into(),
        fetched: fetched.into(),
        version: version.into(),
    })
}
