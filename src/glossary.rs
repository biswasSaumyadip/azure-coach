pub struct Term {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub meaning: &'static str,
    pub first_lesson: &'static str,
}

pub const TERMS: &[Term] = &[
    Term {
        name: "Tenant",
        aliases: &["tenant", "tenantId"],
        meaning: "The Entra ID directory. Your student account lives here. A subscription sits inside a tenant.",
        first_lesson: "0.1",
    },
    Term {
        name: "Subscription",
        aliases: &["subscription"],
        meaning: "The billing and quota boundary. Student credit lives on the subscription. Resource groups live in it.",
        first_lesson: "0.1",
    },
    Term {
        name: "Resource group",
        aliases: &["resource group", "rg-"],
        meaning: "A folder for resources that share a lifecycle. Delete the group and the lab resources go with it.",
        first_lesson: "0.3",
    },
    Term {
        name: "ARM",
        aliases: &["ARM", "Azure Resource Manager"],
        meaning: "The control plane. CLI, portal, and pipelines all ask ARM to create or change resources.",
        first_lesson: "0.3",
    },
    Term {
        name: "Region",
        aliases: &["region", "$LOCATION", "centralindia"],
        meaning: "Where a resource lives. On this student subscription, resources must use the policy list, usually centralindia.",
        first_lesson: "0.2",
    },
    Term {
        name: "Control plane",
        aliases: &["control plane"],
        meaning: "Managing the Azure resource itself: create the storage account, show the vault, assign a lock.",
        first_lesson: "1.2",
    },
    Term {
        name: "Data plane",
        aliases: &["data plane", "data-plane"],
        meaning: "Using the resource: read a blob, get a secret, send a queue message. Owner does not automatically grant this.",
        first_lesson: "1.2",
    },
    Term {
        name: "RBAC",
        aliases: &["RBAC", "role assignment"],
        meaning: "Who can do what on which scope. A role on one storage account is not a role on the whole subscription.",
        first_lesson: "1.2",
    },
    Term {
        name: "Managed identity",
        aliases: &["managed identity", "id-orders"],
        meaning: "An Azure identity with no password. Azure holds the credential. A VM or pod can ask for a token.",
        first_lesson: "1.4",
    },
    Term {
        name: "VNet",
        aliases: &["VNet", "vnet-learn", "virtual network"],
        meaning: "Your private network in Azure. Phase 2 uses vnet-learn with address range 10.10.0.0/16.",
        first_lesson: "2.1",
    },
    Term {
        name: "Subnet",
        aliases: &["subnet", "snet-app", "snet-pe"],
        meaning: "A smaller slice of a VNet. snet-app holds the VM. snet-pe holds the private endpoint.",
        first_lesson: "2.1",
    },
    Term {
        name: "CIDR",
        aliases: &["CIDR", "/16", "/24", "/32"],
        meaning: "A compact way to write an address range. /16 is large, /24 is a subnet, /32 is one IP.",
        first_lesson: "2.1",
    },
    Term {
        name: "NSG",
        aliases: &["NSG", "nsg-app"],
        meaning: "A rule list on a subnet or NIC. Phase 2 allows SSH only from your public IP.",
        first_lesson: "2.2",
    },
    Term {
        name: "Private endpoint",
        aliases: &["private endpoint", "pe-blob"],
        meaning: "A private IP in your VNet that points at a service such as Blob. The public door can then be closed.",
        first_lesson: "2.5",
    },
    Term {
        name: "Private DNS",
        aliases: &["private DNS", "privatelink"],
        meaning: "Inside the VNet, the blob hostname must resolve to 10.10.2.x. Without this zone, the VM still tries the public path.",
        first_lesson: "2.5",
    },
    Term {
        name: "Key Vault",
        aliases: &["Key Vault", "keyvault"],
        meaning: "The secret store. Apps should read db-password from here with identity, not from YAML.",
        first_lesson: "3.4",
    },
    Term {
        name: "App Configuration",
        aliases: &["App Configuration", "appconfig"],
        meaning: "Non-secret settings such as page size. It can also point at a Key Vault secret.",
        first_lesson: "3.6",
    },
    Term {
        name: "ACR",
        aliases: &["ACR", "container registry", "$ACR"],
        meaning: "Azure Container Registry. You push the Spring image here so AKS can pull it.",
        first_lesson: "5.2",
    },
    Term {
        name: "AKS",
        aliases: &["AKS", "aks-learn"],
        meaning: "Managed Kubernetes. This is the runtime for api-gateway, order-service, and document-service.",
        first_lesson: "6.1",
    },
    Term {
        name: "Gateway API",
        aliases: &["Gateway API", "HTTPRoute"],
        meaning: "The public door into AKS. Only api-gateway should be exposed. The other services stay ClusterIP.",
        first_lesson: "6.3",
    },
    Term {
        name: "Workload Identity",
        aliases: &["Workload Identity", "federated credential"],
        meaning: "The AKS version of managed identity. The pod gets a token from its ServiceAccount. No client secret in YAML.",
        first_lesson: "6.4",
    },
    Term {
        name: "KQL",
        aliases: &["KQL", "ContainerLogV2"],
        meaning: "The query language for Log Analytics. Use it to find one request or one pod log.",
        first_lesson: "8.3",
    },
];

pub fn terms_in(text: &str) -> Vec<&'static Term> {
    let lower = text.to_ascii_lowercase();
    TERMS
        .iter()
        .filter(|term| {
            lower.contains(&term.name.to_ascii_lowercase())
                || term
                    .aliases
                    .iter()
                    .any(|alias| lower.contains(&alias.to_ascii_lowercase()))
        })
        .collect()
}

pub fn search(query: &str) -> Vec<&'static Term> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return TERMS.iter().collect();
    }
    TERMS
        .iter()
        .filter(|term| {
            term.name.to_ascii_lowercase().contains(&q)
                || term.meaning.to_ascii_lowercase().contains(&q)
                || term.first_lesson.contains(&q)
                || term
                    .aliases
                    .iter()
                    .any(|alias| alias.to_ascii_lowercase().contains(&q))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_vnet_in_lesson_text() {
        let hits = terms_in("Draw vnet-learn and the NSG on snet-app");
        assert!(hits.iter().any(|t| t.name == "VNet"));
        assert!(hits.iter().any(|t| t.name == "NSG"));
    }
}
