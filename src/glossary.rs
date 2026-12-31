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
        name: "IaaS",
        aliases: &["IaaS", "infrastructure as a service"],
        meaning: "You rent a VM. Azure owns the hardware. You own the guest OS, patches, and runtime.",
        first_lesson: "0.8",
    },
    Term {
        name: "PaaS",
        aliases: &["PaaS", "platform as a service"],
        meaning: "Azure runs the service host. Storage, Key Vault, MySQL Flexible Server, and the AKS control plane are PaaS. You still own data, identity, and config.",
        first_lesson: "0.8",
    },
    Term {
        name: "SaaS",
        aliases: &["SaaS", "software as a service"],
        meaning: "You use the finished app. Azure DevOps Boards and Microsoft 365 are SaaS.",
        first_lesson: "0.8",
    },
    Term {
        name: "Shared responsibility",
        aliases: &["shared responsibility"],
        meaning: "Microsoft runs the cloud platform. You still own data, identities, and the network doors you open. The line moves with IaaS vs PaaS.",
        first_lesson: "0.9",
    },
    Term {
        name: "Availability zone",
        aliases: &["availability zone", "zones", "BlockedZones"],
        meaning: "A separate datacenter group inside a region. A single VM in one zone is a lab shape, not a zone-redundant SLA.",
        first_lesson: "0.10",
    },
    Term {
        name: "SLA",
        aliases: &["SLA", "service level agreement"],
        meaning: "The uptime promise for a service at a given deployment shape. One VM has a weaker SLA than a zone-redundant service.",
        first_lesson: "0.10",
    },
    Term {
        name: "LRS",
        aliases: &["LRS", "Standard_LRS", "ZRS", "GRS", "Standard_ZRS", "Standard_GRS"],
        meaning: "Storage redundancy. LRS copies in one datacenter. ZRS copies across zones. GRS also copies to a paired region. This course uses Standard_LRS to save student credit.",
        first_lesson: "0.11",
    },
    Term {
        name: "Azure Policy",
        aliases: &["Azure Policy", "Policy assignment", "RequestDisallowedByPolicy"],
        meaning: "A guardrail on a scope. The student allowed-regions assignment is Deny. RBAC is who can try; Policy is what is allowed.",
        first_lesson: "0.12",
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
        meaning: "A compact way to write an IPv4 range. The number after the slash is the prefix length: how many bits are the network. Host bits are 32 minus that length. Block size is 2 to the power of the host bits. /16 is 65,536 addresses, /24 is 256, /32 is one IP.",
        first_lesson: "2.1",
    },
    Term {
        name: "Prefix length",
        aliases: &["prefix length", "host bits"],
        meaning: "The /N in CIDR. A longer prefix is a smaller block: each extra prefix bit halves the address count. /25 is 128 addresses, half of a /24.",
        first_lesson: "2.1",
    },
    Term {
        name: "Network address",
        aliases: &["network address", "broadcast address"],
        meaning: "The first address of a CIDR block names the network. The last address is broadcast. For 10.10.1.0/24 those are 10.10.1.0 and 10.10.1.255.",
        first_lesson: "2.1",
    },
    Term {
        name: "Azure reserved IPs",
        aliases: &["Azure reserved", "five reserved", "usable hosts"],
        meaning: "Azure reserves five addresses in every subnet: network, broadcast, and three just after the network address. A /24 has 256 addresses and 251 that Azure can assign. In snet-app those usable addresses are 10.10.1.4 through 10.10.1.254.",
        first_lesson: "2.1",
    },
    Term {
        name: "NSG",
        aliases: &["NSG", "nsg-app"],
        meaning: "A stateful rule list on a subnet or NIC. Lower priority number wins. Default rules allow VNet traffic and deny internet inbound. Phase 2 allows SSH only from your public IP.",
        first_lesson: "2.2",
    },
    Term {
        name: "Private IP",
        aliases: &["private IP", "RFC 1918", "RFC1918"],
        meaning: "An address that stays inside a private network. Phase 2 uses 10.10.0.0/16, which sits in 10.0.0.0/8. It is not reachable from the internet.",
        first_lesson: "2.1",
    },
    Term {
        name: "Public IP",
        aliases: &["public IP", "public IP address"],
        meaning: "An internet-reachable address. Your laptop has one. The lab VM gets a Standard public IP so you can SSH. Storage also has a public endpoint until you disable it.",
        first_lesson: "2.1",
    },
    Term {
        name: "NIC",
        aliases: &["NIC", "network interface"],
        meaning: "The network interface Azure attaches to a subnet. A VM NIC holds the private IP and optionally a public IP. A private endpoint is also a NIC.",
        first_lesson: "2.3",
    },
    Term {
        name: "Route",
        aliases: &["route", "route table", "UDR", "system routes"],
        meaning: "Where a packet goes next. Azure installs system routes for the VNet. A custom route table can override them. An NSG does not route; it allows or denies.",
        first_lesson: "2.1",
    },
    Term {
        name: "Default outbound",
        aliases: &["default outbound", "defaultOutboundAccess", "private subnet"],
        meaning: "New VNets default to private subnets. A VM with no public IP, NAT gateway, or load balancer outbound rule cannot reach the internet. The Phase 2 VM still can, because it has a public IP.",
        first_lesson: "2.2",
    },
    Term {
        name: "Private endpoint",
        aliases: &["private endpoint", "pe-blob", "Private Link"],
        meaning: "A NIC with a private IP in your VNet that points at a service such as Blob over Private Link. Creating it does not close the public door.",
        first_lesson: "2.5",
    },
    Term {
        name: "Private DNS",
        aliases: &["private DNS", "privatelink", "split-horizon"],
        meaning: "Blob DNS CNAMEs the public hostname to privatelink.blob.core.windows.net. Inside the linked VNet, that name becomes 10.10.2.x. Outside, it stays public. Without this zone, the VM still tries the public path.",
        first_lesson: "2.5",
    },
    Term {
        name: "Service endpoint",
        aliases: &["service endpoint", "service endpoints"],
        meaning: "Lets a subnet reach a public Azure service over the Azure backbone. The service keeps its public IP. There is no private IP in your VNet.",
        first_lesson: "2.7",
    },
    Term {
        name: "NAT gateway",
        aliases: &["NAT gateway", "NAT"],
        meaning: "An explicit outbound internet path for a private subnet, using a public IP you own. This lab does not create one. The VM uses its own public IP instead.",
        first_lesson: "2.7",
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
    Term {
        name: "High availability",
        aliases: &["high availability", "HA", "RPO", "RTO"],
        meaning: "Staying up when a host or zone fails. Backup and restore get data back later. Stop/start is a cost action, not HA.",
        first_lesson: "4.7",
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
