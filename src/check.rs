use std::process::Command;

/// Read-only Azure checks. Create, delete, update, and role writes are rejected.
pub fn run_check(check: &str) -> CheckResult {
    let check = check.trim();
    if check.is_empty() || check == "self" || check == "self_attest" {
        return CheckResult::pass("Marked done. You confirmed what you saw.");
    }
    match check {
        "logged_in" => logged_in(),
        "leftovers" => leftovers(),
        "policy_regions" => policy_regions(),
        other if other.starts_with("group_exists:") => {
            group_exists(other.trim_start_matches("group_exists:"))
        }
        other if other.starts_with("group_missing:") => {
            group_missing(other.trim_start_matches("group_missing:"))
        }
        other if other.starts_with("groups_missing:") => {
            groups_missing(other.trim_start_matches("groups_missing:"))
        }
        other if other.starts_with("group_has_resources:") => {
            group_has_resources(other.trim_start_matches("group_has_resources:"))
        }
        other if other.starts_with("lock_exists:") => {
            let rest = other.trim_start_matches("lock_exists:");
            let (rg, name) = split_pair(rest);
            lock_exists(rg, name)
        }
        other if other.starts_with("storage_in_group:") => {
            storage_in_group(other.trim_start_matches("storage_in_group:"))
        }
        other if other.starts_with("identity_exists:") => {
            let rest = other.trim_start_matches("identity_exists:");
            let (rg, name) = split_pair(rest);
            identity_exists(rg, name)
        }
        other if other.starts_with("vnet_exists:") => {
            let rest = other.trim_start_matches("vnet_exists:");
            let (rg, name) = split_pair(rest);
            named_resource(rg, "Microsoft.Network/virtualNetworks", name)
        }
        other if other.starts_with("vm_exists:") => {
            let rest = other.trim_start_matches("vm_exists:");
            let (rg, name) = split_pair(rest);
            named_resource(rg, "Microsoft.Compute/virtualMachines", name)
        }
        other if other.starts_with("aks_exists:") => {
            let rest = other.trim_start_matches("aks_exists:");
            let (rg, name) = split_pair(rest);
            named_resource(rg, "Microsoft.ContainerService/managedClusters", name)
        }
        other if other.starts_with("aks_power:") => {
            let rest = other.trim_start_matches("aks_power:");
            let (pair, want) = split_pair(rest);
            let (rg, name) = split_pair(pair);
            aks_power(rg, name, want)
        }
        other if other.starts_with("acr_in_group:") => {
            resource_type_in_group(
                other.trim_start_matches("acr_in_group:"),
                "Microsoft.ContainerRegistry/registries",
            )
        }
        other if other.starts_with("mysql_in_group:") => {
            resource_type_in_group(
                other.trim_start_matches("mysql_in_group:"),
                "Microsoft.DBforMySQL/flexibleServers",
            )
        }
        other if other.starts_with("keyvault_in_group:") => {
            resource_type_in_group(
                other.trim_start_matches("keyvault_in_group:"),
                "Microsoft.KeyVault/vaults",
            )
        }
        other if other.starts_with("pe_in_group:") => {
            resource_type_in_group(
                other.trim_start_matches("pe_in_group:"),
                "Microsoft.Network/privateEndpoints",
            )
        }
        other if other.starts_with("servicebus_in_group:") => {
            resource_type_in_group(
                other.trim_start_matches("servicebus_in_group:"),
                "Microsoft.ServiceBus/namespaces",
            )
        }
        other if other.starts_with("resource_type_in_group:") => {
            let rest = other.trim_start_matches("resource_type_in_group:");
            let (rg, ty) = split_pair(rest);
            resource_type_in_group(rg, ty)
        }
        _ => CheckResult::fail(
            "Unknown check",
            "This step uses a self-check. Confirm what you saw, then continue.",
        ),
    }
}

pub fn scan_leftovers() -> CheckResult {
    leftovers()
}

#[derive(Clone, Debug)]
pub struct CheckResult {
    pub ok: bool,
    pub title: String,
    pub detail: String,
}

impl CheckResult {
    fn pass(detail: impl Into<String>) -> Self {
        Self {
            ok: true,
            title: "Check passed".into(),
            detail: detail.into(),
        }
    }
    fn fail(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            ok: false,
            title: title.into(),
            detail: detail.into(),
        }
    }
}

fn split_pair(s: &str) -> (&str, &str) {
    match s.split_once(':') {
        Some((a, b)) => (a, b),
        None => (s, ""),
    }
}

fn logged_in() -> CheckResult {
    match az_json(&["account", "show", "-o", "json"]) {
        Ok(v) => {
            let user = v
                .pointer("/user/name")
                .and_then(|x| x.as_str())
                .unwrap_or("?");
            let sub = v.get("name").and_then(|x| x.as_str()).unwrap_or("?");
            let tenant = v.get("tenantId").and_then(|x| x.as_str()).unwrap_or("?");
            CheckResult::pass(format!(
                "Signed in as {user}. Subscription: {sub}. Tenant: {tenant}."
            ))
        }
        Err(e) => CheckResult::fail(
            "Not logged in",
            format!("Run az login in PowerShell, pick the student account, then check again.\n{e}"),
        ),
    }
}

fn group_exists(name: &str) -> CheckResult {
    match az_json(&["group", "show", "-n", name, "-o", "json"]) {
        Ok(v) => {
            let loc = v.get("location").and_then(|x| x.as_str()).unwrap_or("?");
            CheckResult::pass(format!("Resource group {name} exists in {loc}."))
        }
        Err(e) => CheckResult::fail(
            format!("{name} not found"),
            format!(
                "Create the group in this lesson, keep $RG set, and do not pass the word LOCATION.\n{e}"
            ),
        ),
    }
}

fn groups_missing(list: &str) -> CheckResult {
    let names: Vec<&str> = list.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    if names.is_empty() {
        return CheckResult::fail("No groups named", "This teardown check has no group names.");
    }
    let mut still = Vec::new();
    for name in names {
        match az_json(&["group", "show", "-n", name, "-o", "json"]) {
            Ok(_) => still.push(name.to_string()),
            Err(e) => {
                let lower = e.to_ascii_lowercase();
                if !(lower.contains("could not be found")
                    || lower.contains("resourcegroupnotfound")
                    || lower.contains("was not found"))
                {
                    return CheckResult::fail(
                        "Could not confirm teardown",
                        format!("Log in with az login, then check again.\n{e}"),
                    );
                }
            }
        }
    }
    if still.is_empty() {
        CheckResult::pass("Those lab groups are gone.")
    } else {
        CheckResult::fail(
            "Lab groups still exist",
            format!(
                "Delete these yourself, then check again:\n{}",
                still.join("\n")
            ),
        )
    }
}

fn group_missing(name: &str) -> CheckResult {
    match az_json(&["group", "show", "-n", name, "-o", "json"]) {
        Ok(_) => CheckResult::fail(
            format!("{name} still exists"),
            "Delete the lab group yourself in PowerShell, then check again. The app will not delete it for you.",
        ),
        Err(e) => {
            let lower = e.to_ascii_lowercase();
            if lower.contains("could not be found")
                || lower.contains("resourcegroupnotfound")
                || lower.contains("was not found")
            {
                CheckResult::pass(format!("{name} is gone."))
            } else {
                CheckResult::fail(
                    "Could not confirm the group is gone",
                    format!("Log in with az login, then check again.\n{e}"),
                )
            }
        }
    }
}

fn group_has_resources(name: &str) -> CheckResult {
    match az_json(&["resource", "list", "-g", name, "-o", "json"]) {
        Ok(v) => {
            let n = v.as_array().map(|a| a.len()).unwrap_or(0);
            if n == 0 {
                CheckResult::fail(
                    "Group is empty",
                    format!("No resources in {name} yet. Create the resource from the lab, then check again."),
                )
            } else {
                CheckResult::pass(format!("{n} resource(s) in {name}."))
            }
        }
        Err(e) => CheckResult::fail("Could not list resources", e),
    }
}

fn storage_in_group(name: &str) -> CheckResult {
    resource_type_in_group(name, "Microsoft.Storage/storageAccounts")
}

fn resource_type_in_group(rg: &str, ty: &str) -> CheckResult {
    match az_json(&["resource", "list", "-g", rg, "-o", "json"]) {
        Ok(v) => {
            let found = v.as_array().into_iter().flatten().any(|r| {
                r.get("type")
                    .and_then(|t| t.as_str())
                    .map(|t| t.eq_ignore_ascii_case(ty))
                    .unwrap_or(false)
            });
            if found {
                CheckResult::pass(format!("Found {ty} in {rg}."))
            } else {
                CheckResult::fail(
                    format!("No {ty} in {rg}"),
                    "Create it in this lab, wait a few seconds, then check again.",
                )
            }
        }
        Err(e) => CheckResult::fail("Could not list resources", e),
    }
}

fn named_resource(rg: &str, ty: &str, name: &str) -> CheckResult {
    match az_json(&["resource", "list", "-g", rg, "-o", "json"]) {
        Ok(v) => {
            let found = v.as_array().into_iter().flatten().any(|r| {
                let type_ok = r
                    .get("type")
                    .and_then(|t| t.as_str())
                    .map(|t| t.eq_ignore_ascii_case(ty))
                    .unwrap_or(false);
                let name_ok = r
                    .get("name")
                    .and_then(|t| t.as_str())
                    .map(|n| n.eq_ignore_ascii_case(name))
                    .unwrap_or(false);
                type_ok && name_ok
            });
            if found {
                CheckResult::pass(format!("{name} exists in {rg}."))
            } else {
                CheckResult::fail(
                    format!("{name} not found"),
                    format!("Create {name} in {rg}, then check again."),
                )
            }
        }
        Err(e) => CheckResult::fail("Could not list resources", e),
    }
}

fn identity_exists(rg: &str, name: &str) -> CheckResult {
    named_resource(rg, "Microsoft.ManagedIdentity/userAssignedIdentities", name)
}

fn lock_exists(rg: &str, name: &str) -> CheckResult {
    match az_json(&["lock", "list", "-g", rg, "-o", "json"]) {
        Ok(v) => {
            let found = v.as_array().into_iter().flatten().any(|l| {
                l.get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| n.eq_ignore_ascii_case(name))
                    .unwrap_or(false)
            });
            if found {
                CheckResult::pass(format!("Lock {name} is on {rg}."))
            } else {
                CheckResult::fail(
                    "Lock not found",
                    format!("Create the CanNotDelete lock {name} on {rg}, then check again."),
                )
            }
        }
        Err(e) => CheckResult::fail("Could not list locks", e),
    }
}

fn policy_regions() -> CheckResult {
    match az_json(&["policy", "assignment", "list", "-o", "json"]) {
        Ok(v) => {
            let mut found = Vec::new();
            for item in v.as_array().into_iter().flatten() {
                let name = item
                    .get("displayName")
                    .and_then(|x| x.as_str())
                    .unwrap_or("");
                if name != "Allowed resource deployment regions" {
                    continue;
                }
                if let Some(values) = item
                    .pointer("/parameters/listOfAllowedLocations/value")
                    .and_then(|x| x.as_array())
                {
                    for loc in values {
                        if let Some(s) = loc.as_str() {
                            found.push(s.to_string());
                        }
                    }
                }
            }
            if found.iter().any(|r| r.eq_ignore_ascii_case("centralindia")) {
                CheckResult::pass(format!(
                    "Student policy allows resources in: {}.",
                    found.join(", ")
                ))
            } else if found.is_empty() {
                CheckResult::fail(
                    "Policy list not found",
                    "Run the policy query from the lesson, then check again.",
                )
            } else {
                CheckResult::pass(format!(
                    "Student policy allows resources in: {}.",
                    found.join(", ")
                ))
            }
        }
        Err(e) => CheckResult::fail("Could not read policy assignments", e),
    }
}

fn aks_power(rg: &str, name: &str, want: &str) -> CheckResult {
    match az_json(&["aks", "show", "-g", rg, "-n", name, "-o", "json"]) {
        Ok(v) => {
            let state = v
                .pointer("/powerState/code")
                .and_then(|x| x.as_str())
                .unwrap_or("?");
            if want.is_empty() || state.eq_ignore_ascii_case(want) {
                CheckResult::pass(format!("{name} power state is {state}."))
            } else {
                CheckResult::fail(
                    format!("{name} is {state}"),
                    format!("This step wants {want}. Stop or start the cluster yourself, then check again."),
                )
            }
        }
        Err(e) => CheckResult::fail(format!("{name} not found"), e),
    }
}

pub fn scan_tools() -> CheckResult {
    let tools = [
        ("az", "Azure CLI"),
        ("docker", "Docker"),
        ("kubectl", "kubectl"),
        ("helm", "Helm"),
        ("mysql", "MySQL client"),
    ];
    let mut lines = Vec::new();
    let mut missing = 0;
    for (bin, label) in tools {
        if tool_present(bin) {
            lines.push(format!("{label}: found"));
        } else {
            missing += 1;
            lines.push(format!("{label}: not on PATH"));
        }
    }
    CheckResult {
        ok: missing == 0,
        title: if missing == 0 {
            "Lab tools found".into()
        } else {
            format!("{missing} tool(s) missing")
        },
        detail: lines.join("\n"),
    }
}

fn tool_present(bin: &str) -> bool {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", bin, "--version"]);
        c
    } else {
        let mut c = Command::new(bin);
        c.arg("--version");
        c
    };
    cmd.output()
        .map(|o| o.status.success() || !o.stdout.is_empty() || !o.stderr.is_empty())
        .unwrap_or(false)
}

fn leftovers() -> CheckResult {
    let groups = match az_json(&["group", "list", "-o", "json"]) {
        Ok(v) => v,
        Err(e) => {
            return CheckResult::fail(
                "Could not scan leftovers",
                format!("Log in with az login first.\n{e}"),
            )
        }
    };
    let names: Vec<String> = groups
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
        .collect();
    if names.is_empty() {
        return CheckResult::pass("No resource groups. Credit is not being spent on leftover labs.");
    }
    let resources = az_json(&["resource", "list", "-o", "json"]).ok();
    let mut lines = vec!["These groups still exist:".to_string()];
    lines.extend(names.iter().cloned());
    let mut expensive = Vec::new();
    if let Some(list) = resources.as_ref().and_then(|v| v.as_array()) {
        lines.push(String::new());
        lines.push("Resources:".into());
        for r in list {
            let name = r.get("name").and_then(|x| x.as_str()).unwrap_or("?");
            let ty = r.get("type").and_then(|x| x.as_str()).unwrap_or("?");
            let rg = r.get("resourceGroup").and_then(|x| x.as_str()).unwrap_or("?");
            lines.push(format!("{rg}  {name}  {ty}"));
            if is_expensive(ty) {
                expensive.push(format!("{name} ({ty}) in {rg}"));
            }
        }
    }
    if !expensive.is_empty() {
        lines.push(String::new());
        lines.push("These leftovers spend student credit while they exist:".into());
        lines.extend(expensive);
        lines.push("Stop AKS or MySQL when idle. Delete lab groups yourself when the phase says to tear down.".into());
    } else {
        lines.push("Delete lab groups yourself when the phase says to tear down.".into());
    }
    CheckResult {
        ok: true,
        title: "Leftover groups".into(),
        detail: lines.join("\n"),
    }
}

fn is_expensive(ty: &str) -> bool {
    matches!(
        ty,
        "Microsoft.ContainerService/managedClusters"
            | "Microsoft.DBforMySQL/flexibleServers"
            | "Microsoft.Compute/virtualMachines"
            | "Microsoft.Network/privateEndpoints"
            | "Microsoft.Cache/Redis"
            | "Microsoft.OperationalInsights/workspaces"
    )
}

fn az_json(args: &[&str]) -> Result<serde_json::Value, String> {
    if !is_read_only(args) {
        return Err("Blocked: Azure Coach only runs read-only az commands.".into());
    }
    let output = az_command()
        .args(args)
        .output()
        .map_err(|e| format!("Could not start az: {e}. Install Azure CLI and reopen the app."))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let out = String::from_utf8_lossy(&output.stdout);
        return Err(format!("{err}{out}").trim().to_string());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim()).map_err(|e| format!("az output was not JSON: {e}"))
}

fn az_command() -> Command {
    // On Windows the CLI is often az.cmd
    if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", "az"]);
        c
    } else {
        Command::new("az")
    }
}

/// Allow only show/list style reads. Anything that mutates Azure is rejected.
pub fn is_read_only(args: &[&str]) -> bool {
    if args.is_empty() {
        return false;
    }
    let joined = args.join(" ").to_ascii_lowercase();
    const BLOCK: &[&str] = &[
        " create",
        " delete",
        " update",
        " set",
        " purge",
        " remove",
        " assignment create",
        " lock create",
        " group delete",
    ];
    if BLOCK.iter().any(|b| joined.contains(b)) {
        return false;
    }
    matches!(
        args[0],
        "account" | "group" | "resource" | "lock" | "storage" | "identity" | "network" | "aks"
            | "keyvault" | "mysql" | "acr" | "monitor" | "vm" | "policy" | "servicebus"
            | "appconfig"
    ) && args.iter().any(|a| *a == "show" || *a == "list")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_create_and_delete() {
        assert!(!is_read_only(&["group", "create", "-n", "rg"]));
        assert!(!is_read_only(&["group", "delete", "-n", "rg", "--yes"]));
        assert!(!is_read_only(&["storage", "account", "create", "-n", "st"]));
        assert!(is_read_only(&["account", "show", "-o", "json"]));
        assert!(is_read_only(&["group", "list", "-o", "json"]));
        assert!(is_read_only(&["resource", "list", "-g", "rg", "-o", "json"]));
        assert!(is_read_only(&["lock", "list", "-g", "rg", "-o", "json"]));
        assert!(is_read_only(&["aks", "show", "-g", "rg", "-n", "aks", "-o", "json"]));
        assert!(is_read_only(&["policy", "assignment", "list", "-o", "json"]));
        assert!(!is_read_only(&["aks", "stop", "-g", "rg", "-n", "aks"]));
        assert!(!is_read_only(&["aks", "update", "-g", "rg", "-n", "aks"]));
    }
}
