# Phases 1-10. Imported by build_content.py. Does not edit the roadmap.
from write_lessons import S, add

SKU_HELPER = r'''(az vm list-skus -l $LOCATION --resource-type virtualMachines -o json | ConvertFrom-Json) |
  Where-Object {
    $_.name -match '^Standard_(B[12]|D2)' -and
    -not ($_.restrictions | Where-Object { $_.type -eq 'Location' }) -and
    ($_.capabilities | Where-Object name -eq 'CpuArchitectureType').value -eq 'x64'
  } |
  Select-Object name,
    @{N='vCPU';E={($_.capabilities | Where-Object name -eq 'vCPUs').value}},
    @{N='RAM_GB';E={($_.capabilities | Where-Object name -eq 'MemoryGB').value}},
    @{N='BlockedZones';E={($_.restrictions.restrictionInfo.zones) -join ','}} |
  Sort-Object {[int]$_.vCPU}, {[double]$_.RAM_GB} |
  Format-Table -AutoSize'''

# ----- Phase 1 -----
add(
    id="1.1", phase=1, title="See who you are, and what Azure already granted you",
    heading="Lesson 1.1 - See who you are, and what Azure already granted you",
    steps=[
        S("mission", "Create the identity lab group and list your roles",
          body="Create rg-p1-identity. Copy your user principal name from az ad signed-in-user show. Do not type your Gmail address.",
          pass3_body="Create rg-p1-identity, show the signed-in user, store the object id in $ME, list role assignments."),
        S("lab", "Group, user, roles",
          command='$RG = "rg-p1-identity"\n$LOCATION = "centralindia"\naz group create -n $RG -l $LOCATION --tags owner=lazaro phase=1\n\naz ad signed-in-user show --query "{name:displayName, upn:userPrincipalName, id:id}" -o table\n$ME = (az ad signed-in-user show --query id -o tsv).Trim()\naz role assignment list --assignee $ME --all -o table',
          hint="Create the group, show signed-in user, set $ME, list role assignments --all",
          look_for=["userPrincipalName", "GUID in $ME", "Owner or Contributor"],
          check="group_exists:rg-p1-identity"),
        S("explain", "You already have a role somewhere",
          body="The role assignment list is not empty because Azure for Students made you powerful in this tenant. Later you will see that Owner still does not automatically read blob data.",
          stack="document-service will not use your user account in AKS. It will use a managed identity."),
        S("read", "Read after the check",
          links=[
              {"label": "What is Microsoft Entra ID", "url": "https://learn.microsoft.com/entra/fundamentals/what-is-entra"},
              {"label": "Azure roles vs Microsoft Entra roles", "url": "https://learn.microsoft.com/azure/role-based-access-control/rbac-and-directory-admin-roles"},
          ]),
    ],
)

add(
    id="1.2", phase=1, title="Create storage, then try to read blobs with login only",
    heading="Lesson 1.2 - Create storage, then try to read blobs with login only",
    steps=[
        S("mission", "Make blob list fail with your identity",
          body="Create storage, create a container, then list blobs with --auth-mode login. A 403 is the lesson working.",
          pass3_body="Create storage in rg-p1-identity, create container demo, list blobs with login only, then list again without --auth-mode login."),
        S("lab", "Create storage and try data-plane list",
          command='$ST = "stlazarop1$(Get-Random -Maximum 99999)"\naz storage account create -n $ST -g $RG -l $LOCATION --sku Standard_LRS --allow-blob-public-access false --tags owner=lazaro phase=1\n$ST_ID = (az storage account show -n $ST -g $RG --query id -o tsv).Trim()\n\naz storage account show -n $ST -g $RG --query "{name:name, id:id}" -o table\naz storage container create --account-name $ST -n demo --auth-mode login\naz storage blob list --account-name $ST -c demo --auth-mode login -o table',
          hint="Create the account, save $ST_ID, create container demo, blob list --auth-mode login",
          check="storage_in_group:rg-p1-identity"),
        S("break", "403 is success for this lesson",
          body="az storage account show and container create use control-plane actions. blob list --auth-mode login uses a dataAction. Owner does not automatically grant dataActions.",
          question="Why can you create a container and still fail to list blobs?",
          check="self"),
        S("break", "Keys bypass RBAC",
          body="Run blob list again without --auth-mode login. That path falls back to the storage account key and returns [].",
          command="az storage blob list --account-name $ST -c demo -o json",
          hint="blob list without --auth-mode login",
          question="Why did the key path succeed when login failed?",
          check="self"),
        S("explain", "Two planes",
          body="Always pass --auth-mode login when you mean use my identity. Keys skip RBAC. Most 403s in this stack are this lesson.",
          stack="If document-service uses a key, you never see this 403. If it uses identity, you will.",
          depth="Control plane = manage the account. Data plane = read or write blobs."),
        S("read", "Read after the check",
          links=[
              {"label": "What is Azure RBAC", "url": "https://learn.microsoft.com/azure/role-based-access-control/overview"},
              {"label": "Azure built-in roles", "url": "https://learn.microsoft.com/azure/role-based-access-control/built-in-roles"},
          ]),
    ],
)

add(
    id="1.3", phase=1, title="Grant yourself the data-plane role, then read blobs",
    heading="Lesson 1.3 - Grant yourself the data-plane role, then read blobs",
    steps=[
        S("mission", "Grant Storage Blob Data Contributor and upload hello.txt",
          body="Assign the data-plane role on $ST_ID. Wait 1-5 minutes. Upload and list with --auth-mode login.",
          pass3_body="Grant yourself Storage Blob Data Contributor on the storage account, wait, upload hello.txt with login auth."),
        S("lab", "Role, wait, upload",
          command='az role assignment create --assignee $ME --role "Storage Blob Data Contributor" --scope $ST_ID\naz role assignment list --scope $ST_ID -o table\n\nSet-Content -Path hello.txt -Value "hello from phase 1"\naz storage blob upload --account-name $ST -c demo -n hello.txt -f hello.txt --auth-mode login\naz storage blob list --account-name $ST -c demo --auth-mode login -o table',
          hint="role assignment create on $ST_ID, wait, upload with --auth-mode login",
          look_for=["hello.txt in the blob list"],
          check="self",
          fail_hint="RBAC can take a few minutes. Retry the upload. Keep --auth-mode login."),
        S("explain", "The same command now works",
          body="Nothing in the blob command changed except the role on that one resource. Scope matters.",
          stack="Later the pod identity gets this same role on one storage account, not on the whole subscription."),
    ],
)

add(
    id="1.4", phase=1, title="Create a managed identity: an identity with no password",
    heading="Lesson 1.4 - Create a managed identity: an identity with no password",
    steps=[
        S("mission", "Create id-orders and grant it the blob role",
          body="A managed identity has no password. Azure holds the credential. Give it Storage Blob Data Contributor on $ST_ID.",
          pass3_body="Create user-assigned identity id-orders, grant Storage Blob Data Contributor on the storage account."),
        S("lab", "Create identity and assign role",
          command='az identity create -n id-orders -g $RG\naz identity show -n id-orders -g $RG -o json\n$PRINCIPAL_ID = (az identity show -n id-orders -g $RG --query principalId -o tsv).Trim()\n$CLIENT_ID = (az identity show -n id-orders -g $RG --query clientId -o tsv).Trim()\n\naz role assignment create --assignee-object-id $PRINCIPAL_ID --assignee-principal-type ServicePrincipal `\n  --role "Storage Blob Data Contributor" --scope $ST_ID\naz role assignment list --scope $ST_ID -o table',
          hint="az identity create, save principalId and clientId, role assignment with ServicePrincipal",
          look_for=["principalId", "clientId", "role assignment on $ST_ID"],
          check="identity_exists:rg-p1-identity:id-orders"),
        S("explain", "No password in YAML",
          body="principalId is who RBAC sees. clientId is what the VM or pod asks for. There is still no secret to leak.",
          stack="Workload Identity in Phase 6 is this idea on AKS."),
        S("read", "Read after the check",
          links=[{"label": "What are managed identities", "url": "https://learn.microsoft.com/entra/identity/managed-identities-azure-resources/overview"}]),
    ],
)

add(
    id="1.5", phase=1, title="Put the identity on a VM and fetch a token with no password",
    heading="Lesson 1.5 - Put the identity on a VM and fetch a token with no password",
    steps=[
        S("mission", "SSH to a VM and list blobs with a metadata token",
          body="Pick an available SKU. Create vm-id with id-orders. On the VM, get a token from 169.254.169.254 and list the demo container.",
          pass3_body="Attach id-orders to a VM, fetch a storage token from IMDS, list blobs with that token."),
        S("lab", "Find an available SKU",
          body="Do not hardcode Standard_B1s. Student accounts often hit SkuNotAvailable.",
          command=SKU_HELPER,
          hint="Run the SKU helper from the roadmap Tools section",
          check="self"),
        S("lab", "Create the VM and SSH",
          command='$SKU = "<cheapest-sku-from-table>"\naz vm create -g $RG -n vm-id --image Ubuntu2404 --size $SKU `\n  --assign-identity id-orders `\n  --admin-username azureuser --generate-ssh-keys `\n  --public-ip-sku Standard\n\n$VMIP = (az vm show -d -g $RG -n vm-id --query publicIps -o tsv).Trim()\nssh azureuser@$VMIP',
          hint="az vm create with --assign-identity id-orders, then ssh",
          check="self",
          fail_hint="If SSH times out, your public IP may have changed. Recreate or fix the NSG in later phases."),
        S("lab", "On the VM: token, then blob list",
          body="These two blocks run on the VM in bash, not in PowerShell.",
          command='CLIENT_ID="<paste the client id from your PowerShell window>"\ncurl -s -H Metadata:true \\\n  "http://169.254.169.254/metadata/identity/oauth2/token?api-version=2018-02-01&resource=https%3A%2F%2Fstorage.azure.com%2F&client_id=${CLIENT_ID}"\n\nTOKEN="<paste access_token>"\nACCOUNT="<paste your storage account name>"\ncurl -sS -i -H "Authorization: Bearer ${TOKEN}" -H "x-ms-version: 2020-10-02" \\\n  "https://${ACCOUNT}.blob.core.windows.net/demo?restype=container&comp=list"',
          hint="IMDS token URL with client_id, then curl blob list with Bearer token and restype=container",
          look_for=["HTTP/1.1 200 OK", "hello.txt"],
          check="self"),
        S("explain", "The VM asked Azure for a token",
          body="No password was stored on the VM. IMDS at 169.254.169.254 issued a token for id-orders. That is the same shape as Workload Identity later.",
          stack="DefaultAzureCredential on your laptop uses az login. In Azure it uses managed identity. Same Java code."),
        S("read", "Read after the check",
          links=[{"label": "Credential chains in the Azure Identity library for Java", "url": "https://learn.microsoft.com/azure/developer/java/sdk/authentication/credential-chains"}]),
    ],
)

add(
    id="1.6", phase=1, title="Optional: a second user, a group, and Reader",
    heading="Lesson 1.6 - Optional: a second user, a group, and Reader",
    optional=True, must_do=False, xp=25,
    steps=[
        S("mission", "Optional: group + Reader on the lab group",
          body="Skip if short on time. Student tenants often block creating a second user or a service principal."),
        S("lab", "Group and Reader",
          command='az ad group create --display-name grp-readers --mail-nickname grp-readers\n$GROUP = (az ad group show --group grp-readers --query id -o tsv).Trim()\n# Create the user in the portal: Entra ID > Users > New user. Copy the object ID.\n# az ad group member add --group grp-readers --member-id <user-object-id>\n$RG_ID = (az group show -n $RG --query id -o tsv).Trim()\naz role assignment create --assignee-object-id $GROUP --assignee-principal-type Group `\n  --role Reader --scope $RG_ID',
          hint="Create grp-readers, assign Reader on the resource group id",
          check="self"),
        S("read", "Read if you do this lesson",
          links=[{"label": "Application and service principal objects", "url": "https://learn.microsoft.com/entra/identity-platform/app-objects-and-service-principals"}]),
    ],
)

add(
    id="1.7", phase=1, title="Tear down",
    heading="Lesson 1.7 - Tear down",
    steps=[
        S("teardown", "Delete rg-p1-identity the same day",
          body="The VM costs money while it exists. You run the delete. Also delete the optional test user and grp-readers if you created them.",
          command="az group delete -n $RG --yes --no-wait",
          hint="az group delete -n rg-p1-identity --yes --no-wait",
          check="group_missing:rg-p1-identity"),
        S("notes", "Phase 1 in your words",
          body="Why can Owner manage a storage account and still fail to read blobs? What did the VM use instead of a password?"),
        S("explain", "Must do",
          body="Control plane vs data plane, --auth-mode login, user-assigned identity, role at resource scope, VM token from metadata, DefaultAzureCredential chain."),
    ],
)

# ----- Phase 2 -----
add(
    id="2.1", phase=2, title="Draw a network before Azure draws it for you",
    heading="Lesson 2.1 - Draw a network before Azure draws it for you",
    steps=[
        S("mission", "Draw the VNet on paper first",
          body="VNet 10.10.0.0/16. snet-app 10.10.1.0/24 for the VM. snet-pe 10.10.2.0/24 for the private endpoint. NSG on snet-app: SSH only from your IP."),
        S("notes", "Draw it",
          body="Sketch laptop, public blob endpoint, VM in snet-app, private endpoint in snet-pe, private DNS. Then continue."),
        S("read", "Read after you have drawn it",
          links=[{"label": "What is Azure Virtual Network", "url": "https://learn.microsoft.com/azure/virtual-network/virtual-networks-overview"}]),
    ],
)

add(
    id="2.2", phase=2, title="Create the VNet, subnets and NSG",
    heading="Lesson 2.2 - Create the VNet, subnets and NSG",
    steps=[
        S("mission", "Build vnet-learn and lock SSH to your IP",
          pass3_body="Create rg-p2-network, VNet, two subnets, NSG allowing SSH only from your public IP."),
        S("lab", "VNet, subnets, NSG",
          command='$RG = "rg-p2-network"\n$LOCATION = "centralindia"\naz group create -n $RG -l $LOCATION --tags owner=lazaro phase=2\n\naz network vnet create -g $RG -n vnet-learn --address-prefixes 10.10.0.0/16 `\n  --subnet-name snet-app --subnet-prefixes 10.10.1.0/24\naz network vnet subnet create -g $RG --vnet-name vnet-learn -n snet-pe --address-prefixes 10.10.2.0/24\n\n$MYIP = (Invoke-RestMethod https://api.ipify.org)\naz network nsg create -g $RG -n nsg-app\naz network nsg rule create -g $RG --nsg-name nsg-app -n allow-ssh-myip --priority 100 `\n  --source-address-prefixes "$MYIP/32" --destination-port-ranges 22 --protocol Tcp --access Allow\naz network vnet subnet update -g $RG --vnet-name vnet-learn -n snet-app --network-security-group nsg-app',
          hint="Create group, vnet with snet-app, add snet-pe, NSG rule for your IP /32, attach NSG to snet-app",
          check="vnet_exists:rg-p2-network:vnet-learn"),
        S("look", "Confirm the NSG",
          body="snet-app shows nsg-app, and the allow rule source is your IP with /32.",
          check="self"),
        S("explain", "Default deny, one hole",
          body="The NSG is not a firewall appliance. It is a rule list on the subnet. SSH from anywhere else should fail.",
          stack="AKS nodes sit in subnets with NSGs too."),
        S("read", "Read after the check",
          links=[{"label": "Network security groups", "url": "https://learn.microsoft.com/azure/virtual-network/network-security-groups-overview"}]),
    ],
)

add(
    id="2.3", phase=2, title="Put a VM in the app subnet and SSH in",
    heading="Lesson 2.3 - Put a VM in the app subnet and SSH in",
    steps=[
        S("mission", "SSH in and read the private IP",
          body="Reuse $SKU from Phase 1 or run the SKU helper. --nsg '\"\"' stops Azure creating a second NSG on the NIC."),
        S("lab", "Create vm-test and SSH",
          command='$SKU = "<available-sku-from-list-skus>"\naz vm create -g $RG -n vm-test --image Ubuntu2404 --size $SKU `\n  --vnet-name vnet-learn --subnet snet-app --admin-username azureuser --generate-ssh-keys `\n  --nsg \'""\' --public-ip-sku Standard\n\n$VMIP = (az vm show -d -g $RG -n vm-test --query publicIps -o tsv).Trim()\naz vm show -d -g $RG -n vm-test --query "{public:publicIps, private:privateIps}" -o table\nssh azureuser@$VMIP',
          hint="az vm create into snet-app with --nsg '\"\"', then ssh",
          check="self"),
        S("lab", "On the VM",
          command="hostname\nip addr show\nnslookup azure.microsoft.com\nexit",
          hint="hostname, ip addr show, nslookup, exit",
          look_for=["private IP in 10.10.1.0/24"],
          check="self"),
        S("explain", "Two addresses",
          body="Public IP is how you SSH from the laptop. Private IP is how the VNet talks. Later the private endpoint also gets a private IP."),
    ],
)

add(
    id="2.4", phase=2, title="Create storage and reach it the public way first",
    heading="Lesson 2.4 - Create storage and reach it the public way first",
    steps=[
        S("mission", "See the public DNS answer before you hide the account",
          body="Create storage, grant yourself the data role, nslookup from the laptop and from the VM. Both should still be public for now."),
        S("lab", "Storage, role, public lookup",
          command='$ST = "stlazarop2$(Get-Random -Maximum 99999)"\naz storage account create -n $ST -g $RG -l $LOCATION --sku Standard_LRS --allow-blob-public-access false --tags owner=lazaro phase=2\n$ST_ID = (az storage account show -n $ST -g $RG --query id -o tsv).Trim()\n$ME = (az ad signed-in-user show --query id -o tsv).Trim()\naz role assignment create --assignee $ME --role "Storage Blob Data Contributor" --scope $ST_ID\n\nnslookup "$ST.blob.core.windows.net"\naz storage container create --account-name $ST -n demo --auth-mode login',
          hint="Create storage, save $ST_ID, grant blob role, nslookup, create container demo",
          check="storage_in_group:rg-p2-network"),
        S("look", "VM lookup is still public",
          body="On the VM: nslookup <storage-account>.blob.core.windows.net. Write down the IP. You will compare it after the private endpoint.",
          check="self"),
        S("explain", "Public path first",
          body="You cannot see the DNS split until you have a baseline. Right now laptop and VM both see a public IP."),
    ],
)

add(
    id="2.5", phase=2, title="Add a private endpoint and a private DNS zone",
    heading="Lesson 2.5 - Add a private endpoint and a private DNS zone",
    steps=[
        S("mission", "Give blob a private IP in snet-pe",
          pass3_body="Create privatelink.blob.core.windows.net, link it to vnet-learn, create pe-blob, attach the DNS zone group."),
        S("lab", "Private DNS and private endpoint",
          command='az network private-dns zone create -g $RG -n privatelink.blob.core.windows.net\naz network private-dns link vnet create -g $RG -z privatelink.blob.core.windows.net `\n  -n link-vnet-learn -v vnet-learn -e false\n\naz network private-endpoint create -g $RG -n pe-blob --vnet-name vnet-learn --subnet snet-pe `\n  --private-connection-resource-id $ST_ID --group-id blob --connection-name pe-blob-conn\naz network private-endpoint dns-zone-group create -g $RG --endpoint-name pe-blob -n default `\n  --private-dns-zone privatelink.blob.core.windows.net --zone-name blob\n\naz network private-dns record-set a list -g $RG -z privatelink.blob.core.windows.net -o table',
          hint="private DNS zone, VNet link, private endpoint on snet-pe group-id blob, DNS zone group, list A records",
          look_for=["A record IP starts with 10.10.2."],
          check="self"),
        S("explain", "Private endpoint without private DNS still fails later",
          body="The endpoint gives a private IP. The zone makes the blob hostname resolve to that IP inside the VNet. Miss the DNS piece and the VM still tries the public path.",
          stack="AKS pods use the same DNS story to reach private storage."),
        S("read", "Read after the check",
          links=[
              {"label": "What is a private endpoint", "url": "https://learn.microsoft.com/azure/private-link/private-endpoint-overview"},
              {"label": "Private endpoint DNS integration", "url": "https://learn.microsoft.com/azure/private-link/private-endpoint-dns-integration"},
              {"label": "Private endpoint DNS zone names", "url": "https://learn.microsoft.com/azure/private-link/private-endpoint-dns"},
          ]),
    ],
)

add(
    id="2.6", phase=2, title="Prove the DNS split, then close the public door",
    heading="Lesson 2.6 - Prove the DNS split, then close the public door",
    steps=[
        S("mission", "Laptop public, VM 10.10.2.x, then disable public access",
          pass3_body="Prove the DNS split, disable public network access, show the laptop data-plane call fails."),
        S("look", "Two nslookups",
          body="Laptop: nslookup $ST.blob.core.windows.net. VM: nslookup the same name. Laptop sees a public IP. VM sees 10.10.2.x.",
          command='nslookup "$ST.blob.core.windows.net"',
          check="self"),
        S("break", "Close the public door",
          command='az storage account update -n $ST -g $RG --public-network-access Disabled\naz storage blob list --account-name $ST -c demo --auth-mode login -o table',
          hint="Disable public network access, then blob list from the laptop",
          question="Why does the laptop fail now, while the VM can still resolve 10.10.2.x?",
          check="self"),
        S("explain", "Same hostname, two worlds",
          body="Private DNS changed the answer inside the VNet. Disabling public access closed the laptop path. Identity is still required on both paths."),
    ],
)

add(
    id="2.7", phase=2, title="Name the other two doors, then tear down",
    heading="Lesson 2.7 - Name the other two doors, then tear down",
    steps=[
        S("explain", "The other two doors",
          body="Public endpoint + firewall rules: the service stays public, only listed IPs or VNets enter. Service endpoints: the subnet is allowed into the public service. Traffic still uses the public endpoint. There is no private IP in your VNet."),
        S("notes", "Draw the AKS path",
          body="Draw the path from an AKS pod to a private storage account, including DNS. Note why a private endpoint without private DNS fails after public access is disabled."),
        S("teardown", "Delete rg-p2-network today",
          body="The VM and private endpoint cost money while they exist.",
          command="az group delete -n $RG --yes --no-wait",
          hint="az group delete -n rg-p2-network --yes --no-wait",
          check="group_missing:rg-p2-network"),
    ],
)
