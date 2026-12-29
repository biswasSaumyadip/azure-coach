# Writes azure-coach lesson TOML from the frozen roadmap. Does not edit the markdown.
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CONTENT = ROOT / "content"


def q(s: str) -> str:
    return json.dumps(s, ensure_ascii=False)


def emit_lesson(lesson: dict) -> str:
    lines = [
        f"id = {q(lesson['id'])}",
        f"phase = {lesson['phase']}",
        f"title = {q(lesson['title'])}",
        f"roadmap_heading = {q(lesson['heading'])}",
        f"must_do = {'true' if lesson.get('must_do', True) else 'false'}",
        f"optional = {'true' if lesson.get('optional', False) else 'false'}",
        f"xp = {lesson.get('xp', 40)}",
        "",
    ]
    for step in lesson["steps"]:
        lines.append("[[steps]]")
        lines.append(f"kind = {q(step['kind'])}")
        lines.append(f"title = {q(step['title'])}")
        for key in (
            "body",
            "command",
            "hint",
            "check",
            "fail_hint",
            "explain",
            "depth",
            "stack",
            "question",
            "pass2_body",
            "pass3_body",
        ):
            if step.get(key):
                lines.append(f"{key} = {q(step[key])}")
        if step.get("look_for"):
            items = ", ".join(q(x) for x in step["look_for"])
            lines.append(f"look_for = [{items}]")
        lines.append("")
        for link in step.get("links", []):
            lines.append("[[steps.links]]")
            lines.append(f"label = {q(link['label'])}")
            lines.append(f"url = {q(link['url'])}")
            lines.append("")
    return "\n".join(lines).rstrip() + "\n"


def S(kind, title, **kw):
    d = {"kind": kind, "title": title}
    d.update(kw)
    return d


LESSONS: list[dict] = []


def add(**kw):
    LESSONS.append(kw)


# ----- Phase 0 -----
add(
    id="0.1",
    phase=0,
    title="Log in and see where you are",
    heading="Lesson 0.1 - Log in and see where you are",
    steps=[
        S("mission", "Get into the student account",
          body="Open PowerShell. Log in. Find tenant, subscription, and user in the live JSON. Do not start by reading a long page.",
          pass3_body="Log in with Azure CLI and identify tenant, subscription, and user from the live output."),
        S("lab", "Log in and print the account",
          body="Azure opens a browser. Pick the student account. Then look at the JSON.",
          command='az login\naz account show -o json',
          hint="az login, then az account show -o json",
          look_for=["user.name", "tenantId", "id", "name"],
          check="logged_in",
          fail_hint="Install Azure CLI if az is missing. Pick the Azure for Students account in the browser."),
        S("lab", "Print it as a table, then query names",
          body="Same account, two more views. --query is how you stop drowning in JSON.",
          command='az account show -o table\naz account show --query "{subscription:name, tenant:tenantId, user:user.name}" -o table',
          hint="az account show -o table, then the --query form from the roadmap",
          check="logged_in"),
        S("explain", "Login stored tokens on your PC",
          body="az login did not open Azure. It stored tokens on your PC. Every later az command sends those tokens to Azure Resource Manager. The portal does the same thing with clicks.",
          stack="Spring Boot will later use DefaultAzureCredential the same way: a token, not a portal click.",
          depth="ARM is the control plane. The CLI, the portal, and later your pipeline all talk to ARM."),
        S("check", "Point at the four fields",
          body="Without guessing, point at tenant, subscription, and user in the output.",
          check="logged_in"),
        S("read", "Read after you have seen it",
          body="Only now open the official pages.",
          links=[
              {"label": "Get started with Azure CLI", "url": "https://learn.microsoft.com/cli/azure/get-started-with-azure-cli"},
              {"label": "Query CLI output with JMESPath", "url": "https://learn.microsoft.com/cli/azure/query-azure-cli"},
          ]),
    ],
)

add(
    id="0.2",
    phase=0,
    title="Regions are not all equal on this account",
    heading="Lesson 0.2 - Regions are not all equal on this account",
    steps=[
        S("mission", "Find the regions this subscription actually allows",
          body="Click Next for each command. First list every region with az account list-locations. Then run the policy query that prints the regions this subscription allows for real resources. Then set $LOCATION = \"centralindia\".",
          pass3_body="Discover allowed resource regions on this student subscription and set $LOCATION."),
        S("lab", "List every region name",
          body="You will see a long list. That list is a trap on a student subscription.",
          command='az account list-locations --query "[].name" -o tsv',
          hint="az account list-locations with a --query for names",
          look_for=["southindia", "eastus", "centralindia"],
          check="self"),
        S("lab", "Ask policy what resources may use",
          body="A resource group can live in many regions. Storage, Key Vault, MySQL and AKS can only go in the student policy list.",
          command='az policy assignment list --query "[?displayName==\'Allowed resource deployment regions\'].parameters.listOfAllowedLocations.value" -o tsv',
          hint="az policy assignment list, filter the Allowed resource deployment regions assignment",
          look_for=["centralindia", "eastasia", "indiasouthcentral", "koreacentral", "malaysiawest"],
          check="self"),
        S("lab", "Set $LOCATION",
          body="Never pass the word LOCATION. In PowerShell it must be a variable.",
          command='$LOCATION = "centralindia"',
          hint='$LOCATION = "centralindia"',
          check="self",
          fail_hint="If you typed LOCATION=centralindia, that is bash. PowerShell needs $LOCATION."),
        S("break", "The LOCATION trap",
          body="If a later command fails with a location error, check whether you passed the literal word LOCATION.",
          question="What is the difference between a region that can hold a resource group and a region that can hold a storage account on this subscription?",
          check="self"),
        S("explain", "Two region lists",
          body="az account list-locations shows many regions. Those work for the group only. Resources must be in the student policy list. Use centralindia unless a later SKU is missing there.",
          stack="AKS, MySQL, Key Vault and storage in later phases all inherit this $LOCATION."),
    ],
)

add(
    id="0.3",
    phase=0,
    title="Create a resource group and look at the hierarchy",
    heading="Lesson 0.3 - Create a resource group and look at the hierarchy",
    steps=[
        S("mission", "Create rg-p0-basics and read its id",
          body="A resource group is a folder for resources that share a lifecycle. Create it, tag it, then prove the id contains your subscription and the group name.",
          pass3_body="Create the Phase 0 resource group in $LOCATION with the roadmap tags, then inspect its ARM id."),
        S("lab", "Create and show the group",
          body="Keep one PowerShell window so $LOCATION and $RG stay alive.",
          command='$RG = "rg-p0-basics"\naz group create -n $RG -l $LOCATION --tags owner=lazaro phase=0\naz group show -n $RG -o json',
          hint="Set $RG, az group create with location and tags, then az group show",
          check="group_exists:rg-p0-basics",
          fail_hint="If create failed, check $LOCATION is centralindia and you are logged in."),
        S("lab", "List groups, then filter by tag",
          command='az group list -o table\naz group list --query "[?tags.phase==\'0\'].{name:name, location:location}" -o table',
          hint="az group list, then --query on tags.phase",
          check="group_exists:rg-p0-basics"),
        S("look", "Read the ARM id",
          body="Run az group show -n $RG --query id -o tsv. The path contains your subscription ID and rg-p0-basics.",
          command='az group show -n $RG --query id -o tsv',
          hint="az group show --query id",
          look_for=["/subscriptions/", "rg-p0-basics"],
          check="group_exists:rg-p0-basics"),
        S("explain", "Delete the group and everything in it goes away",
          body="That is why every lab in this roadmap uses one group. Tenant owns the subscription. The subscription owns resource groups. Resource groups own resources.",
          stack="Later, rg-p3-data, rg-p6-aks and rg-capstone are the same idea."),
        S("read", "Read after the check",
          links=[{"label": "What is Azure Resource Manager", "url": "https://learn.microsoft.com/azure/azure-resource-manager/management/overview"}]),
    ],
)

add(
    id="0.4",
    phase=0,
    title="Create a storage account and inspect it three ways",
    heading="Lesson 0.4 - Create a storage account and inspect it three ways",
    steps=[
        S("mission", "Create a storage account, then break the name rules",
          body="Storage account names are globally unique, lowercase, 3-24 characters, letters and numbers only. Create a valid one, inspect it, then try Bad_Name.",
          pass3_body="Create a tagged Standard_LRS storage account in rg-p0-basics, inspect it, then cause a naming failure on purpose."),
        S("lab", "Create the account",
          command='$ST = "stlazarop0$(Get-Random -Maximum 99999)"\naz storage account create -n $ST -g $RG -l $LOCATION --sku Standard_LRS --tags owner=lazaro phase=0',
          hint="Random suffix on the name, az storage account create with Standard_LRS",
          check="storage_in_group:rg-p0-basics",
          fail_hint="Name must be lowercase letters and numbers only. Keep $RG and $LOCATION set."),
        S("look", "Inspect it three ways",
          command='az storage account show -n $ST -g $RG -o table\naz storage account show -n $ST -g $RG -o json\naz resource list -g $RG -o table\naz resource list -g $RG --query "[].{name:name, type:type, location:location}" -o table',
          hint="show as table, show as json, resource list, resource list with --query",
          look_for=["sku", "location", "Microsoft.Storage/storageAccounts"],
          check="storage_in_group:rg-p0-basics"),
        S("break", "Bad_Name must fail",
          body="Run the create with a name that breaks the rules. Read the error. That error is the lesson.",
          command='az storage account create -n "Bad_Name" -g $RG -l $LOCATION --sku Standard_LRS',
          hint='az storage account create -n "Bad_Name" ...',
          question="Why did Bad_Name fail, and why does a storage account name have to be globally unique?",
          check="self"),
        S("explain", "The account is a resource inside the group",
          body="az resource list shows the storage account as one resource in rg-p0-basics. The group is the lifecycle. The account is the thing your app will later talk to.",
          stack="document-service will upload blobs to an account like this, using identity, not a key in YAML."),
        S("read", "Price one account",
          body="Skim the pricing calculator and price one Standard_LRS storage account in Central India.",
          links=[{"label": "Azure pricing calculator", "url": "https://azure.microsoft.com/pricing/calculator/"}]),
    ],
)

add(
    id="0.5",
    phase=0,
    title="Lock the group, then try to delete it",
    heading="Lesson 0.5 - Lock the group, then try to delete it",
    steps=[
        S("mission", "Make delete fail, then tear the lab down",
          body="Put a CanNotDelete lock on the group, try to delete the group, read the failure, remove the lock, then delete the group yourself.",
          pass3_body="Lock rg-p0-basics, prove delete fails, remove the lock, delete the group."),
        S("lab", "Create the lock",
          command='az lock create -n no-delete -g $RG --lock-type CanNotDelete\naz lock list -g $RG -o table',
          hint="az lock create --lock-type CanNotDelete, then az lock list",
          check="lock_exists:rg-p0-basics:no-delete"),
        S("break", "Delete must fail",
          command="az group delete -n $RG --yes",
          hint="az group delete -n $RG --yes",
          question="What did the lock stop, and what did it not stop?",
          check="group_exists:rg-p0-basics",
          fail_hint="If the group disappeared, the lock was not in place. Recreate the group only if you still need this lesson."),
        S("teardown", "Remove the lock and delete the group",
          body="You run these commands. The app will not delete Azure resources for you.",
          command='az lock delete -n no-delete -g $RG\naz group delete -n $RG --yes --no-wait\naz group list --query "[?name==\'rg-p0-basics\'].name" -o tsv',
          hint="az lock delete, then az group delete --yes --no-wait",
          check="group_missing:rg-p0-basics"),
        S("explain", "CanNotDelete is a safety rail",
          body="The lock blocked delete. After you removed it, delete worked. Storage in that group went away with the group.",
          stack="Production groups often carry locks so a pipeline mistake cannot wipe Key Vault."),
        S("read", "Read after the check",
          links=[{"label": "Lock resources", "url": "https://learn.microsoft.com/azure/azure-resource-manager/management/lock-resources"}]),
    ],
)

add(
    id="0.6",
    phase=0,
    title="Protect the student credit",
    heading="Lesson 0.6 - Protect the student credit",
    steps=[
        S("mission", "Find remaining credit and list leftovers",
          body="Use the portal to look. Use the CLI to list. A forgotten AKS cluster can burn the $100 credit.",
          pass3_body="Find remaining student credit, list every group and resource, and set a budget or a weekly reminder."),
        S("lab", "Portal: credit, cost, budgets",
          body="1. Subscriptions > your subscription > Overview: write down remaining credit.\n2. Cost Management > Cost analysis: group by resource group.\n3. Create budget alerts at $10, $25 and $50, or set a weekly calendar reminder if budgets are not supported.",
          check="self"),
        S("lab", "CLI leftover list",
          command='az group list --query "[].{name:name, location:location}" -o table\naz resource list --query "[].{name:name, type:type, rg:resourceGroup}" -o table',
          hint="az group list and az resource list with --query",
          check="self"),
        S("explain", "Credit is the real budget",
          body="When credit runs out, resources stop. That protects you from a bill and can also end the learning early. One resource group per lab, tags, weekend credit check.",
          stack="Phase 6 AKS and Phase 4 MySQL are the expensive ones. Stop them when idle."),
        S("read", "Read after the check",
          links=[{"label": "Create and manage budgets", "url": "https://learn.microsoft.com/azure/cost-management-billing/costs/tutorial-acm-create-budgets"}]),
    ],
)

add(
    id="0.7",
    phase=0,
    title="Write the hierarchy in your own words",
    heading="Lesson 0.7 - Write the hierarchy in your own words",
    steps=[
        S("mission", "Write five sentences from what you already did",
          body="No new Azure resources. Use what you saw in Lessons 0.1 to 0.6.",
          pass3_body="Explain the hierarchy, centralindia, ARM, CanNotDelete, and where credit lives, without looking at earlier screens."),
        S("notes", "Your words",
          body="Write one sentence each: tenant vs subscription vs resource group vs resource; why centralindia is required for resources; what ARM is; what a CanNotDelete lock does; where you look when the credit drops.",
          check="self"),
        S("explain", "Phase 0 done when",
          body="You can explain the hierarchy, list and filter with az and --query, know where credit lives, and rg-p0-basics is deleted. Skip management groups and Policy authoring if you are short on time.",
          stack="Every later phase assumes this hierarchy."),
    ],
)


def write_all():
    # imported lessons from later phases are appended before write
    for lesson in LESSONS:
        phase_dir = CONTENT / f"phase-{lesson['phase']:02d}"
        phase_dir.mkdir(parents=True, exist_ok=True)
        num = lesson["id"].split(".")[1]
        path = phase_dir / f"lesson-{int(num):02d}.toml"
        path.write_text(emit_lesson(lesson), encoding="utf-8")
    print(f"wrote {len(LESSONS)} lessons")


if __name__ == "__main__":
    write_all()
