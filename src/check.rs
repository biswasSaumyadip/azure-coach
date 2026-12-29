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
        other if other.starts_with("subnet_exists:") => {
            match split_fields(other.trim_start_matches("subnet_exists:")) {
                Some([rg, vnet, subnet]) => subnet_exists(rg, vnet, subnet),
                None => malformed(other),
            }
        }
        other if other.starts_with("nsg_locked:") => {
            match split_fields(other.trim_start_matches("nsg_locked:")) {
                Some([rg, vnet, subnet, nsg, rule]) => nsg_locked(rg, vnet, subnet, nsg, rule),
                None => malformed(other),
            }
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

/// Split "a:b:c" into exactly N non-empty fields.
fn split_fields<const N: usize>(s: &str) -> Option<[&str; N]> {
    let fields: Vec<&str> = s.split(':').map(str::trim).collect();
    if fields.iter().any(|f| f.is_empty()) {
        return None;
    }
    fields.try_into().ok()
}

fn malformed(check: &str) -> CheckResult {
    CheckResult::fail(
        "This check is written wrong",
        format!("The lesson file has a check Azure Coach cannot read: {check}"),
    )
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

fn show_subnet(rg: &str, vnet: &str, subnet: &str) -> Result<serde_json::Value, String> {
    az_json(&[
        "network", "vnet", "subnet", "show", "-g", rg, "--vnet-name", vnet, "-n", subnet, "-o", "json",
    ])
}

fn subnet_exists(rg: &str, vnet: &str, subnet: &str) -> CheckResult {
    match show_subnet(rg, vnet, subnet) {
        Ok(v) => CheckResult::pass(match subnet_range(&v) {
            Some(range) => format!("{subnet} exists in {vnet} with range {range}."),
            None => format!("{subnet} exists in {vnet}."),
        }),
        Err(e) => CheckResult::fail(
            format!("{subnet} not found in {vnet}"),
            format!("Create {subnet} in {vnet}, then check again.\n{e}"),
        ),
    }
}

/// The subnet must use this NSG, and the rule must allow SSH from one address only.
fn nsg_locked(rg: &str, vnet: &str, subnet: &str, nsg: &str, rule: &str) -> CheckResult {
    let subnet_json = match show_subnet(rg, vnet, subnet) {
        Ok(v) => v,
        Err(e) => return CheckResult::fail(format!("{subnet} not found in {vnet}"), e),
    };
    if !uses_nsg(&subnet_json, nsg) {
        return CheckResult::fail(
            format!("{nsg} is not attached to {subnet}"),
            format!("Until it is attached, {subnet} does not use its rules. Run the subnet update from this lesson, then check again."),
        );
    }
    let rule_json = match az_json(&[
        "network", "nsg", "rule", "show", "-g", rg, "--nsg-name", nsg, "-n", rule, "-o", "json",
    ]) {
        Ok(v) => v,
        Err(e) => return CheckResult::fail(format!("Rule {rule} not found in {nsg}"), e),
    };
    match ssh_source(&rule_json) {
        Ok(source) => CheckResult::pass(format!(
            "{nsg} is attached to {subnet}, and {rule} allows SSH only from {source}."
        )),
        Err(problem) => CheckResult::fail(format!("{rule} is not locked down"), problem),
    }
}

fn subnet_range(subnet: &serde_json::Value) -> Option<String> {
    one_or_many(subnet, "addressPrefix", "addressPrefixes")
        .first()
        .map(|s| s.to_string())
}

fn uses_nsg(subnet: &serde_json::Value, nsg: &str) -> bool {
    subnet
        .pointer("/networkSecurityGroup/id")
        .and_then(|id| id.as_str())
        .and_then(|id| id.rsplit('/').next())
        .map(|name| name.eq_ignore_ascii_case(nsg))
        .unwrap_or(false)
}

/// The single /32 address allowed to reach port 22, or what is wrong with the rule.
fn ssh_source(rule: &serde_json::Value) -> Result<String, String> {
    let is = |key: &str, want: &str| {
        rule.get(key)
            .and_then(|v| v.as_str())
            .map(|v| v.eq_ignore_ascii_case(want))
            .unwrap_or(false)
    };
    if !is("access", "Allow") || !is("direction", "Inbound") {
        return Err("The rule should allow inbound traffic.".into());
    }
    let ports = one_or_many(rule, "destinationPortRange", "destinationPortRanges");
    if ports != ["22"] {
        return Err(format!(
            "The rule should open port 22 only. It opens: {}.",
            ports.join(", ")
        ));
    }
    let sources = one_or_many(rule, "sourceAddressPrefix", "sourceAddressPrefixes");
    let one_address = |s: &str| {
        s.strip_suffix("/32")
            .map(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok())
            .unwrap_or(false)
    };
    match sources.as_slice() {
        [source] if one_address(source) => Ok(source.to_string()),
        _ => Err(format!(
            "The source should be your public IP followed by /32, which means one address. It is: {}.",
            if sources.is_empty() { "empty".into() } else { sources.join(", ") }
        )),
    }
}

/// Azure returns either a single value or a list for prefixes and ports.
fn one_or_many<'a>(v: &'a serde_json::Value, one: &str, many: &str) -> Vec<&'a str> {
    let single = v.get(one).and_then(|x| x.as_str()).filter(|s| !s.is_empty());
    let list = v.get(many).and_then(|x| x.as_array()).into_iter().flatten();
    let mut all: Vec<&str> = single.into_iter().collect();
    for item in list.filter_map(|x| x.as_str()) {
        if !all.contains(&item) {
            all.push(item);
        }
    }
    all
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
        title: match missing {
            0 => "Lab tools found".into(),
            1 => "1 tool is missing".into(),
            n => format!("{n} tools are missing"),
        },
        detail: lines.join("\n"),
    }
}

fn tool_present(bin: &str) -> bool {
    // where.exe exits 0 only when the tool is on PATH, and it does not start the tool.
    let mut cmd = if cfg!(windows) {
        let mut c = quiet_command("where.exe");
        c.arg(bin);
        c
    } else {
        let mut c = quiet_command(bin);
        c.arg("--version");
        c
    };
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

/// A child process that does not flash a console window over the app.
fn quiet_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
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
        let mut c = quiet_command("cmd");
        c.args(["/C", "az"]);
        c
    } else {
        quiet_command("az")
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
        assert!(is_read_only(&["network", "vnet", "subnet", "show", "-g", "rg", "-n", "snet-app"]));
        assert!(!is_read_only(&["network", "vnet", "subnet", "update", "-g", "rg", "-n", "snet-app"]));
    }

    #[test]
    fn missing_tool_is_reported_missing() {
        assert!(!tool_present("azure-coach-no-such-tool"));
    }

    #[cfg(windows)]
    #[test]
    fn present_tool_is_found() {
        assert!(tool_present("cmd"));
    }

    fn rule(source: &str, port: &str) -> serde_json::Value {
        serde_json::json!({
            "access": "Allow",
            "direction": "Inbound",
            "destinationPortRange": port,
            "destinationPortRanges": [],
            "sourceAddressPrefix": source,
            "sourceAddressPrefixes": [],
            "protocol": "Tcp"
        })
    }

    #[test]
    fn ssh_rule_passes_only_for_one_address_on_port_22() {
        assert_eq!(ssh_source(&rule("203.0.113.7/32", "22")).unwrap(), "203.0.113.7/32");
        for source in ["*", "0.0.0.0/0", "Internet", "203.0.113.0/24", "/32", "2001:db8::/32", ""] {
            assert!(ssh_source(&rule(source, "22")).is_err(), "{source}");
        }
        for port in ["*", "22-80", "3389"] {
            assert!(ssh_source(&rule("203.0.113.7/32", port)).is_err(), "{port}");
        }
    }

    #[test]
    fn ssh_rule_reads_list_fields_and_rejects_extra_sources() {
        let mut listed = rule("", "");
        listed["sourceAddressPrefixes"] = serde_json::json!(["203.0.113.7/32"]);
        listed["destinationPortRanges"] = serde_json::json!(["22"]);
        assert!(ssh_source(&listed).is_ok());
        listed["sourceAddressPrefixes"] = serde_json::json!(["203.0.113.7/32", "198.51.100.0/24"]);
        assert!(ssh_source(&listed).is_err());
    }

    #[test]
    fn ssh_rule_must_be_inbound_allow() {
        let mut denied = rule("203.0.113.7/32", "22");
        denied["access"] = "Deny".into();
        assert!(ssh_source(&denied).is_err());
        let mut outbound = rule("203.0.113.7/32", "22");
        outbound["direction"] = "Outbound".into();
        assert!(ssh_source(&outbound).is_err());
    }

    #[test]
    fn nsg_must_be_attached_to_the_subnet() {
        let id = "/subscriptions/x/resourceGroups/rg-p2-network/providers/Microsoft.Network/networkSecurityGroups/nsg-app";
        let attached = serde_json::json!({
            "addressPrefix": "10.10.1.0/24",
            "networkSecurityGroup": { "id": id }
        });
        assert!(uses_nsg(&attached, "nsg-app"));
        assert!(!uses_nsg(&attached, "app"));
        assert!(!uses_nsg(&serde_json::json!({ "networkSecurityGroup": null }), "nsg-app"));
        assert_eq!(subnet_range(&attached).as_deref(), Some("10.10.1.0/24"));
    }

    #[test]
    fn check_fields_must_all_be_there() {
        assert_eq!(split_fields::<3>("rg:vnet:subnet"), Some(["rg", "vnet", "subnet"]));
        assert_eq!(split_fields::<3>("rg:vnet"), None);
        assert_eq!(split_fields::<3>("rg::subnet"), None);
        assert!(!run_check("subnet_exists:rg:vnet").ok);
        assert!(!run_check("nsg_locked:rg:vnet:subnet:nsg").ok);
    }
}
