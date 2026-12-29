# Phases 3-10. Imported by build_content.py. Does not edit the roadmap.
from write_lessons import S, add

# ----- Phase 3 -----
add(
    id="3.1", phase=3, title="Create storage and upload a blob with your identity",
    heading="Lesson 3.1 - Create storage and upload a blob with your identity",
    steps=[
        S("mission", "Upload hello.txt with --auth-mode login",
          pass3_body="Create rg-p3-data, a TLS1_2 storage account, grant Storage Blob Data Contributor, upload with login auth."),
        S("lab", "Group, storage, role, upload",
          command='$RG = "rg-p3-data"\n$LOCATION = "centralindia"\naz group create -n $RG -l $LOCATION --tags owner=lazaro phase=3\n$ME = (az ad signed-in-user show --query id -o tsv).Trim()\n\n$ST = "stlazarop3$(Get-Random -Maximum 99999)"\naz storage account create -n $ST -g $RG -l $LOCATION --sku Standard_LRS --kind StorageV2 `\n  --allow-blob-public-access false --min-tls-version TLS1_2 --tags owner=lazaro phase=3\n$ST_ID = (az storage account show -n $ST -g $RG --query id -o tsv).Trim()\naz role assignment create --assignee $ME --role "Storage Blob Data Contributor" --scope $ST_ID\n\naz storage container create --account-name $ST -n documents --auth-mode login\nSet-Content -Path hello.txt -Value "hello"\naz storage blob upload --account-name $ST -c documents -n hello.txt -f hello.txt --auth-mode login\naz storage blob list --account-name $ST -c documents --auth-mode login -o table',
          hint="Create group and storage, grant blob data role, wait, container documents, upload hello.txt with --auth-mode login",
          check="storage_in_group:rg-p3-data",
          fail_hint="Wait for RBAC. Keep --auth-mode login."),
        S("explain", "Identity, not a key",
          body="The upload used your Entra token. No account key in the command.",
          stack="document-service will do this upload with a managed identity later."),
        S("read", "Read after the check",
          links=[{"label": "Introduction to Blob Storage", "url": "https://learn.microsoft.com/azure/storage/blobs/storage-blobs-introduction"}]),
    ],
)

add(
    id="3.2", phase=3, title="Delete a blob, then recover it",
    heading="Lesson 3.2 - Delete a blob, then recover it",
    steps=[
        S("mission", "Turn on retention, delete hello.txt, find the deleted entry, upload again"),
        S("lab", "Retention, delete, list deleted",
          command='az storage account blob-service-properties update --account-name $ST -g $RG `\n  --enable-delete-retention true --delete-retention-days 7 --enable-versioning true\n\naz storage blob delete --account-name $ST -c documents -n hello.txt --auth-mode login\naz storage blob list --account-name $ST -c documents --auth-mode login --include d -o table',
          hint="Enable delete retention and versioning, delete the blob, list with --include d",
          check="self"),
        S("break", "The blob is gone from the live list",
          body="List without --include d. Then list with --include d and find the deleted entry. Upload hello.txt again after inspecting.",
          question="What would happen to a mistaken delete if retention were off?",
          check="self"),
        S("read", "Read after the check",
          links=[{"label": "Authorize blob access with Entra ID", "url": "https://learn.microsoft.com/azure/storage/blobs/authorize-access-azure-active-directory"}]),
    ],
)

add(
    id="3.3", phase=3, title="Issue a short-lived SAS with your identity, not the account key",
    heading="Lesson 3.3 - Issue a short-lived SAS with your identity, not the account key",
    steps=[
        S("mission", "Download hello.txt with a 30-minute user delegation SAS"),
        S("lab", "Generate SAS and download",
          command='$EXPIRY = (Get-Date).ToUniversalTime().AddMinutes(30).ToString("yyyy-MM-ddTHH:mmZ")\n$SAS = (az storage blob generate-sas --account-name $ST -c documents -n hello.txt `\n  --permissions r --expiry $EXPIRY `\n  --auth-mode login --as-user --full-uri -o tsv).Trim()\nInvoke-WebRequest -Uri $SAS -OutFile hello-from-sas.txt\nGet-Content hello-from-sas.txt',
          hint="Expiry 30 minutes UTC, generate-sas --auth-mode login --as-user --full-uri, Invoke-WebRequest",
          look_for=["hello-from-sas.txt contains hello"],
          check="self"),
        S("explain", "Short-lived, user-delegated",
          body="--as-user means the SAS is signed with your identity, not the account key. When it expires, the URL dies.",
          stack="A download link for a document can be a SAS. The service still never stores the account key."),
        S("read", "Read after the check",
          links=[{"label": "User delegation SAS with the CLI", "url": "https://learn.microsoft.com/azure/storage/blobs/storage-blob-user-delegation-sas-create-cli"}]),
    ],
)

add(
    id="3.4", phase=3, title="Create a Key Vault and rotate a secret",
    heading="Lesson 3.4 - Create a Key Vault and rotate a secret",
    steps=[
        S("mission", "Create a vault with RBAC, write two versions of db-password"),
        S("lab", "Vault, role, two versions",
          command='$KV = "kv-lazaro-p3-$(Get-Random -Maximum 99999)"\naz keyvault create -n $KV -g $RG -l $LOCATION --enable-rbac-authorization true\n$KV_ID = (az keyvault show -n $KV --query id -o tsv).Trim()\naz role assignment create --assignee $ME --role "Key Vault Secrets Officer" --scope $KV_ID\n\naz keyvault secret set --vault-name $KV -n db-password --value "FirstPassword!1"\naz keyvault secret set --vault-name $KV -n db-password --value "SecondPassword!2"\naz keyvault secret list-versions --vault-name $KV -n db-password -o table\naz keyvault secret show --vault-name $KV -n db-password --query value -o tsv',
          hint="keyvault create --enable-rbac-authorization true, Secrets Officer, set secret twice, list versions",
          look_for=["two versions", "SecondPassword!2"],
          check="resource_type_in_group:rg-p3-data:Microsoft.KeyVault/vaults",
          fail_hint="Wait for RBAC after assigning Key Vault Secrets Officer."),
        S("explain", "Rotation is a new version",
          body="The secret name stayed db-password. The value changed. Apps that pin a version keep the old one. Apps that read current get the new one.",
          stack="order-service should read db-password from the vault, not from application.yml."),
        S("read", "Read after the check",
          links=[{"label": "Key Vault RBAC guide", "url": "https://learn.microsoft.com/azure/key-vault/general/rbac-guide"}]),
    ],
)

add(
    id="3.5", phase=3, title="Soft-delete a secret, recover it, then see why vault names stick",
    heading="Lesson 3.5 - Soft-delete a secret, recover it, then see why vault names stick",
    steps=[
        S("mission", "Delete and recover a secret, then delete and recover the vault"),
        S("lab", "Secret soft-delete",
          command="az keyvault secret delete --vault-name $KV -n db-password\naz keyvault secret list-deleted --vault-name $KV -o table\naz keyvault secret recover --vault-name $KV -n db-password\naz keyvault secret show --vault-name $KV -n db-password --query value -o tsv",
          hint="secret delete, list-deleted, recover, show",
          check="self"),
        S("break", "Vault soft-delete",
          body="Delete the vault, list deleted vaults, recover it immediately so Lesson 3.6 can use it. Recreating the same name fails while the deleted vault is retained.",
          command="az keyvault delete -n $KV -g $RG\naz keyvault list-deleted -o table\naz keyvault recover -n $KV",
          hint="keyvault delete, list-deleted, recover",
          question="Why does re-creating a deleted vault name fail?",
          check="self"),
        S("explain", "Soft delete is why names stick",
          body="Purge is a separate, delayed action. Recover if you still need the vault.",
          stack="A pipeline that deletes and recreates a vault with the same name will fail until purge."),
        S("read", "Read after the check",
          links=[{"label": "Soft delete", "url": "https://learn.microsoft.com/azure/key-vault/general/soft-delete-overview"}]),
    ],
)

add(
    id="3.6", phase=3, title="Put config in App Configuration, including a Key Vault reference",
    heading="Lesson 3.6 - Put config in App Configuration, including a Key Vault reference",
    steps=[
        S("mission", "Free App Configuration store, page size, Key Vault reference, feature flag",
          body="One Free tier store is allowed per subscription."),
        S("lab", "Create store and keys",
          command='$AC = "appcs-lazaro-p3-$(Get-Random -Maximum 99999)"\naz appconfig create -n $AC -g $RG -l $LOCATION --sku Free\n$AC_ID = (az appconfig show -n $AC -g $RG --query id -o tsv).Trim()\naz role assignment create --assignee $ME --role "App Configuration Data Owner" --scope $AC_ID\n\naz appconfig kv set -n $AC --key "/application/orders.page-size" --value 20 --label dev --auth-mode login --yes\naz appconfig kv set-keyvault -n $AC --key "/application/spring.datasource.password" --label dev `\n  --secret-identifier "https://$KV.vault.azure.net/secrets/db-password" --auth-mode login --yes\naz appconfig feature set -n $AC --feature new-checkout --label dev --auth-mode login --yes\naz appconfig kv list -n $AC --auth-mode login -o table',
          hint="appconfig create Free, Data Owner role, kv set, set-keyvault, feature set, kv list --auth-mode login",
          check="resource_type_in_group:rg-p3-data:Microsoft.AppConfiguration/configurationStores"),
        S("explain", "Config is not a secret store",
          body="orders.page-size is config. The password stays in Key Vault. App Configuration only holds a reference.",
          stack="Spring reads label dev and resolves the Key Vault reference at startup."),
        S("read", "Read after the check",
          links=[{"label": "What is App Configuration", "url": "https://learn.microsoft.com/azure/azure-app-configuration/overview"}]),
    ],
)

add(
    id="3.7", phase=3, title="Weekend: make document-service use all three with no secrets in YAML",
    heading="Lesson 3.7 - Weekend: make document-service use all three with no secrets in YAML",
    steps=[
        S("mission", "document-service with zero credentials in application.yml",
          body="Read db-password from Key Vault, orders.page-size from App Configuration label dev, upload and download to documents. Use Spring Cloud Azure BOM and the three starters from the roadmap."),
        S("lab", "Spring config shape",
          body="spring.config.import: optional:azureAppConfiguration is required. In tests, disable App Configuration and Key Vault so mvn verify works without Azure.",
          command="spring:\n  config:\n    import: optional:azureAppConfiguration\n  cloud:\n    azure:\n      keyvault:\n        secret:\n          property-source-enabled: true\n          property-sources:\n            - endpoint: https://<kv-name>.vault.azure.net/\n      storage:\n        blob:\n          account-name: <storage-account-name>\n      appconfiguration:\n        stores:\n          - endpoint: https://<appconfig-name>.azconfig.io\n            selects:\n              - key-filter: /application/\n                label-filter: dev",
          hint="Use the YAML from the roadmap. Replace names. No passwords.",
          check="self"),
        S("break", "Remove the blob role and restart",
          body="Remove Storage Blob Data Contributor, restart the app, watch upload fail with 403. Put the role back.",
          question="What failed: the code, or the identity's data-plane role?",
          check="self"),
        S("read", "Read after the check",
          links=[
              {"label": "Key Vault starter guide", "url": "https://learn.microsoft.com/azure/developer/java/spring-framework/configure-spring-boot-starter-java-app-with-azure-key-vault"},
              {"label": "Storage starter guide", "url": "https://learn.microsoft.com/azure/developer/java/spring-framework/configure-spring-boot-starter-java-app-with-azure-storage"},
              {"label": "App Configuration Spring Boot quickstart", "url": "https://learn.microsoft.com/azure/azure-app-configuration/quickstart-java-spring-app"},
          ]),
    ],
)

add(
    id="3.8", phase=3, title="Tear down",
    heading="Lesson 3.8 - Tear down",
    steps=[
        S("teardown", "Delete rg-p3-data",
          command="az group delete -n $RG --yes --no-wait\naz keyvault list-deleted -o table",
          hint="Delete the group, then list deleted vaults. Purge only if you need the name.",
          check="group_missing:rg-p3-data"),
        S("notes", "Phase 3 in your words",
          body="Which data-plane role does each service need? Why does re-creating a deleted vault name fail?"),
    ],
)

# ----- Phase 4 -----
add(
    id="4.1", phase=4, title="Create the server and look at what you chose",
    heading="Lesson 4.1 - Create the server and look at what you chose",
    steps=[
        S("mission", "Create MySQL 8.4 Burstable with public access for your IP only",
          body="Public vs private access is chosen at creation. Stop the server at the end of every session."),
        S("lab", "SKUs, then create",
          command='$RG = "rg-p4-mysql"\n$LOCATION = "centralindia"\naz group create -n $RG -l $LOCATION --tags owner=lazaro phase=4\n\naz mysql flexible-server list-skus -l $LOCATION --query "[0].supportedFlexibleServerEditions[?name==\'Burstable\'].supportedServerVersions[].{version:name, skus:supportedSkus[].name}" -o json\n\n$MYIP = (Invoke-RestMethod https://api.ipify.org)\n$SERVER = "mysql-lazaro-$(Get-Random -Maximum 99999)"\n\naz mysql flexible-server create -g $RG -n $SERVER -l $LOCATION `\n  --tier Burstable --sku-name Standard_B1ms --storage-size 20 --version 8.4 `\n  --admin-user lazaroadmin --admin-password \'<StrongPassword!123>\' `\n  --public-access $MYIP --tags owner=lazaro phase=4\n\naz mysql flexible-server show -g $RG -n $SERVER --query "{state:state, fqdn:fullyQualifiedDomainName, tier:sku.tier, sku:sku.name, public:network.publicNetworkAccess}" -o json',
          hint="Create group, list MySQL SKUs, create Flexible Server 8.4 Standard_B1ms with --public-access your IP",
          look_for=["fqdn", "Ready", "Public"],
          check="resource_type_in_group:rg-p4-mysql:Microsoft.DBforMySQL/flexibleServers",
          fail_hint="Replace the password placeholder. Keep $LOCATION in the student list."),
        S("explain", "Network mode is a create-time choice",
          body="You cannot casually flip public vs private later the way you flip a tag. Version 8.4 is the LTS the roadmap asks for.",
          stack="order-service JDBC URL will use the fqdn and sslMode=REQUIRED."),
        S("read", "Read after the check",
          links=[
              {"label": "MySQL Flexible Server overview", "url": "https://learn.microsoft.com/azure/mysql/flexible-server/overview"},
              {"label": "Networking concepts", "url": "https://learn.microsoft.com/azure/mysql/flexible-server/concepts-networking"},
          ]),
    ],
)

add(
    id="4.2", phase=4, title="Create the database, change a parameter, connect with TLS",
    heading="Lesson 4.2 - Create the database, change a parameter, connect with TLS",
    steps=[
        S("mission", "Create ordersdb, turn on slow_query_log, connect with SSL, then fail without SSL"),
        S("lab", "Database and parameters",
          command="az mysql flexible-server db create -g $RG -s $SERVER -d ordersdb\naz mysql flexible-server parameter show -g $RG -s $SERVER -n max_connections --query value\naz mysql flexible-server parameter set -g $RG -s $SERVER -n slow_query_log --value ON",
          hint="db create ordersdb, show max_connections, set slow_query_log ON",
          check="self"),
        S("lab", "Connect with TLS",
          body="Use Workbench, DBeaver, or mysql CLI. Host is <server>.mysql.database.azure.com, user lazaroadmin, SSL required.",
          command="SELECT @@require_secure_transport, @@max_connections;\nCREATE TABLE ping (id INT PRIMARY KEY);\nINSERT INTO ping VALUES (1);\nSELECT * FROM ping;",
          hint="SQL from the roadmap",
          check="self"),
        S("break", "SSL disabled must fail",
          body="Try the same connection with SSL disabled. It should fail.",
          question="Why does Azure MySQL refuse a cleartext connection?",
          check="self"),
        S("explain", "max_connections is a ceiling",
          body="Write down max_connections. Later Hikari pool size times replica count must stay under it."),
    ],
)

add(
    id="4.3", phase=4, title="Stop the server, start it, confirm data survived",
    heading="Lesson 4.3 - Stop the server, start it, confirm data survived",
    steps=[
        S("mission", "Stop, confirm Stopped, start, SELECT ping"),
        S("lab", "Stop and start",
          command="az mysql flexible-server stop -g $RG -n $SERVER\naz mysql flexible-server show -g $RG -n $SERVER --query state -o tsv\naz mysql flexible-server start -g $RG -n $SERVER",
          hint="stop, show state, start",
          check="self"),
        S("look", "Data survived",
          body="Reconnect and SELECT * FROM ping;",
          check="self"),
        S("explain", "Stop saves compute, not disk",
          body="A stopped server still bills for disk and auto-starts after 30 days. Delete the group when Phase 4 is done."),
    ],
)

add(
    id="4.4", phase=4, title="Restore to a point in time, into a new server",
    heading="Lesson 4.4 - Restore to a point in time, into a new server",
    steps=[
        S("mission", "Insert id=2, restore to a time before that row, then delete the restored server"),
        S("lab", "Backup list and restore",
          command='az mysql flexible-server backup list -g $RG -n $SERVER -o table\n$RESTORE_TIME = (Get-Date).ToUniversalTime().AddMinutes(-10).ToString("yyyy-MM-ddTHH:mm:ssZ")\naz mysql flexible-server restore -g $RG -n "$SERVER-restored" --source-server $SERVER `\n  --restore-time $RESTORE_TIME',
          hint="backup list, restore-time 10 minutes ago UTC, restore to $SERVER-restored",
          check="self"),
        S("lab", "Verify and delete the restored server",
          body="Add a firewall rule for your IP on the restored server, verify ping, then delete the restored server immediately.",
          command='az mysql flexible-server delete -g $RG -n "$SERVER-restored" --yes',
          hint="After verify, delete the restored server",
          check="self"),
        S("explain", "Restore creates a new server",
          body="Point-in-time restore does not rewind the original in place. You get a second server. Delete it or you pay twice."),
        S("read", "Read after the check",
          links=[{"label": "Backup and restore", "url": "https://learn.microsoft.com/azure/mysql/flexible-server/concepts-backup-restore"}]),
    ],
)

add(
    id="4.5", phase=4, title="Try Entra authentication",
    heading="Lesson 4.5 - Try Entra authentication",
    optional=False, must_do=True,
    steps=[
        S("mission", "Try Entra admin and a token login. If the tenant blocks it, keep the password admin and continue."),
        S("lab", "Graph login, identities, ad-admin",
          command='az login --scope https://graph.microsoft.com/.default\n\naz identity create -g $RG -n id-mysql-server\naz identity create -g $RG -n id-orders-app\n\n$UPN = (az ad signed-in-user show --query userPrincipalName -o tsv).Trim()\n$ME = (az ad signed-in-user show --query id -o tsv).Trim()\naz mysql flexible-server identity assign -g $RG -s $SERVER --identity id-mysql-server\naz mysql flexible-server ad-admin create -g $RG -s $SERVER `\n  --display-name $UPN `\n  --object-id $ME `\n  --identity id-mysql-server\n\n$TOKEN = (az account get-access-token --resource-type oss-rdbms --query accessToken -o tsv).Trim()\n# mysql -h <server>.mysql.database.azure.com -u <your-upn> --enable-cleartext-plugin --password="$TOKEN"',
          hint="Graph-scoped login, two identities, assign server identity, ad-admin create, get oss-rdbms token",
          check="self"),
        S("lab", "Map the app identity if login worked",
          command="SET aad_auth_validate_oids_in_tenant = OFF;\nCREATE AADUSER 'orders-app' IDENTIFIED BY '<client-id-of-id-orders-app>';\nGRANT ALL PRIVILEGES ON ordersdb.* TO 'orders-app'@'%';",
          hint="SQL from the roadmap, client id of id-orders-app",
          check="self"),
        S("explain", "Passwordless is the goal, not a blocker",
          body="If the student tenant blocks Entra admin setup, keep the password admin and continue. The idea is still: the app should not need a password in YAML."),
        S("read", "Read after the check",
          links=[{"label": "Microsoft Entra authentication", "url": "https://learn.microsoft.com/azure/mysql/security/security-entra-authentication"}]),
    ],
)

add(
    id="4.6", phase=4, title="Weekend: order-service with Flyway & Tear Down",
    heading="Lesson 4.6 - Weekend: order-service with Flyway & Tear Down",
    steps=[
        S("mission", "Run order-service against ordersdb with Flyway, then delete rg-p4-mysql",
          body="Password JDBC URL first. If 4.5 worked, passwordless with spring-cloud-azure-starter-jdbc-mysql. Compare Hikari maximum-pool-size with max_connections."),
        S("lab", "JDBC URL",
          command="spring.datasource.url=jdbc:mysql://<server>.mysql.database.azure.com:3306/ordersdb?sslMode=REQUIRED",
          hint="sslMode=REQUIRED on the Azure MySQL host",
          check="self"),
        S("teardown", "Delete rg-p4-mysql",
          body="Use a local MySQL Docker container for Phase 5.",
          command="az group delete -n rg-p4-mysql --yes --no-wait",
          hint="az group delete -n rg-p4-mysql --yes --no-wait",
          check="group_missing:rg-p4-mysql"),
        S("notes", "Phase 4 in your words",
          body="Why must public vs private be decided at creation? How does replica count times Hikari pool size relate to max_connections?"),
    ],
)

# ----- Phase 5 -----
add(
    id="5.1", phase=5, title="Build a small non-root image",
    heading="Lesson 5.1 - Build a small non-root image",
    steps=[
        S("mission", "Build order-service:0.1.0 and hit /actuator/health",
          body="Spring Boot 3.3+ uses -Djarmode=tools. Older versions use -Djarmode=layertools. Use the Dockerfile from the roadmap."),
        S("lab", "Build and run",
          command="docker build -t order-service:0.1.0 ./order-service\ndocker run --rm -p 8080:8080 order-service:0.1.0",
          hint="docker build then docker run -p 8080:8080",
          look_for=["http://localhost:8080/actuator/health responds"],
          check="self"),
        S("explain", "Non-root and RAM percentage",
          body="USER spring means the process is not root. MaxRAMPercentage=75 keeps the JVM inside the container limit.",
          stack="AKS will kill a container that ignores memory limits. You will prove that in 5.4."),
    ],
)

add(
    id="5.2", phase=5, title="Push that image to ACR",
    heading="Lesson 5.2 - Push that image to ACR",
    steps=[
        S("mission", "Create rg-shared-acr and push order-service:0.1.0",
          body="Keep this registry until the capstone. Basic is about $5/month. ACR Tasks may be disabled; build locally and push."),
        S("lab", "ACR create, login, push",
          command='$RG_SHARED = "rg-shared-acr"\n$LOCATION = "centralindia"\naz group create -n $RG_SHARED -l $LOCATION --tags owner=lazaro phase=shared\n$ACR = "acrlazaro$(Get-Random -Maximum 99999)"\naz acr create -n $ACR -g $RG_SHARED --sku Basic\naz acr login -n $ACR\n\ndocker build -t "$ACR.azurecr.io/order-service:0.1.0" ./order-service\ndocker push "$ACR.azurecr.io/order-service:0.1.0"\naz acr repository show-tags -n $ACR --repository order-service -o table',
          hint="Create shared group and Basic ACR, acr login, tag with the login server, push, show-tags",
          check="group_exists:rg-shared-acr"),
        S("explain", "Write $ACR down",
          body="Phase 6 --attach-acr needs this name. Do not delete rg-shared-acr yet."),
    ],
)

add(
    id="5.3", phase=5, title="Run the app on a local cluster",
    heading="Lesson 5.3 - Run the app on a local cluster",
    steps=[
        S("mission", "Apply the Deployment and Service, port-forward, hit health",
          body="Practice Kubernetes locally. For kind: kind load docker-image order-service:0.1.0. Use the YAML from the roadmap, including probes and resource limits."),
        S("lab", "Apply and port-forward",
          command="kubectl apply -f k8s/order-service.yaml\nkubectl get pods,svc\nkubectl port-forward svc/order-service 8080:8080",
          hint="kubectl apply, get pods,svc, port-forward",
          check="self"),
        S("explain", "Deployment, probes, Service",
          body="Readiness decides if the Service sends traffic. Liveness decides if the container is restarted. Requests and limits are how the scheduler and OOM killer see the JVM."),
    ],
)

add(
    id="5.4", phase=5, title="Roll forward, roll back, then break three things on purpose",
    heading="Lesson 5.4 - Roll forward, roll back, then break three things on purpose",
    steps=[
        S("mission", "Roll out 0.1.1, undo, then cause ImagePullBackOff, OOMKilled, and a failed readiness probe"),
        S("lab", "Roll forward and back",
          command="kubectl set image deployment/order-service order-service=order-service:0.1.1\nkubectl rollout status deployment/order-service\nkubectl rollout undo deployment/order-service",
          hint="set image, rollout status, rollout undo",
          check="self"),
        S("break", "Three failures, one at a time",
          body="Debug with kubectl describe pod, kubectl logs --previous, and kubectl get events.\n1. Image order-service:does-not-exist (ImagePullBackOff).\n2. Memory limit 32Mi (OOMKilled).\n3. Readiness probe /nope (Running pod, 0 ready endpoints).",
          question="Which failure leaves the pod Running, and why does the Service still send no traffic?",
          check="self"),
        S("explain", "These three errors will come back on AKS",
          body="ImagePullBackOff is registry or tag. OOMKilled is memory. Failed readiness is the probe path. describe, logs --previous, events."),
    ],
)

add(
    id="5.5", phase=5, title="One Helm chart, two services",
    heading="Lesson 5.5 - One Helm chart, two services",
    steps=[
        S("mission", "Install order-service and document-service from one chart, two values files"),
        S("lab", "Helm upgrade --install",
          command="helm upgrade --install order-service charts/spring-service -f values-order.yaml\nhelm upgrade --install document-service charts/spring-service -f values-document.yaml\nhelm list",
          hint="helm upgrade --install twice with different values files",
          check="self"),
        S("explain", "Eureka is optional on Kubernetes",
          body="The Service name is DNS. Helm is how you stamp the same chart twice. Write $ACR down. rg-shared-acr stays."),
        S("notes", "Phase 5 in your words",
          body="How do you debug ImagePullBackOff, CrashLoopBackOff and OOMKilled?"),
    ],
)

# ----- Phase 6 -----
add(
    id="6.1", phase=6, title="Check quota and SKU availability, then create the cluster",
    heading="Lesson 6.1 - Check quota and SKU availability, then create the cluster",
    steps=[
        S("mission", "Create aks-learn with free tier, OIDC, Workload Identity, Key Vault CSI, attach ACR",
          body="$ACR must still be the registry from Phase 5. Do not assume Standard_B2s is unblocked. Stop the cluster at the end of every session."),
        S("lab", "Quota, SKU, create",
          command='$RG = "rg-p6-aks"\n$LOCATION = "centralindia"\naz group create -n $RG -l $LOCATION --tags owner=lazaro phase=6\naz vm list-usage -l $LOCATION -o table | Select-String -Pattern "Total Regional|BS Family|DSv"\n\n$NODE_SKU = "<available-2vcpu-sku>"\naz aks create -g $RG -n aks-learn --sku base --tier free `\n  --node-count 1 --node-vm-size $NODE_SKU `\n  --network-plugin azure --network-plugin-mode overlay `\n  --enable-oidc-issuer --enable-workload-identity `\n  --enable-addons azure-keyvault-secrets-provider `\n  --attach-acr $ACR `\n  --generate-ssh-keys\n\naz aks get-credentials -g $RG -n aks-learn\nkubectl get nodes -o wide',
          hint="Create group, check usage, pick a 2-vCPU SKU, az aks create with the roadmap flags, get-credentials",
          check="aks_exists:rg-p6-aks:aks-learn",
          fail_hint="SkuNotAvailable: pick another 2-vCPU x64 SKU. CLI must be 2.91.0+ for later monitor flags."),
        S("look", "Node resource group",
          command='$MC_RG = (az aks show -g $RG -n aks-learn --query nodeResourceGroup -o tsv).Trim()\naz resource list -g $MC_RG -o table',
          hint="az aks show --query nodeResourceGroup, then resource list",
          check="aks_exists:rg-p6-aks:aks-learn"),
        S("explain", "Two resource groups",
          body="rg-p6-aks is yours. The MC_ group is managed by AKS for nodes and disks. Do not hand-edit it.",
          stack="This cluster will run api-gateway, order-service and document-service."),
    ],
)

add(
    id="6.2", phase=6, title="Stop and start the cluster",
    heading="Lesson 6.2 - Stop and start the cluster",
    steps=[
        S("mission", "Stop the cluster, confirm power state, start it again"),
        S("lab", "Stop and start",
          command="az aks stop -g $RG -n aks-learn\naz aks show -g $RG -n aks-learn --query powerState.code -o tsv\naz aks start -g $RG -n aks-learn\nkubectl get nodes",
          hint="az aks stop, show powerState, start, kubectl get nodes",
          check="self"),
        S("explain", "Stopped is how student credit survives the night",
          body="A forgotten running node is the expensive leftover. Stop after every session."),
    ],
)

add(
    id="6.3", phase=6, title="Gateway API and Spring Cloud Gateway",
    heading="Lesson 6.3 - Gateway API and Spring Cloud Gateway",
    steps=[
        S("mission", "Expose only api-gateway through Gateway API",
          body="ingress-nginx and managed NGINX app routing are end of support. Enable Gateway API with Istio app routing. CLI 2.86.0+."),
        S("lab", "Enable Gateway API",
          command="az aks update -g $RG -n aks-learn --enable-gateway-api --enable-app-routing-istio\nkubectl get gatewayclass approuting-istio",
          hint="az aks update --enable-gateway-api --enable-app-routing-istio",
          check="self"),
        S("lab", "Deploy services and the gateway route",
          body="Push order-service and document-service to ACR. Deploy both as ClusterIP in namespace apps. Create api-gateway with the Spring Cloud Gateway routes from the roadmap. Apply k8s/gateway.yaml. Call http://<gateway-ip>/api/orders.",
          command="kubectl get gateway public-gateway -n apps",
          hint="Apply Gateway and HTTPRoute, get the external IP, call /api/orders",
          check="self"),
        S("explain", "Only the gateway is public",
          body="order-service and document-service stay ClusterIP. Spring Cloud Gateway routes /api/orders and /api/documents.",
          stack="This is the client path in the big-picture diagram."),
        S("read", "Read after the check",
          links=[
              {"label": "Application routing add-on", "url": "https://learn.microsoft.com/azure/aks/app-routing"},
              {"label": "Migrate from Ingress-Nginx to Gateway API", "url": "https://learn.microsoft.com/azure/aks/app-routing-nginx-to-gateway-api-migration"},
          ]),
    ],
)

add(
    id="6.4", phase=6, title="Workload Identity: the pod gets a token with no secret",
    heading="Lesson 6.4 - Workload Identity: the pod gets a token with no secret",
    steps=[
        S("mission", "Federate id-document-service to the pod ServiceAccount and upload with no stored secret",
          body="Recreate Key Vault and storage in rg-p6-aks with db-password and documents."),
        S("lab", "OIDC, identity, federated credential, roles",
          command='$AKS_OIDC = (az aks show -g $RG -n aks-learn --query oidcIssuerProfile.issuerUrl -o tsv).Trim()\n$TENANT_ID = (az account show --query tenantId -o tsv).Trim()\n\naz identity create -g $RG -n id-document-service\n$CLIENT_ID = (az identity show -g $RG -n id-document-service --query clientId -o tsv).Trim()\n$PRINCIPAL_ID = (az identity show -g $RG -n id-document-service --query principalId -o tsv).Trim()\n\naz identity federated-credential create -g $RG --identity-name id-document-service `\n  --name fc-document-service --issuer $AKS_OIDC `\n  --subject system:serviceaccount:apps:document-service `\n  --audience api://AzureADTokenExchange\n\naz role assignment create --assignee-object-id $PRINCIPAL_ID --assignee-principal-type ServicePrincipal `\n  --role "Key Vault Secrets User" --scope $KV_ID\naz role assignment create --assignee-object-id $PRINCIPAL_ID --assignee-principal-type ServicePrincipal `\n  --role "Storage Blob Data Contributor" --scope $ST_ID',
          hint="Get OIDC issuer, create identity, federated credential for apps:document-service, grant KV and Blob roles",
          check="identity_exists:rg-p6-aks:id-document-service"),
        S("lab", "ServiceAccount and pod labels",
          body="Annotate ServiceAccount document-service with azure.workload.identity/client-id. On the Deployment pod template set label azure.workload.identity/use: \"true\" and serviceAccountName: document-service. Upload a file through the gateway.",
          check="self"),
        S("break", "Wrong subject fails",
          body="If the federated credential subject does not match namespace and ServiceAccount, the pod cannot get a token.",
          question="What three pieces make the federated credential chain: issuer, subject, audience?",
          check="self"),
        S("explain", "Same idea as the Phase 1 VM",
          body="The pod asks for a token. Entra trusts the AKS OIDC issuer plus the ServiceAccount subject. No client secret in YAML.",
          stack="document-service code stays the same DefaultAzureCredential path."),
    ],
)

add(
    id="6.5", phase=6, title="The other secret path: Key Vault CSI driver",
    heading="Lesson 6.5 - The other secret path: Key Vault CSI driver",
    optional=True, must_do=False, xp=30,
    steps=[
        S("mission", "Optional: mount db-password with the CSI driver",
          body="Skip if your company uses only the Spring starter and you are short on time. Create a second identity for order-service, grant Key Vault Secrets User, federate its ServiceAccount, apply SecretProviderClass kv-order-secrets, mount secrets-store.csi.k8s.io, use synced Secret order-db as SPRING_DATASOURCE_PASSWORD."),
        S("lab", "Follow the SecretProviderClass in the roadmap",
          body="The CSI volume mount needs the OIDC issuer, federated credential, and clientID. The azure.workload.identity/use label is required only if Java also requests Entra tokens via the Azure SDK.",
          check="self"),
        S("explain", "Two secret paths",
          body="Spring starter reads Key Vault at runtime. CSI syncs a Kubernetes Secret. Ask your team which one they use."),
    ],
)

add(
    id="6.6", phase=6, title="Scale and upgrades",
    heading="Lesson 6.6 - Scale and upgrades",
    steps=[
        S("mission", "HPA on order-service, check upgrades, set patch auto-upgrade, then stop the cluster"),
        S("lab", "Scale and upgrade channel",
          command="kubectl autoscale deployment order-service -n apps --cpu-percent=70 --min=1 --max=3\nkubectl get hpa -n apps\n\naz aks get-upgrades -g $RG -n aks-learn -o table\naz aks update -g $RG -n aks-learn --auto-upgrade-channel patch",
          hint="kubectl autoscale, get hpa, az aks get-upgrades, auto-upgrade-channel patch",
          check="self"),
        S("notes", "Phase 6 in your words",
          body="Explain each aks create flag you used. Explain the federated credential chain. Confirm you stop the cluster after every session."),
    ],
)

# ----- Phase 7 -----
add(
    id="7.1", phase=7, title="Boards: turn the capstone into work items",
    heading="Lesson 7.1 - Boards: turn the capstone into work items",
    steps=[
        S("mission", "Create a DevOps project and the Order platform epic",
          body="Create a free organization at dev.azure.com. Epic: Order platform. Features: order-service, document-service, api-gateway, CI/CD. Stories in a one-week sprint. Mention #<id> in a commit."),
        S("lab", "Boards in the browser",
          body="The portal is the lab here. Create the work items, then make one commit that mentions a story id.",
          check="self"),
        S("explain", "Work items are the plan",
          body="Later, branch policy can require a linked work item. That is why the commit mentions #<id>."),
    ],
)

add(
    id="7.2", phase=7, title="Repos: import the code and protect main",
    heading="Lesson 7.2 - Repos: import the code and protect main",
    steps=[
        S("mission", "Import Phase 3-6 code and protect main"),
        S("lab", "Branch policies",
          body="On main add: minimum reviewers, linked work items, comment resolution, and build validation once Lesson 7.4 exists.",
          check="self"),
        S("break", "Push straight to main",
          body="Try a direct push or a PR with no work item. Read the policy failure.",
          question="Which policy blocked you?",
          check="self"),
    ],
)

add(
    id="7.3", phase=7, title="Service connections with no stored client secret",
    heading="Lesson 7.3 - Service connections with no stored client secret",
    steps=[
        S("mission", "Create azure-learn with workload identity federation, acr-connection, and order-service-kv"),
        S("lab", "Project settings > Service connections",
          body="1. Azure Resource Manager connection azure-learn with workload identity federation.\n2. Grant that identity Azure Kubernetes Service Cluster User Role, and RBAC Cluster Admin if Entra RBAC is enabled, on aks-learn.\n3. Docker Registry connection acr-connection to your ACR.\n4. Variable group order-service-kv linked to Key Vault.",
          check="self"),
        S("explain", "No client secret in the connection",
          body="Federation is the pipeline version of Workload Identity. The pipeline gets a token. YAML does not hold a password."),
    ],
)

add(
    id="7.4", phase=7, title="CI: test, then push the image",
    heading="Lesson 7.4 - CI: test, then push the image",
    steps=[
        S("mission", "Pipeline: Maven verify, push image on main, publish k8s manifests",
          body="Use the YAML from the roadmap. Hosted agents may need a parallelism request; until then use a self-hosted agent on your PC. Keep aks-learn stopped when you are not deploying."),
        S("lab", "Create the pipeline from the roadmap YAML",
          body="trigger and pr on main. Cache Maven. Maven@4 verify. Docker@2 buildAndPush except on PRs. publish k8s artifact.",
          check="self"),
        S("break", "A failing test must stop the push",
          body="Break a test on purpose, open a PR, watch build validation fail. Fix it.",
          question="Did a failed verify still push an image?",
          check="self"),
    ],
)

add(
    id="7.5", phase=7, title="CD to dev, then an approval on prod",
    heading="Lesson 7.5 - CD to dev, then an approval on prod",
    steps=[
        S("mission", "DeployDev to apps, DeployProd waits for approval"),
        S("lab", "Add the deploy stages from the roadmap",
          body="KubernetesManifest@1 with azure-learn, rg-p6-aks, aks-learn, namespace apps. Create prod environment with manual approval and apps-prod.",
          check="self"),
        S("look", "Prod pauses",
          body="Merge to main. Dev deploys. Prod waits for your approval.",
          check="self"),
        S("notes", "Phase 7 in your words",
          body="Confirm: PR triggers build validation, merge deploys to dev, prod waits, no secrets in YAML."),
    ],
)

# ----- Phase 8 -----
add(
    id="8.1", phase=8, title="Create the workspace with a hard daily cap",
    heading="Lesson 8.1 - Create the workspace with a hard daily cap",
    steps=[
        S("mission", "Create law-learn with 0.2 GB daily cap and appi-learn"),
        S("lab", "Workspace and Application Insights",
          command='$RG = "rg-p6-aks"\n$LOCATION = "centralindia"\n\naz monitor log-analytics workspace create -g $RG -n law-learn -l $LOCATION\naz monitor log-analytics workspace update -g $RG -n law-learn --quota 0.2\n$LAW_ID = (az monitor log-analytics workspace show -g $RG -n law-learn --query id -o tsv).Trim()\n\naz extension add -n application-insights --upgrade\naz monitor app-insights component create -g $RG --app appi-learn -l $LOCATION --workspace $LAW_ID\n$AI_CONN = (az monitor app-insights component show -g $RG --app appi-learn --query connectionString -o tsv).Trim()',
          hint="Create workspace, set quota 0.2, create App Insights linked to the workspace, save connection string",
          check="resource_type_in_group:rg-p6-aks:Microsoft.OperationalInsights/workspaces"),
        S("explain", "The cap is a cost guardrail",
          body="AKS logs add up fast. 0.2 GB/day is the roadmap cap for this lab."),
    ],
)

add(
    id="8.2", phase=8, title="Attach the Java agent and give each service a role name",
    heading="Lesson 8.2 - Attach the Java agent and give each service a role name",
    steps=[
        S("mission", "Agent on all three services, one trace on the application map"),
        S("lab", "Dockerfile agent and env",
          body="Download applicationinsights-agent-3.x.x.jar. COPY it. Add -javaagent to JAVA_TOOL_OPTIONS. Set APPLICATIONINSIGHTS_CONNECTION_STRING and OTEL_SERVICE_NAME (or APPLICATIONINSIGHTS_ROLE_NAME) to api-gateway, order-service, document-service. Rebuild, push, deploy.",
          command='COPY applicationinsights-agent.jar /app/applicationinsights-agent.jar\nENV JAVA_TOOL_OPTIONS="-XX:MaxRAMPercentage=75 -javaagent:/app/applicationinsights-agent.jar"',
          hint="Agent jar in the image, connection string and role name per service",
          check="self"),
        S("look", "Application map",
          body="Send one request through the gateway. The map should show all three services on one trace.",
          check="self"),
    ],
)

add(
    id="8.3", phase=8, title="Turn on AKS logs, then find one pod with KQL",
    heading="Lesson 8.3 - Turn on AKS logs, then find one pod with KQL",
    steps=[
        S("mission", "Enable monitor logs, run the three KQL queries from the roadmap",
          body="Requires Azure CLI 2.91.0+ without old aks-preview."),
        S("lab", "Enable logs",
          command="az aks update -g $RG -n aks-learn --enable-azure-monitor-logs --workspace-resource-id $LAW_ID",
          hint="az aks update --enable-azure-monitor-logs --workspace-resource-id $LAW_ID",
          check="self"),
        S("lab", "KQL",
          body="In Application Insights Logs run the requests and dependencies queries. In the workspace run the ContainerLogV2 query for order-service.",
          command='requests\n| where timestamp > ago(1h)\n| summarize total = count(), failed = countif(success == false) by name, bin(timestamp, 5m)\n| order by timestamp desc\n\ndependencies\n| where timestamp > ago(1h)\n| summarize p95 = percentile(duration, 95), calls = count() by type, target, name\n| top 10 by p95 desc\n\nContainerLogV2\n| where TimeGenerated > ago(30m)\n| where PodNamespace == "apps" and PodName startswith "order-service"\n| project TimeGenerated, PodName, LogMessage\n| order by TimeGenerated desc',
          hint="Paste the three KQL blocks from the roadmap",
          check="self"),
        S("explain", "One request, one pod log",
          body="Traces live in Application Insights. Container stdout lives in ContainerLogV2. You need both."),
    ],
)

add(
    id="8.4", phase=8, title="Make an alert fire, then turn the expensive parts down",
    heading="Lesson 8.4 - Make an alert fire, then turn the expensive parts down",
    steps=[
        S("mission", "Email action group, CPU alert, then disable AKS logs and stop the cluster"),
        S("lab", "Alert",
          command='az monitor action-group create -g $RG -n ag-me --short-name me `\n  --action email lazaro "you@example.com"\n\n$AKS_ID = (az aks show -g $RG -n aks-learn --query id -o tsv).Trim()\naz monitor metrics alert create -g $RG -n aks-node-cpu-high --scopes $AKS_ID `\n  --condition "avg node_cpu_usage_percentage > 80" --window-size 5m --evaluation-frequency 1m `\n  --action ag-me',
          hint="Replace the email. Create action group and metrics alert on the AKS id",
          check="self"),
        S("teardown", "Turn logs down and stop",
          command="az aks update -g $RG -n aks-learn --disable-azure-monitor-logs\naz aks stop -g $RG -n aks-learn",
          hint="disable-azure-monitor-logs, then az aks stop",
          check="self"),
        S("notes", "Phase 8 in your words",
          body="How do you open one request and see gateway, service and MySQL/Blob? How do you find a pod log with KQL?"),
    ],
)

# ----- Phase 9 -----
add(
    id="9.1", phase=9, title="Create a queue and send a message as yourself",
    heading="Lesson 9.1 - Create a queue and send a message as yourself",
    optional=True, must_do=False, xp=30,
    steps=[
        S("mission", "Optional: Basic Service Bus namespace and queue order-created"),
        S("lab", "Namespace, queue, data role",
          command='$RG = "rg-p9-messaging"\n$LOCATION = "centralindia"\naz group create -n $RG -l $LOCATION --tags owner=lazaro phase=9\n$SB = "sb-lazaro-$(Get-Random -Maximum 99999)"\naz servicebus namespace create -g $RG -n $SB -l $LOCATION --sku Basic\naz servicebus queue create -g $RG --namespace-name $SB -n order-created --max-delivery-count 5\n$SB_ID = (az servicebus namespace show -g $RG -n $SB --query id -o tsv).Trim()\n$ME = (az ad signed-in-user show --query id -o tsv).Trim()\naz role assignment create --assignee $ME --role "Azure Service Bus Data Owner" --scope $SB_ID',
          hint="Create group, Basic namespace, queue with max-delivery-count 5, Service Bus Data Owner",
          check="group_exists:rg-p9-messaging"),
        S("explain", "Identity again",
          body="Data Owner is the data-plane role, same pattern as blobs."),
    ],
)

add(
    id="9.2", phase=9, title="Two services, one queue, one dead-letter",
    heading="Lesson 9.2 - Two services, one queue, one dead-letter",
    optional=True, must_do=False, xp=30,
    steps=[
        S("mission", "Publish OrderCreated, consume it, throw until dead-letter, then delete the group"),
        S("lab", "Spring binder",
          body="order-service publishes. document-service consumes with spring-cloud-azure-stream-binder-servicebus and spring.cloud.azure.servicebus.namespace. Throw in the consumer to dead-letter after 5 deliveries.",
          check="self"),
        S("teardown", "Delete rg-p9-messaging",
          command="az group delete -n rg-p9-messaging --yes --no-wait",
          hint="az group delete -n rg-p9-messaging --yes --no-wait",
          check="group_missing:rg-p9-messaging"),
    ],
)

add(
    id="9.3", phase=9, title="Redis locally: cache one lookup, rate-limit one route",
    heading="Lesson 9.3 - Redis locally: cache one lookup, rate-limit one route",
    optional=True, must_do=False, xp=25,
    steps=[
        S("mission", "Run Redis in Docker, cache one order lookup, rate-limit /api/orders/**"),
        S("lab", "Local Redis",
          command="docker run --rm -p 6379:6379 redis:7",
          hint="docker run redis:7 on 6379",
          check="self"),
        S("explain", "Keep Redis off the student bill",
          body="The roadmap runs Redis locally. @Cacheable on an order lookup. Redis-backed RequestRateLimiter on the gateway route."),
    ],
)

# ----- Phase 10 -----
add(
    id="10.1", phase=10, title="Write infra/create.ps1 and run it from zero",
    heading="Lesson 10.1 - Write infra/create.ps1 and run it from zero",
    steps=[
        S("mission", "Rebuild from an empty subscription",
          body="Create rg-capstone and reuse rg-shared-acr. Make the script idempotent. Do not copy earlier labs unless you are stuck.",
          pass3_body="Write and run infra/create.ps1 from memory of the earlier phases."),
        S("lab", "Idempotent create",
          body="The script should be safe to rerun. Tag resources. Use $LOCATION = centralindia.",
          check="self"),
        S("explain", "Capstone is recall",
          body="If you need the earlier lessons, that is a signal for Pass 2 or Pass 3, not a reason to skip the rebuild."),
    ],
)

add(
    id="10.2", phase=10, title="Deploy the three services with least privilege",
    heading="Lesson 10.2 - Deploy the three services with least privilege",
    steps=[
        S("mission", "Gateway public, services ClusterIP, least privilege roles, AKS outbound IP on MySQL firewall",
          body="api-gateway is the only Gateway API target. order-service: MySQL + Flyway, Key Vault Secrets User. document-service: Blob, Storage Blob Data Contributor + Key Vault Secrets User."),
        S("lab", "MySQL firewall for AKS outbound",
          command='$OUTBOUND_IP_ID = (az aks show -g rg-capstone -n aks-capstone `\n  --query "networkProfile.loadBalancerProfile.effectiveOutboundIPs[0].id" -o tsv).Trim()\n$OUTBOUND_IP = (az network public-ip show --ids $OUTBOUND_IP_ID --query ipAddress -o tsv).Trim()\naz mysql flexible-server firewall-rule create -g rg-capstone -n <server> `\n  --rule-name aks-outbound --start-ip-address $OUTBOUND_IP --end-ip-address $OUTBOUND_IP',
          hint="Read AKS outbound IP, add one MySQL firewall rule for that IP",
          check="self"),
        S("explain", "Least privilege",
          body="Each identity gets only the roles that service needs. No shared Owner for the pods."),
    ],
)

add(
    id="10.3", phase=10, title="Pipelines, traces, README",
    heading="Lesson 10.3 - Pipelines, traces, README",
    steps=[
        S("mission", "One pipeline per service, PR validation, dev auto, prod approval, traces, README diagram"),
        S("lab", "Wire what you already practiced",
          body="PR build validation, auto-deploy to dev, approval for prod, Application Insights on all three services, one alert, README.md with the architecture diagram.",
          check="self"),
        S("look", "One request through the gateway",
          body="A request through the gateway reaches MySQL and Blob with zero secrets in code, YAML or pipelines.",
          check="self"),
    ],
)

add(
    id="10.4", phase=10, title="Tear down. Do not skip this.",
    heading="Lesson 10.4 - Tear down. Do not skip this.",
    steps=[
        S("teardown", "Delete every lab group",
          body="You run every delete. Then list groups and resources. Purge vaults you no longer need. Remove DevOps service connections that point at deleted resources and leftover federated identities.",
          command="az group delete -n rg-capstone --yes --no-wait\naz group delete -n rg-shared-acr --yes --no-wait\naz group delete -n rg-p6-aks --yes --no-wait\naz group delete -n rg-p4-mysql --yes --no-wait\n\naz group list -o table\naz resource list -o table\n\naz keyvault list-deleted -o table\naz keyvault purge -n <vault-name>",
          hint="Delete the four groups from the roadmap, list leftovers, purge vaults if needed",
          check="self"),
        S("notes", "Capstone in your words",
          body="infra/create.ps1 builds from empty. A merged PR reaches dev and prod after approval. Everything is deleted and credit has stopped dropping."),
        S("explain", "Pass complete when the subscription is quiet",
          body="If leftover groups remain, the lab is not done. Then start Pass 2 when you want less help and deeper questions."),
    ],
)
