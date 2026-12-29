use crate::model::Lesson;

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
                links: Vec::new(),
            }],
        };
        let vars = vars_for_lesson(&lesson);
        assert!(vars.iter().any(|v| v.name == "RG"));
        assert!(vars.iter().any(|v| v.name == "MYIP"));
        assert!(!vars.iter().any(|v| v.name == "_"));
    }
}
