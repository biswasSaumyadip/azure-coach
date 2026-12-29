"""Add coaching fields to azure-coach lesson TOML. Does not edit the frozen roadmap."""
from __future__ import annotations

import re
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CONTENT = ROOT / "content"
ROADMAP = ROOT.parent / "Azure-Spring-Microservices-Roadmap.md"

CHECK_BY_STEP = {
    ("0.2", "Ask policy what resources may use"): "policy_regions",
    ("0.6", "CLI leftover list"): "leftovers",
    ("1.5", "Create the VM and SSH"): "vm_exists:rg-p1-identity:vm-id",
    ("2.3", "Create vm-test and SSH"): "vm_exists:rg-p2-network:vm-test",
    ("2.5", "Private DNS and private endpoint"): "pe_in_group:rg-p2-network",
    ("4.2", "Database and parameters"): "mysql_in_group:rg-p4-mysql",
    ("4.3", "Stop and start"): "mysql_in_group:rg-p4-mysql",
    ("5.2", "ACR create, login, push"): "acr_in_group:rg-shared-acr",
    ("6.2", "Stop and start"): "aks_exists:rg-p6-aks:aks-learn",
    ("6.4", "Recreate Key Vault and storage"): "keyvault_in_group:rg-p6-aks",
    ("8.4", "Turn logs down and stop"): "aks_power:rg-p6-aks:aks-learn:Stopped",
    ("9.1", "Namespace, queue, data role"): "servicebus_in_group:rg-p9-messaging",
    ("10.1", "Idempotent create"): "group_exists:rg-capstone",
    ("10.2", "MySQL firewall for AKS outbound"): "aks_exists:rg-capstone:aks-capstone",
    ("10.4", "Delete every lab group"): "groups_missing:rg-capstone,rg-shared-acr,rg-p6-aks,rg-p4-mysql",
}

LOOK_FOR = {
    ("0.1", "Print it as a table, then query names"): ["subscription", "tenant", "user"],
    ("0.2", "Set $LOCATION"): ["centralindia"],
    ("0.2", "The LOCATION trap"): ["centralindia printed from $LOCATION"],
    ("0.3", "Create and show the group"): ["rg-p0-basics", "centralindia", "owner"],
    ("0.3", "List groups, then filter by tag"): ["phase 0 group in the filtered table"],
    ("0.5", "Create the lock"): ["no-delete", "CanNotDelete"],
    ("0.5", "Delete must fail"): ["ScopeLocked or a lock error", "rg-p0-basics still exists"],
    ("0.6", "Portal: credit, cost, budgets"): ["remaining credit", "cost by resource group"],
    ("0.6", "CLI leftover list"): ["group names", "resource types"],
    ("1.2", "Create storage and try data-plane list"): ["storage account name", "demo container"],
    ("1.2", "403 is success for this lesson"): ["403", "AuthorizationPermissionMismatch or not authorized"],
    ("1.2", "Keys bypass RBAC"): ["[] or an empty blob list"],
    ("1.5", "Find an available SKU"): ["an x64 size with no Location restriction"],
    ("1.5", "Create the VM and SSH"): ["public IP", "vm-id"],
    ("1.6", "Group and Reader"): ["grp-readers"],
    ("2.2", "VNet, subnets, NSG"): ["vnet-learn", "snet-app", "snet-pe"],
    ("2.3", "Find an available SKU"): ["an available x64 SKU"],
    ("2.3", "Create vm-test and SSH"): ["public IP", "private IP"],
    ("2.4", "Storage, role, public lookup"): ["public IP from nslookup"],
    ("2.4", "VM lookup is still public"): ["same public IP as the laptop"],
    ("2.6", "Two nslookups"): ["laptop public IP", "VM 10.10.2.x"],
    ("2.6", "Close the public door"): ["public blob list fails", "VM private path still works or fails for a named reason"],
    ("3.1", "Group, storage, role, upload"): ["hello.txt", "TLS1_2"],
    ("3.2", "Retention, delete, list deleted"): ["deleted hello.txt with --include d"],
    ("3.2", "The blob is gone from the live list"): ["live list hides hello.txt", "deleted list shows it"],
    ("3.5", "Secret soft-delete"): ["deleted db-password"],
    ("3.5", "Vault soft-delete"): ["vault in list-deleted", "recover succeeds"],
    ("3.6", "Create store and keys"): ["Free SKU", "Key Vault reference"],
    ("3.7", "Spring config shape"): ["no password in YAML"],
    ("3.7", "Remove the blob role and restart"): ["upload or list fails after the role is gone"],
    ("4.2", "Database and parameters"): ["ordersdb", "slow_query_log ON"],
    ("4.2", "Connect with TLS"): ["require_secure_transport", "ping row"],
    ("4.2", "SSL disabled must fail"): ["connection refused or SSL required"],
    ("4.3", "Stop and start"): ["Stopped", "Ready"],
    ("4.3", "Data survived"): ["ping row still there"],
    ("4.4", "Insert id=2, then restore"): ["restored server name"],
    ("4.4", "Verify and delete the restored server"): ["id=2 missing on the restored copy"],
    ("4.5", "Graph login, identities, ad-admin"): ["whether Entra admin was accepted"],
    ("5.1", "Dockerfile"): ["USER spring", "MaxRAMPercentage"],
    ("5.2", "ACR create, login, push"): ["order-service tag 0.1.0"],
    ("5.3", "Deployment and Service YAML"): ["readinessProbe", "memory limit"],
    ("5.3", "Apply and port-forward"): ["pod Running", "health on localhost:8080"],
    ("5.4", "Roll forward and back"): ["0.1.1 then undo"],
    ("5.4", "Three failures, one at a time"): ["ImagePullBackOff", "OOMKilled or CrashLoop", "probe failure"],
    ("5.5", "Helm upgrade --install"): ["two releases", "pods Running"],
    ("6.1", "Quota, SKU, create"): ["aks-learn", "Succeeded"],
    ("6.1", "Node resource group"): ["MC_ group", "node resources"],
    ("6.2", "Stop and start"): ["Stopped", "Running", "nodes Ready"],
    ("6.3", "Enable Gateway API"): ["approuting-istio"],
    ("6.3", "Get the gateway IP"): ["external IP"],
    ("6.4", "Recreate Key Vault and storage"): ["db-password", "documents container"],
    ("6.4", "OIDC, identity, federated credential, roles"): ["id-document-service", "fc-document-service"],
    ("6.4", "ServiceAccount and pod labels"): ["azure.workload.identity/use", "document-service"],
    ("6.4", "Wrong subject fails"): ["system:serviceaccount:apps:document-service"],
    ("6.5", "SecretProviderClass YAML"): ["db-password mount"],
    ("6.6", "Scale and upgrade channel"): ["HPA", "patch auto-upgrade"],
    ("7.1", "Boards in the browser"): ["Order platform epic", "work items"],
    ("7.2", "Branch policies"): ["main requires a PR"],
    ("7.2", "Push straight to main"): ["push rejected"],
    ("7.3", "Project settings > Service connections"): ["workload identity federation", "no client secret"],
    ("7.4", "CI pipeline YAML"): ["Maven verify", "push only off PR"],
    ("7.4", "A failing test must stop the push"): ["build validation failed", "no new image tag"],
    ("7.5", "CD deploy stage YAML"): ["DeployDev", "prod environment"],
    ("7.5", "Prod pauses"): ["dev deployed", "prod waiting for approval"],
    ("8.1", "Workspace and Application Insights"): ["law-learn", "0.2 GB cap", "connection string"],
    ("8.2", "Dockerfile agent and env"): ["javaagent", "OTEL_SERVICE_NAME or role name"],
    ("8.2", "Application map"): ["api-gateway", "order-service", "document-service"],
    ("8.3", "Enable logs"): ["monitor logs enabled"],
    ("8.3", "KQL"): ["requests", "dependencies", "ContainerLogV2"],
    ("8.4", "Alert"): ["action group", "CPU alert"],
    ("8.4", "Turn logs down and stop"): ["logs disabled", "cluster Stopped"],
    ("9.1", "Namespace, queue, data role"): ["order-created", "Basic SKU"],
    ("9.2", "Spring binder"): ["dead-letter after max delivery"],
    ("9.3", "Local Redis"): ["Redis on 6379"],
    ("10.1", "Idempotent create"): ["rg-capstone", "second run does not fail"],
    ("10.2", "MySQL firewall for AKS outbound"): ["one firewall rule for the AKS outbound IP"],
    ("10.3", "Wire what you already practiced"): ["PR validation", "prod approval"],
    ("10.3", "One request through the gateway"): ["/api/orders", "/api/documents"],
    ("10.4", "Delete every lab group"): ["no lab groups left", "deleted vaults listed"],
}

FAIL_HINT = {
    ("0.2", "Ask policy what resources may use"): "If the query is empty, you may be on the wrong subscription. Run az account show.",
    ("0.4", "Bad_Name must fail"): "The create should fail. If it succeeded, the name rules were not broken.",
    ("1.2", "403 is success for this lesson"): "A 403 here is the lesson working. Keep --auth-mode login.",
    ("1.5", "Create the VM and SSH"): "SkuNotAvailable: pick another x64 size from the helper. Do not hardcode Standard_B1s.",
    ("2.3", "Create vm-test and SSH"): "SkuNotAvailable: pick another size. Keep --nsg '\"\"' so Azure does not add a second NSG.",
    ("2.5", "Private DNS and private endpoint"): "If the A record is missing, the DNS zone group was not attached.",
    ("3.1", "Group, storage, role, upload"): "Wait for RBAC. Keep --auth-mode login.",
    ("4.2", "Connect with TLS"): "Use --ssl-mode=REQUIRED and the firewall rule for your current public IP.",
    ("5.2", "ACR create, login, push"): "ACR Tasks may be disabled. Build locally, then docker push.",
    ("6.2", "Stop and start"): "Wait until powerState is Stopped before you start it again.",
    ("6.3", "Enable Gateway API"): "CLI must be current. Remove old aks-preview if the flag is unknown.",
    ("8.1", "Workspace and Application Insights"): "Create the workspace before App Insights. Save the connection string.",
    ("8.4", "Turn logs down and stop"): "Stop aks-learn after the alert lab so the node does not sit overnight.",
    ("10.4", "Delete every lab group"): "Delete the groups yourself. Purge a vault only if you need the name again.",
}

EXPLAIN = {
    "1.6": "Reader can see the group. It cannot change resources. A second identity is how you prove scope.",
    "2.1": "The drawing is the lab. Public blob DNS, private endpoint DNS, and the VM path are three different doors.",
    "3.2": "Delete retention keeps the blob after a mistaken delete. Versioning keeps older copies. Both cost a little storage.",
    "3.7": "document-service should read config and secrets with identity. A missing blob role should break upload, not hide behind a key.",
    "3.8": "Deleting the group removes storage, vault, and App Configuration together. Soft-deleted vault names can stick until you purge.",
    "4.6": "sslMode=REQUIRED matches the TLS lab. Hikari pool size times replicas must stay under max_connections.",
    "6.6": "HPA adds pods when CPU rises. Stop the cluster after the lab so the extra capacity does not sit overnight.",
    "7.2": "A protected main branch rejects a direct push. The PR is the door.",
    "7.4": "Verify runs on the PR. Image push waits for main. A red test must not publish a tag.",
    "7.5": "Dev can deploy on merge. Prod waits for a person. That pause is the approval.",
    "8.2": "The Java agent turns each service into a named node on the application map. One request should show all three.",
    "8.4": "An alert is useful only if someone is notified. After the lab, turn logs down and stop AKS.",
    "9.2": "A poison message that keeps throwing should land in the dead-letter queue, not block the live queue forever.",
    "10.3": "The capstone is the same path as Phases 6-8, rebuilt from empty, with one request you can trace.",
}

BREAK_QUESTION = {
    ("7.2", "Push straight to main"): "What stopped the direct push, and why is that the point of the policy?",
}


def q(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def emit_str(s: str) -> str:
    return q(s)


def roadmap_links() -> dict[str, list[tuple[str, str]]]:
    text = ROADMAP.read_text(encoding="utf-8")
    links: dict[str, list[tuple[str, str]]] = {}
    current = ""
    for line in text.splitlines():
        if line.startswith("### "):
            current = line[4:].strip()
            continue
        if not current.startswith("Lesson "):
            continue
        if "Read after" not in line:
            continue
        found = re.findall(r"\[([^\]]+)\]\((https?://[^)]+)\)", line)
        if found:
            links.setdefault(current, [])
            for label, url in found:
                if (label, url) not in links[current]:
                    links[current].append((label, url))
    return links


def lesson_id_from_heading(heading: str) -> str:
    m = re.match(r"Lesson (\d+\.\d+)", heading)
    return m.group(1) if m else ""


def enhance_lesson(data: dict, links_by_heading: dict[str, list[tuple[str, str]]]) -> dict:
    lid = data["id"]
    steps = data.get("steps") or []
    kinds = [s.get("kind") for s in steps]

    for step in steps:
        title = step.get("title") or ""
        key = (lid, title)
        if step.get("kind") == "mission":
            body = step.get("body") or step.get("title") or data["title"]
            if not step.get("pass2_body"):
                step["pass2_body"] = (
                    f"{body} Fill the flags yourself. Open Hint only if you stall."
                )
            if not step.get("pass3_body"):
                step["pass3_body"] = (
                    f"{step.get('title') or data['title']}. Write the commands from memory."
                )
        if key in CHECK_BY_STEP:
            step["check"] = CHECK_BY_STEP[key]
        if key in LOOK_FOR and not step.get("look_for"):
            step["look_for"] = LOOK_FOR[key]
        if key in FAIL_HINT and not step.get("fail_hint"):
            step["fail_hint"] = FAIL_HINT[key]
        if key in BREAK_QUESTION and not step.get("question"):
            step["question"] = BREAK_QUESTION[key]
        if step.get("kind") == "break" and not step.get("question"):
            step["question"] = f"What just failed or changed in {title.lower()}, and why did Azure do that?"
        if step.get("kind") in {"lab", "look", "break", "teardown"} and not step.get("look_for"):
            guessed = guess_look_for(step)
            if guessed:
                step["look_for"] = guessed
        if step.get("kind") == "explain" and not step.get("depth"):
            step["depth"] = (
                "Name the Azure idea, the failure you saw, and where this shows up in the Spring stack."
            )

    if "explain" not in kinds and lid in EXPLAIN:
        insert_at = len(steps)
        for i, step in enumerate(steps):
            if step.get("kind") in {"read", "notes"}:
                insert_at = i
                break
        steps.insert(
            insert_at,
            {
                "kind": "explain",
                "title": "What just happened",
                "body": EXPLAIN[lid],
                "depth": "Name the Azure idea, the failure you saw, and where this shows up in the Spring stack.",
            },
        )

    heading = data.get("roadmap_heading") or ""
    wanted = links_by_heading.get(heading) or []
    has_read = any(s.get("kind") == "read" for s in steps)
    if wanted and not has_read:
        steps.append(
            {
                "kind": "read",
                "title": "Read after the check",
                "body": "Only now open the official pages.",
                "links": [{"label": a, "url": b} for a, b in wanted],
            }
        )
    elif wanted and has_read:
        for step in steps:
            if step.get("kind") == "read" and not step.get("links"):
                step["links"] = [{"label": a, "url": b} for a, b in wanted]

    data["steps"] = steps
    return data


def guess_look_for(step: dict) -> list[str]:
    cmd = step.get("command") or ""
    body = step.get("body") or ""
    text = f"{cmd}\n{body}"
    found = []
    for token in [
        "centralindia",
        "Stopped",
        "Ready",
        "Running",
        "hello.txt",
        "403",
        "/actuator/health",
        "ImagePullBackOff",
        "OOMKilled",
    ]:
        if token.lower() in text.lower() and token not in found:
            found.append(token)
    return found[:4]


def emit_lesson(data: dict) -> str:
    lines = [
        f"id = {q(data['id'])}",
        f"phase = {data['phase']}",
        f"title = {q(data['title'])}",
        f"roadmap_heading = {q(data['roadmap_heading'])}",
        f"must_do = {'true' if data.get('must_do', True) else 'false'}",
        f"optional = {'true' if data.get('optional', False) else 'false'}",
        f"xp = {data.get('xp', 40)}",
        "",
    ]
    for step in data.get("steps") or []:
        lines.append("[[steps]]")
        lines.append(f"kind = {q(step['kind'])}")
        lines.append(f"title = {q(step.get('title') or '')}")
        for key in [
            "body",
            "pass2_body",
            "pass3_body",
            "command",
            "hint",
            "check",
            "fail_hint",
            "explain",
            "depth",
            "stack",
            "question",
        ]:
            val = step.get(key)
            if val:
                lines.append(f"{key} = {emit_str(val)}")
        look = step.get("look_for") or []
        if look:
            inner = ", ".join(q(x) for x in look)
            lines.append(f"look_for = [{inner}]")
        lines.append("")
        for link in step.get("links") or []:
            lines.append("[[steps.links]]")
            lines.append(f"label = {q(link['label'])}")
            lines.append(f"url = {q(link['url'])}")
            lines.append("")
    return "\n".join(lines).rstrip() + "\n"


def main() -> None:
    links = roadmap_links()
    by_id = {lesson_id_from_heading(h): v for h, v in links.items()}
    # keep heading map too
    count = 0
    for path in sorted(CONTENT.glob("phase-*/lesson-*.toml")):
        data = tomllib.loads(path.read_text(encoding="utf-8"))
        heading_links = links.get(data.get("roadmap_heading") or "", [])
        if not heading_links:
            heading_links = by_id.get(data["id"], [])
            if heading_links:
                links[data.get("roadmap_heading") or ""] = heading_links
        enhance_lesson(data, links)
        path.write_text(emit_lesson(data), encoding="utf-8")
        count += 1
    print(f"enhanced {count} lessons")


if __name__ == "__main__":
    main()
