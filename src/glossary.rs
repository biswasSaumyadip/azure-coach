use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Term {
    pub name: String,
    #[serde(default)]
    pub full_form: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub meaning: String,
    pub first_lesson: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GlossaryFile {
    #[serde(default)]
    pub terms: Vec<Term>,
}

impl Term {
    pub fn hover(&self) -> String {
        if self.full_form.is_empty() || self.full_form.eq_ignore_ascii_case(&self.name) {
            self.meaning.clone()
        } else {
            format!("{}: {}", self.full_form, self.meaning)
        }
    }
}

pub fn load_from(dir: &Path) -> Result<Vec<Term>, String> {
    let path = dir.join("glossary.toml");
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let file: GlossaryFile =
        toml::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
    if file.terms.is_empty() {
        return Err("glossary.toml has no terms".into());
    }
    Ok(file.terms)
}

pub fn save_to(dir: &Path, terms: &[Term]) -> Result<(), String> {
    let path = dir.join("glossary.toml");
    let file = GlossaryFile {
        terms: terms.to_vec(),
    };
    let body = toml::to_string_pretty(&file).map_err(|e| format!("glossary.toml: {e}"))?;
    let text = format!("# Course glossary. Admin mode writes this file.\n\n{body}");
    fs::write(&path, text).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

pub fn terms_in<'a>(terms: &'a [Term], text: &str) -> Vec<&'a Term> {
    let lower = text.to_ascii_lowercase();
    terms
        .iter()
        .filter(|term| matches_term(term, &lower))
        .collect()
}

pub fn search<'a>(terms: &'a [Term], query: &str) -> Vec<&'a Term> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return terms.iter().collect();
    }
    terms
        .iter()
        .filter(|term| {
            term.name.to_ascii_lowercase().contains(&q)
                || term.full_form.to_ascii_lowercase().contains(&q)
                || term.meaning.to_ascii_lowercase().contains(&q)
                || term.first_lesson.contains(&q)
                || term
                    .aliases
                    .iter()
                    .any(|alias| alias.to_ascii_lowercase().contains(&q))
        })
        .collect()
}

fn matches_term(term: &Term, lower_text: &str) -> bool {
    lower_text.contains(&term.name.to_ascii_lowercase())
        || term
            .aliases
            .iter()
            .any(|alias| lower_text.contains(&alias.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn terms() -> Vec<Term> {
        load_from(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content")).expect("glossary")
    }

    #[test]
    fn finds_vnet_in_lesson_text() {
        let terms = terms();
        let hits = terms_in(&terms, "Draw vnet-learn and the NSG on snet-app");
        assert!(hits.iter().any(|t| t.name == "VNet"));
        assert!(hits.iter().any(|t| t.name == "NSG"));
    }

    #[test]
    fn nsg_has_the_full_form() {
        let terms = terms();
        let nsg = terms.iter().find(|t| t.name == "NSG").expect("NSG");
        assert_eq!(nsg.full_form, "network security group");
        assert!(nsg.meaning.to_ascii_lowercase().contains("firewall")
            || nsg.meaning.to_ascii_lowercase().contains("rule"));
    }
}
