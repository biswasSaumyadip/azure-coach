/// Coach a pasted command and its PowerShell output. The app never reads the terminal.
pub fn coach_paste(paste: &str, expected_command: &str, fail_hint: &str) -> Vec<String> {
    let text = paste.trim();
    if text.is_empty() {
        return vec!["Paste the command you ran and what PowerShell printed.".into()];
    }
    let lower = text.to_ascii_lowercase();
    let mut notes = Vec::new();

    if looks_like_bash_assignment(text) {
        notes.push(
            "That looks like bash. In PowerShell a variable needs a dollar sign, for example $LOCATION = \"centralindia\"."
                .into(),
        );
    }
    if contains_bare_location(text) {
        notes.push(
            "Azure saw the word LOCATION, not your region. Pass -l $LOCATION after you set $LOCATION = \"centralindia\"."
                .into(),
        );
    }
    if lower.contains("bad_name") || lower.contains("invalid name") || lower.contains("account name is invalid")
    {
        notes.push(
            "Storage account names are lowercase letters and numbers only, 3 to 24 characters, and globally unique."
                .into(),
        );
    }
    if lower.contains("skunotavailable") || lower.contains("sku not available") {
        notes.push(
            "That SKU is blocked in this region. Run the SKU helper and pick an available 2-vCPU x64 size. Do not hardcode Standard_B1s."
                .into(),
        );
    }
    if lower.contains("authorizationpermissionmismatch")
        || lower.contains("this request is not authorized")
        || (lower.contains("403") && lower.contains("blob"))
    {
        notes.push(
            "A 403 on blobs is usually the data plane. Owner can manage the account and still fail to read blobs. Use --auth-mode login and the Storage Blob Data role."
                .into(),
        );
    }
    if mentions_blob_without_login(text) {
        notes.push(
            "This blob command did not pass --auth-mode login, so the CLI can fall back to the account key and skip RBAC."
                .into(),
        );
    }
    if lower.contains("locationnotavailableforresourcegroup") {
        notes.push(
            "That region cannot hold a resource group on this subscription. Pick a region from az account list-locations."
                .into(),
        );
    }
    if lower.contains("requestdisallowedbypolicy") || lower.contains("allowed resource deployment regions")
    {
        notes.push(
            "Student policy blocked that region for the resource. Use a region from the Allowed resource deployment regions list, usually centralindia."
                .into(),
        );
    }
    if lower.contains("publicaccesnotallowed")
        || lower.contains("public network access is disabled")
        || (lower.contains("mysql") && lower.contains("ssl") && (lower.contains("disabled") || lower.contains("required")))
    {
        notes.push(
            "Azure MySQL refused the connection. Keep TLS on, and check the firewall rule for your current public IP."
                .into(),
        );
    }
    if text.contains("\\\n") || text.contains(" \\\r\n") {
        notes.push(
            "A trailing backslash is bash. In PowerShell, continue a line with a backtick ` and no space after it."
                .into(),
        );
    }
    if lower.contains("curl ") && !lower.contains("curl.exe") && cfg!(windows) {
        notes.push(
            "In Windows PowerShell, curl is an alias. Use curl.exe when you mean the real curl program."
                .into(),
        );
    }
    let failed = looks_like_error(&lower, expected_command);
    if !fail_hint.is_empty() && failed {
        notes.push(fail_hint.to_string());
    }
    if notes.is_empty() {
        if failed {
            notes.push(
                "PowerShell printed an error. Read the first Azure error line. That failure is often the lesson."
                    .into(),
            );
        } else if !expected_command.is_empty() && command_shape_matches(text, expected_command) {
            notes.push(
                "That command matches this step. Read the output, then click check so Azure Coach can look at the live resource."
                    .into(),
            );
        } else {
            notes.push(
                "No known trap in that paste. If the mission is done, click check. Extra commands while you poke around are fine."
                    .into(),
            );
        }
    }
    notes
}

fn looks_like_bash_assignment(text: &str) -> bool {
    text.lines().any(|line| {
        let t = line.trim();
        (t.starts_with("LOCATION=")
            || t.starts_with("RG=")
            || t.starts_with("ST=")
            || t.starts_with("export LOCATION")
            || t.starts_with("export RG"))
            && !t.contains('$')
    })
}

fn contains_bare_location(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    (upper.contains("-L LOCATION") || upper.contains("--LOCATION LOCATION") || upper.contains("-L \"LOCATION\""))
        && !text.contains("$LOCATION")
}

fn mentions_blob_without_login(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let blob = lower.contains("az storage blob") || lower.contains("az storage container");
    blob && !lower.contains("--auth-mode login") && !lower.contains("authorizationpermissionmismatch")
}

/// `lower` is the lowercased paste. Lines that repeat the step's own command are skipped.
fn looks_like_error(lower: &str, expected_command: &str) -> bool {
    let expected = expected_command.to_ascii_lowercase();
    let own_lines: Vec<&str> = expected
        .lines()
        .map(str::trim)
        .filter(|l| l.len() > 3)
        .collect();
    lower
        .lines()
        .map(str::trim)
        .filter(|line| !own_lines.iter().any(|own| line.ends_with(own)))
        .flat_map(|line| line.split(','))
        .any(part_is_error)
}

/// One output line, or one property of compact JSON.
fn part_is_error(part: &str) -> bool {
    let part = part.trim().trim_start_matches(['{', '[', ' ']);
    let Some((key, value)) = part.strip_prefix('"').and_then(|rest| rest.split_once("\":")) else {
        return has_error_word(part);
    };
    let value = value.trim();
    let empty = value.starts_with("{}")
        || value.starts_with("[]")
        || matches!(
            value.trim_end_matches(['}', ']', ' ']),
            "" | "null" | "\"\"" | "0" | "false"
        );
    !empty && (matches!(key, "error" | "errors") || has_error_word(value))
}

fn has_error_word(text: &str) -> bool {
    [
        "error",
        "exception",
        "failed",
        "not found",
        "could not be found",
        "not recognized",
        "denied",
        "unauthorized",
    ]
    .iter()
    .any(|word| text.contains(word))
}

fn command_shape_matches(paste: &str, expected: &str) -> bool {
    let needle = expected
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("az ") || l.starts_with("kubectl ") || l.starts_with("docker ") || l.starts_with("helm "))
        .unwrap_or("");
    if needle.is_empty() {
        return false;
    }
    let head: String = needle.split_whitespace().take(3).collect::<Vec<_>>().join(" ");
    paste.to_ascii_lowercase().contains(&head.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_bash_location() {
        let notes = coach_paste("LOCATION=centralindia", "", "");
        assert!(notes.iter().any(|n| n.contains("PowerShell")));
    }

    #[test]
    fn catches_bare_location_flag() {
        let notes = coach_paste("az storage account create -n sttrap -g rg -l LOCATION --sku Standard_LRS", "", "");
        assert!(notes.iter().any(|n| n.contains("$LOCATION")));
    }

    #[test]
    fn catches_blob_without_login() {
        let notes = coach_paste("az storage blob list --account-name st -c demo -o table", "", "");
        assert!(notes.iter().any(|n| n.contains("--auth-mode login")));
    }

    #[test]
    fn catches_sku() {
        let notes = coach_paste("SkuNotAvailable: Standard_B1s", "", "");
        assert!(notes.iter().any(|n| n.contains("SKU helper")));
    }

    const GROUP: &str = "az group create -n $RG -l $LOCATION";

    #[test]
    fn failed_command_is_not_approved() {
        for output in [
            "ERROR: (AuthorizationFailed) The client does not have authorization.",
            "(ResourceGroupNotFound) Resource group 'rg' could not be found.",
            "az : The term 'az' is not recognized as a name of a cmdlet",
            "{\n  \"error\": {\n    \"code\": \"Conflict\"\n  }\n}",
            "{\"error\":{\"code\":\"Conflict\"}}",
            "  \"provisioningState\": \"Failed\",",
        ] {
            let notes = coach_paste(&format!("PS C:\\> {GROUP}\n{output}"), GROUP, "");
            assert!(notes.iter().any(|n| n.contains("printed an error")), "{output}: {notes:?}");
        }
    }

    #[test]
    fn success_with_empty_error_fields_is_approved() {
        for output in [
            "{\n  \"error\": null,\n  \"provisioningState\": \"Succeeded\"\n}",
            "{\"name\":\"rg\",\"error\":null}",
            "{\"errors\": [], \"failedCount\": 0}",
        ] {
            let notes = coach_paste(&format!("{GROUP}\n{output}"), GROUP, "hint");
            assert!(notes.iter().any(|n| n.contains("matches this step")), "{output}: {notes:?}");
        }
    }

    #[test]
    fn error_words_inside_the_command_itself_are_ignored() {
        let command = "az monitor activity-log list --query \"[?level=='Error']\"";
        let notes = coach_paste(&format!("PS C:\\> {command}\n[]"), command, "");
        assert!(notes.iter().any(|n| n.contains("matches this step")), "{notes:?}");
    }
}
