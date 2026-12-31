use crate::model::{Course, Lesson};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabVar {
    pub name: String,
    pub meaning: &'static str,
}

pub fn meaning_for(name: &str) -> &'static str {
    match name {
        "LOCATION" => "Student region, usually centralindia. Never pass the bare word LOCATION.",
        "RG" => "The lab resource group for this phase.",
        "RG_SHARED" => "rg-shared-acr. Keep this group until the capstone.",
        "ME" => "Your signed-in user object id.",
        "ST" => "The storage account name for this lab.",
        "ST_ID" => "The storage account ARM id, used as a role scope.",
        "KV" => "The Key Vault name.",
        "KV_ID" => "The Key Vault ARM id.",
        "AC" => "The App Configuration store name.",
        "AC_ID" => "The App Configuration ARM id.",
        "SKU" => "An available VM size from the SKU helper. Do not hardcode Standard_B1s.",
        "NODE_SKU" => "An available 2-vCPU x64 size for the AKS node.",
        "VMIP" => "The VM public IP used for SSH.",
        "MYIP" => "Your current public IP, used in NSG and MySQL firewall rules.",
        "SERVER" => "The MySQL Flexible Server name.",
        "ACR" => "The Azure Container Registry name from Phase 5.",
        "LAW_ID" => "The Log Analytics workspace resource id.",
        "AI_CONN" => "The Application Insights connection string.",
        "MC_RG" => "The AKS-managed node resource group. Do not hand-edit it.",
        "AKS_OIDC" => "The AKS OIDC issuer URL.",
        "TENANT_ID" => "The Entra tenant id.",
        "CLIENT_ID" => "The managed identity client id.",
        "PRINCIPAL_ID" => "The managed identity principal id, used as the RBAC assignee.",
        "SB" => "The Service Bus namespace name.",
        "SB_ID" => "The Service Bus namespace ARM id.",
        "GROUP" => "The optional Entra group id.",
        "RG_ID" => "The resource group ARM id.",
        "OUTBOUND_IP" => "The AKS outbound public IP for the MySQL firewall.",
        "OUTBOUND_IP_ID" => "The AKS outbound public IP resource id.",
        _ => "A PowerShell variable for this lab. Set it in the same window you run the commands.",
    }
}

pub fn vars_for_lesson(lesson: &Lesson) -> Vec<LabVar> {
    let mut names = Vec::new();
    for step in &lesson.steps {
        collect_vars(&step.command, &mut names);
        collect_vars(&step.body, &mut names);
        collect_vars(&step.hint, &mut names);
    }
    names
        .into_iter()
        .map(|name| LabVar {
            meaning: meaning_for(&name),
            name,
        })
        .collect()
}

const SHORT_LIVED: &[&str] = &["TOKEN", "SAS", "EXPIRY", "RESTORE_TIME"];

/// PowerShell the learner can paste to restore this lesson's variables.
/// Read-only: lookups and saved assignments, never create, change or delete.
pub fn restore_script(course: &Course, lesson_id: &str, step: usize) -> String {
    let Some(lesson_idx) = course.lesson_index(lesson_id) else {
        return String::new();
    };
    let lesson = &course.lessons[lesson_idx];
    let mut needed: Vec<String> = vars_for_lesson(lesson)
        .into_iter()
        .map(|var| var.name)
        .filter(|name| !SHORT_LIVED.contains(&name.as_str()))
        .collect();
    let mut i = 0;
    while i < needed.len() {
        let name = needed[i].clone();
        if let Some(assign) = latest_assignment(course, lesson_idx, step, &name) {
            for dep in assignment_deps(&name, &assign.rhs) {
                if !SHORT_LIVED.contains(&dep.as_str()) && !needed.iter().any(|n| n == &dep) {
                    needed.push(dep);
                }
            }
        }
        i += 1;
    }

    let ordered = dependency_order(course, lesson_idx, step, &needed);
    let mut lines = Vec::new();
    let mut saw_myip = false;
    for name in ordered {
        let Some(assign) = latest_assignment(course, lesson_idx, step, &name) else {
            continue;
        };
        if let Some(line) = convert_assignment(&name, &assign.rhs) {
            if name == "MYIP" {
                saw_myip = true;
            }
            lines.push(line);
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    let mut script = String::from("# Restore lab variables. This script only reads.\n");
    script.push_str(&lines.join("\n"));
    if saw_myip {
        script.push_str(
            "\n# If $MYIP changed, revise the NSG or firewall rule that uses your old IP.",
        );
    }
    script
}

/// Lessons whose restored `$RG` comes from another phase. Empty when every restore stays in phase.
#[cfg(test)]
pub fn foreign_rg_restores(course: &Course) -> Vec<String> {
    let mut notes = Vec::new();
    for lesson in &course.lessons {
        for step in 0..lesson.steps.len() {
            let script = restore_script(course, &lesson.id, step);
            let Some(rg) = restored_rg(&script) else {
                continue;
            };
            if rg_belongs_to_phase(&rg, lesson.phase) {
                continue;
            }
            notes.push(format!(
                "Lesson {} step {}: restores $RG = \"{rg}\" while this lesson is phase {}",
                lesson.id,
                step + 1,
                lesson.phase
            ));
        }
    }
    notes.sort();
    notes.dedup();
    notes
}

struct Assignment {
    rhs: String,
}

fn latest_assignment(
    course: &Course,
    lesson_idx: usize,
    step: usize,
    name: &str,
) -> Option<Assignment> {
    let lesson = &course.lessons[lesson_idx];
    if let Some(found) = last_assignment_in_steps(&lesson.steps[..step.min(lesson.steps.len())], name)
    {
        return Some(found);
    }
    // Assigned later in this lesson: leave it out, even if an earlier lesson set it.
    if last_assignment_in_steps(&lesson.steps, name).is_some() {
        return None;
    }
    for earlier in course.lessons[..lesson_idx].iter().rev() {
        if let Some(found) = last_assignment_in_steps(&earlier.steps, name) {
            return Some(found);
        }
    }
    None
}

fn last_assignment_in_steps(steps: &[crate::model::Step], name: &str) -> Option<Assignment> {
    let mut found = None;
    for step in steps {
        for line in logical_lines(&step.command) {
            if let Some(rhs) = assignment_rhs(&line, name) {
                found = Some(Assignment { rhs });
            }
        }
    }
    found
}

fn logical_lines(command: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for line in command.lines() {
        let trimmed = line.trim_end();
        if let Some(stripped) = trimmed.strip_suffix('`') {
            current.push_str(stripped.trim_end());
            current.push(' ');
        } else {
            current.push_str(trimmed);
            lines.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn assignment_rhs(line: &str, name: &str) -> Option<String> {
    let trimmed = line.trim();
    let prefix = format!("${name}");
    let rest = trimmed.strip_prefix(&prefix)?;
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('=')?;
    Some(rest.trim().to_string())
}

fn assignment_deps(name: &str, rhs: &str) -> Vec<String> {
    let mut deps = vars_in(rhs);
    if rhs.contains("Get-Random") {
        match name {
            "ACR" => deps.push("RG_SHARED".into()),
            "ST" | "KV" | "AC" | "SB" | "SERVER" => deps.push("RG".into()),
            _ => {}
        }
    }
    deps.retain(|dep| dep != name);
    deps
}

fn vars_in(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    collect_vars(text, &mut names);
    names
}

fn dependency_order(course: &Course, lesson_idx: usize, step: usize, names: &[String]) -> Vec<String> {
    let mut remaining: Vec<String> = names.to_vec();
    let mut ordered = Vec::new();
    while !remaining.is_empty() {
        let ready = remaining.iter().position(|name| {
            let deps = latest_assignment(course, lesson_idx, step, name)
                .map(|assign| assignment_deps(name, &assign.rhs))
                .unwrap_or_default();
            deps.iter()
                .all(|dep| !remaining.iter().any(|n| n == dep) || ordered.iter().any(|n| n == dep))
        });
        match ready {
            Some(index) => ordered.push(remaining.remove(index)),
            None => {
                ordered.append(&mut remaining);
            }
        }
    }
    ordered
}

fn convert_assignment(name: &str, rhs: &str) -> Option<String> {
    if SHORT_LIVED.contains(&name) {
        return None;
    }
    if rhs.contains("Get-Random") {
        return random_lookup(name, rhs);
    }
    if is_placeholder(rhs) {
        return Some(format!(
            "# Choose ${name} yourself. The lesson left a placeholder here."
        ));
    }
    if name == "MYIP" || is_fixed_text(rhs) || is_readonly_lookup(rhs) {
        return Some(format!("${name} = {rhs}"));
    }
    Some(format!(
        "# Restore ${name} yourself. Azure Coach will not copy this value."
    ))
}

fn is_placeholder(rhs: &str) -> bool {
    rhs.contains('<') && rhs.contains('>')
}

fn is_fixed_text(rhs: &str) -> bool {
    let text = rhs.trim();
    (text.starts_with('"') && text.ends_with('"') && !text.contains('$') && !text.contains("Get-Random"))
        || (text.starts_with('\'') && text.ends_with('\'') && !text.contains('$'))
}

fn is_readonly_lookup(rhs: &str) -> bool {
    let lower = rhs.to_ascii_lowercase();
    if lower.contains(" create")
        || lower.contains(" update")
        || lower.contains(" delete")
        || lower.contains(" set")
        || lower.contains(" assign")
        || lower.contains("get-random")
    {
        return false;
    }
    lower.contains("az ") && lower.contains(" show")
        || lower.contains("invoke-restmethod")
}

fn random_lookup(name: &str, rhs: &str) -> Option<String> {
    let prefix = random_prefix(rhs)?;
    let group = if name == "ACR" { "$RG_SHARED" } else { "$RG" };
    let list = match name {
        "ST" => format!("az storage account list -g {group} --query \"[].name\" -o tsv"),
        "KV" => format!("az keyvault list -g {group} --query \"[].name\" -o tsv"),
        "AC" => format!("az appconfig list -g {group} --query \"[].name\" -o tsv"),
        "SB" => format!("az servicebus namespace list -g {group} --query \"[].name\" -o tsv"),
        "SERVER" => format!("az mysql flexible-server list -g {group} --query \"[].name\" -o tsv"),
        "ACR" => format!("az acr list -g {group} --query \"[].name\" -o tsv"),
        _ => {
            return Some(format!(
                "# Restore ${name} yourself. The original value used Get-Random."
            ))
        }
    };
    let filter = if name == "SERVER" {
        format!("Where-Object {{ $_ -like \"{prefix}*\" -and $_ -notlike \"*-restored\" }}")
    } else {
        format!("Where-Object {{ $_ -like \"{prefix}*\" }}")
    };
    Some(format!(
        "${name} = {list} | {filter} | Select-Object -First 1"
    ))
}

fn random_prefix(rhs: &str) -> Option<String> {
    let start = rhs.find('"')?;
    let rest = &rhs[start + 1..];
    let end = rest.find('"')?;
    let literal = &rest[..end];
    let cut = literal.find("$(Get-Random")?;
    Some(literal[..cut].to_string())
}

#[cfg(test)]
fn restored_rg(script: &str) -> Option<String> {
    for line in script.lines() {
        if let Some(rhs) = assignment_rhs(line, "RG") {
            let value = rhs.trim().trim_matches('"').to_string();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

#[cfg(test)]
fn rg_belongs_to_phase(rg: &str, phase: u8) -> bool {
    match phase {
        0 => rg == "rg-p0-basics",
        1 => rg == "rg-p1-identity",
        2 => rg == "rg-p2-network",
        3 => rg == "rg-p3-data",
        4 => rg == "rg-p4-mysql",
        5 | 7 => false,
        6 | 8 => rg == "rg-p6-aks",
        9 => rg == "rg-p9-messaging",
        10 => rg == "rg-capstone",
        _ => false,
    }
}

fn collect_vars(text: &str, names: &mut Vec<String>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() {
                let c = bytes[end];
                if c.is_ascii_alphanumeric() || c == b'_' {
                    end += 1;
                } else {
                    break;
                }
            }
            if end > start {
                let name = &text[start..end];
                let lab_name = name.chars().any(|c| c.is_ascii_uppercase())
                    && name
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
                if lab_name && !names.iter().any(|n| n == name) {
                    names.push(name.to_string());
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Lesson, Step, StepKind};

    #[test]
    fn finds_powershell_vars_and_skips_automatic() {
        let lesson = Lesson {
            id: "2.2".into(),
            phase: 2,
            title: "t".into(),
            roadmap_heading: "h".into(),
            must_do: true,
            optional: false,
            xp: 40,
            steps: vec![Step {
                kind: StepKind::Lab,
                title: "lab".into(),
                body: String::new(),
                command: "$RG = \"rg-p2-network\"\n$MYIP = (Invoke-RestMethod https://api.ipify.org)\n$_.name".into(),
                help: Vec::new(),
                hint: String::new(),
                look_for: Vec::new(),
                check: String::new(),
                fail_hint: String::new(),
                explain: String::new(),
                depth: String::new(),
                stack: String::new(),
                question: String::new(),
                pass2_body: String::new(),
                pass3_body: String::new(),
                intentional_fail: false,
                links: Vec::new(),
            }],
        };
        let vars = vars_for_lesson(&lesson);
        assert!(vars.iter().any(|v| v.name == "RG"));
        assert!(vars.iter().any(|v| v.name == "MYIP"));
        assert!(!vars.iter().any(|v| v.name == "_"));
    }

    fn course() -> crate::model::Course {
        crate::content::load_course_from(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content"))
            .expect("load content")
    }

    fn nsg_step(course: &crate::model::Course) -> usize {
        course
            .lessons
            .iter()
            .find(|lesson| lesson.id == "2.2")
            .unwrap()
            .steps
            .iter()
            .position(|step| step.title.contains("NSG"))
            .unwrap()
    }

    #[test]
    fn lesson_2_2_at_the_nsg_step_restores_group_and_location() {
        let course = course();
        let script = restore_script(&course, "2.2", nsg_step(&course));
        assert!(script.contains("$RG = \"rg-p2-network\""), "{script}");
        assert!(script.contains("$LOCATION = \"centralindia\""), "{script}");
        assert!(!script.contains("$MYIP"), "{script}");
        assert!(!script.contains("Get-Random"), "{script}");
    }

    #[test]
    fn lesson_2_5_restores_storage_by_prefix_lookup() {
        let course = course();
        let script = restore_script(&course, "2.5", 0);
        assert!(
            script.contains("az storage account list -g $RG --query \"[].name\" -o tsv"),
            "{script}"
        );
        assert!(script.contains("stlazarop2*"), "{script}");
        assert!(!script.contains("Get-Random"), "{script}");
        let rg = script.find("$RG = ").expect("RG before ST lookup");
        let st = script.find("$ST = ").expect("ST lookup");
        assert!(rg < st, "{script}");
    }

    #[test]
    fn phase_6_restores_acr_from_the_shared_group() {
        let course = course();
        let lesson = course
            .lessons
            .iter()
            .find(|lesson| lesson.id.starts_with("6."))
            .unwrap();
        let script = restore_script(&course, &lesson.id, lesson.steps.len() - 1);
        assert!(script.contains("$RG_SHARED = \"rg-shared-acr\""), "{script}");
        assert!(
            script.contains("az acr list -g $RG_SHARED --query \"[].name\" -o tsv"),
            "{script}"
        );
        assert!(script.contains("acrlazaro*"), "{script}");
        let shared = script.find("$RG_SHARED = ").unwrap();
        let acr = script.find("$ACR = ").unwrap();
        assert!(shared < acr, "{script}");
    }

    #[test]
    fn restore_scripts_never_create_change_or_invent_random_names() {
        let course = course();
        for lesson in &course.lessons {
            for step in 0..lesson.steps.len() {
                let script = restore_script(&course, &lesson.id, step);
                let lower = script.to_ascii_lowercase();
                assert!(!lower.contains("get-random"), "{} step {step}: {script}", lesson.id);
                for word in [" create", " update", " delete", " set", " assign"] {
                    assert!(
                        !lower.contains(word),
                        "{} step {step} contains{word}: {script}",
                        lesson.id
                    );
                }
            }
        }
    }

    #[test]
    fn backtick_assignments_are_read_as_one_line() {
        let lines = logical_lines("$OUTBOUND_IP_ID = (az aks show -g rg-capstone -n aks-capstone `\n  --query id -o tsv).Trim()");
        assert_eq!(lines.len(), 1);
        assert!(assignment_rhs(&lines[0], "OUTBOUND_IP_ID")
            .unwrap()
            .contains("--query id"));
    }

    #[test]
    fn foreign_rg_restores_are_listed_for_review() {
        let notes = foreign_rg_restores(&course());
        for note in &notes {
            eprintln!("{note}");
        }
        assert!(
            notes.iter().all(|note| note.contains("restores $RG")),
            "{notes:?}"
        );
    }
}
