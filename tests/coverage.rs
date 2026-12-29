use std::fs;
use std::path::PathBuf;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn roadmap_headings() -> Vec<String> {
    let path = crate_dir().join("..").join("Azure-Spring-Microservices-Roadmap.md");
    let text = fs::read_to_string(&path).expect("read frozen roadmap");
    text.lines()
        .filter_map(|line| line.strip_prefix("### "))
        .map(|s| s.trim().to_string())
        .filter(|s| s.starts_with("Lesson "))
        .collect()
}

#[test]
fn every_roadmap_lesson_has_a_file() {
    let headings = roadmap_headings();
    assert!(
        headings.len() >= 60,
        "expected the full roadmap lesson list, got {}",
        headings.len()
    );

    let content = crate_dir().join("content");
    let mut found = Vec::new();
    for phase in 0..=10 {
        let dir = content.join(format!("phase-{phase:02}"));
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|s| s.to_str()) != Some("toml") {
                continue;
            }
            let raw = fs::read_to_string(&path).unwrap();
            let value: toml::Value = toml::from_str(&raw).unwrap();
            let heading = value
                .get("roadmap_heading")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            found.push(heading);
        }
    }

    let missing: Vec<_> = headings
        .iter()
        .filter(|h| !found.iter().any(|f| f == *h))
        .cloned()
        .collect();
    assert!(
        missing.is_empty(),
        "lessons missing from azure-coach content: {missing:?}"
    );
}

#[test]
fn roadmap_code_blocks_appear_in_lessons() {
    let path = crate_dir().join("..").join("Azure-Spring-Microservices-Roadmap.md");
    let text = fs::read_to_string(&path).expect("read frozen roadmap");
    let mut current = String::new();
    let mut blocks: Vec<(String, String)> = Vec::new();
    let mut in_block = false;
    let mut lang = String::new();
    let mut buf = String::new();
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("### ") {
            current = heading.trim().to_string();
            continue;
        }
        if !in_block {
            if let Some(rest) = line.strip_prefix("```") {
                let tag = rest.trim();
                if matches!(
                    tag,
                    "powershell" | "bash" | "sql" | "yaml" | "dockerfile" | "kusto"
                ) && current.starts_with("Lesson ")
                {
                    in_block = true;
                    lang = tag.to_string();
                    buf.clear();
                }
            }
            continue;
        }
        if line.starts_with("```") {
            in_block = false;
            blocks.push((current.clone(), buf.clone()));
            let _ = lang;
            continue;
        }
        buf.push_str(line);
        buf.push('\n');
    }

    let content = crate_dir().join("content");
    let mut hay_by_heading = std::collections::HashMap::new();
    for phase in 0..=10 {
        let dir = content.join(format!("phase-{phase:02}"));
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&dir).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().and_then(|s| s.to_str()) != Some("toml") {
                continue;
            }
            let raw = fs::read_to_string(&p).unwrap();
            let value: toml::Value = toml::from_str(&raw).unwrap();
            let heading = value
                .get("roadmap_heading")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut hay = raw.clone();
            if let Some(steps) = value.get("steps").and_then(|s| s.as_array()) {
                for step in steps {
                    for key in ["command", "body", "hint", "pass2_body", "pass3_body"] {
                        if let Some(text) = step.get(key).and_then(|v| v.as_str()) {
                            hay.push('\n');
                            hay.push_str(text);
                        }
                    }
                }
            }
            hay_by_heading.insert(heading, hay);
        }
    }

    let mut missing = Vec::new();
    for (heading, block) in blocks {
        let hay = hay_by_heading.get(&heading).cloned().unwrap_or_default();
        let needle = block
            .lines()
            .map(str::trim)
            .find(|l| {
                !l.is_empty()
                    && !l.starts_with('#')
                    && (l.starts_with("az ")
                        || l.starts_with("kubectl ")
                        || l.starts_with("helm ")
                        || l.starts_with("docker ")
                        || l.starts_with("nslookup")
                        || l.starts_with("SELECT")
                        || l.starts_with('$')
                        || l.starts_with("ssh ")
                        || l.starts_with("curl ")
                        || l.starts_with("apiVersion")
                        || l.starts_with("FROM ")
                        || l.starts_with("requests")
                        || l.starts_with("dependencies")
                        || l.starts_with("ContainerLogV2")
                        || l.starts_with("trigger:")
                        || l.starts_with("- stage:")
                        || l.starts_with("spring:")
                        || l.starts_with("COPY ")
                        || l.starts_with("SET ")
                        || l.starts_with("hostname"))
            })
            .unwrap_or("");
        if needle.is_empty() {
            continue;
        }
        let compact_hay = hay.replace(' ', "");
        let compact_needle = needle.replace(' ', "");
        if !hay.contains(needle) && !compact_hay.contains(&compact_needle) {
            missing.push(format!("{heading}: {needle}"));
        }
    }
    assert!(
        missing.is_empty(),
        "roadmap commands missing from azure-coach lessons: {missing:?}"
    );
}

#[test]
fn hands_on_steps_show_the_command_unless_portal() {
    let portal_ok = [
        ("0.6", "Portal: credit, cost, budgets"),
        ("7.1", "Boards in the browser"),
        ("7.2", "Branch policies"),
        ("7.2", "Push straight to main"),
        ("7.3", "Project settings > Service connections"),
        ("7.5", "Prod pauses"),
    ];
    let content = crate_dir().join("content");
    let mut missing = Vec::new();
    for phase in 0..=10 {
        let dir = content.join(format!("phase-{phase:02}"));
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|s| s.to_str()) != Some("toml") {
                continue;
            }
            let raw = fs::read_to_string(&path).unwrap();
            let value: toml::Value = toml::from_str(&raw).unwrap();
            let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let Some(steps) = value.get("steps").and_then(|s| s.as_array()) else {
                continue;
            };
            for step in steps {
                let kind = step.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                if !matches!(kind, "lab" | "break" | "look") {
                    continue;
                }
                let title = step.get("title").and_then(|v| v.as_str()).unwrap_or("");
                let command = step
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if command.is_empty() && !portal_ok.iter().any(|(lid, t)| *lid == id && *t == title)
                {
                    missing.push(format!("{id} [{kind}] {title}"));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "hands-on steps missing a command: {missing:?}"
    );
}

#[test]
fn content_loads() {
    let course = azure_coach_load();
    assert!(!course.is_empty());
}

fn azure_coach_load() -> Vec<String> {
    // Integration tests cannot import the binary crate modules unless we use a lib.
    // Load TOML ids directly.
    let content = crate_dir().join("content");
    let mut ids = Vec::new();
    for phase in 0..=10 {
        let dir = content.join(format!("phase-{phase:02}"));
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|s| s.to_str()) != Some("toml") {
                continue;
            }
            let raw = fs::read_to_string(&path).unwrap();
            let value: toml::Value = toml::from_str(&raw).unwrap();
            ids.push(value.get("id").unwrap().as_str().unwrap().to_string());
        }
    }
    ids
}
