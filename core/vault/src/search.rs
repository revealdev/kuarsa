use super::Vault;
use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct Hit<'a> {
    pub path: &'a str,
    pub line: usize,
    pub excerpt: String,
}

// Prefer exact stems, then contiguous matches, then tight subsequences.
fn score(name: &str, needle: &str) -> Option<usize> {
    let stem = name.strip_suffix(".md").unwrap_or(name);
    let file = stem.rsplit('/').next()?;
    if file == needle {
        return Some(0);
    }
    if file.starts_with(needle) {
        return Some(1);
    }
    if name.contains(needle) {
        return Some(2);
    }
    let mut rest = name;
    let mut gaps = 0;
    for c in needle.chars() {
        let offset = rest.find(c)?;
        gaps += offset;
        rest = &rest[offset + c.len_utf8()..];
    }
    Some(3 + gaps)
}

impl Vault {
    pub fn search(&self, query: &str, content: bool) -> Vec<Hit<'_>> {
        const LIMIT: usize = 100;
        let needle = query.trim().to_lowercase();
        if !content || needle.is_empty() {
            let mut matches: Vec<_> = self
                .notes
                .iter()
                .filter_map(|(path, doc)| Some((score(&doc.name, &needle)?, path.as_str())))
                .collect();
            if matches.len() > LIMIT {
                matches.select_nth_unstable(LIMIT);
                matches.truncate(LIMIT);
            }
            matches.sort_unstable();
            return matches
                .into_iter()
                .map(|(_, path)| Hit {
                    path,
                    line: 0,
                    excerpt: String::new(),
                })
                .collect();
        }
        let mut hits = Vec::new();
        let pattern = needle.as_str();
        for (path, doc) in &self.notes {
            if !doc.folded.contains(pattern) {
                continue;
            }
            for (line, (source, folded)) in doc.text.lines().zip(doc.folded.lines()).enumerate() {
                if let Some(pos) = folded.find(pattern) {
                    let skip = folded[..pos].chars().count().saturating_sub(36);
                    hits.push(Hit {
                        path,
                        line: line + 1,
                        excerpt: source.chars().skip(skip).take(128).collect(),
                    });
                    if hits.len() == LIMIT {
                        return hits;
                    }
                }
            }
        }
        hits
    }
}

#[test]
fn ranked_and_live() -> std::io::Result<()> {
    let root = tempfile::tempdir()?;
    let mut vault = Vault::open(root.path())?;
    vault.create("Air.md", false, "sky\nÉtoile")?;
    vault.create("Airport.md", false, "")?;
    assert_eq!(vault.search("AIR", false)[0].path, "Air.md");
    assert_eq!(vault.search("apt", false)[0].path, "Airport.md");
    assert_eq!(vault.search("éto", true)[0].line, 2);
    vault.save("Air.md", "sky")?;
    assert!(vault.search("éto", true).is_empty());
    Ok(())
}

#[test]
fn large_vault_queries() {
    use std::time::Instant;

    let mut v = Vault::default();
    let body = "An ordinary line in a field journal.\n".repeat(28);
    for n in 0..10_000 {
        let name = format!("Journal/Walk-{n:04}.md");
        v.index(&name, format!("{body}trail {n:04}"));
    }
    let now = Instant::now();
    let files = v.search("wk9999", false);
    let fuzzy = now.elapsed();
    assert_eq!(files[0].path, "Journal/Walk-9999.md");
    let now = Instant::now();
    let matches = v.search("trail 9999", true);
    let content = now.elapsed();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].line, 29);
    assert_eq!(v.search("ordinary", true).len(), 100);
    println!("10k warm index: fuzzy {fuzzy:?}, full text {content:?}");
}
