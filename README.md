# Azure Coach

Hands-on tutor for [Azure-Spring-Microservices-Roadmap.md](../Azure-Spring-Microservices-Roadmap.md). The markdown is unchanged. If you prefer the file, follow that.

You type every `az` command in PowerShell. The app gives a mission, waits while you work, checks with read-only Azure CLI calls, and explains after you have seen the result. You can paste a command and its output for coaching. After a planned break, you write what failed. At the end of each phase, five MCQs check what you just built. A miss does not block finishing the phase. Missed questions come back for review: first after 1 day, then after 3 days, then after 7 days. Practice asks due questions first. Difficulty rises with the quiz streak and the daily streak. A miss resets the quiz streak. Pass 2 and Pass 3 hide the commands and ask for more depth.

The top bar has Learn, Quiz, Notes, Glossary, and More. More opens References and Leftover scan. Pass 1, Pass 2, and Pass 3 are on the right. Learn lists the phases; open a phase to pick a lesson. A lesson keeps its own sidebar. Back appears after a detour such as Glossary from a lesson. The mouse Back and Forward side buttons move through that same history. Alt+Left goes back and Alt+Right goes forward.

Keep one PowerShell window so `$RG`, `$LOCATION`, and the other lab names stay alive. Each lesson has a Lab variables section that lists them. If that window is closed, copy the restore script in the same section and run it. The script only reads: fixed names are copied as they were, random names such as `$ST` and `$ACR` are looked up by prefix, and short-lived values such as `$TOKEN` are left out. If `$MYIP` changed, revise the NSG or firewall rule that used the old address. Glossary explains VNet, NSG, CIDR, data plane, managed identity, private endpoint, Workload Identity, and Gateway API.

## Install

Build the installer:

```powershell
powershell -File .\installer\build-installer.ps1
```

Then run `dist\AzureCoach-Setup-0.4.0.exe`. It installs for the current user, with no admin prompt, into `%LOCALAPPDATA%\Programs\Azure Coach`. Start Menu gets an Azure Coach shortcut. A desktop shortcut is optional.

The installer copies `azure-coach.exe` and the `content` lesson files. It does not install Azure CLI. Uninstalling removes the app and keeps lesson progress.

## Run from source

```bat
run.bat
```

Or:

```powershell
$env:CARGO_HOME = "E:\cargo-home"
$env:CARGO_TARGET_DIR = "E:\Azure-learning\azure-coach\target"
$env:PATH = "C:\Users\saumy\scoop\apps\mingw-winlibs-ucrt\current\bin;" + $env:PATH
cargo build --release
.\target\release\azure-coach.exe
```

Progress is stored in `%LOCALAPPDATA%\AzureCoach\progress.json`. The previous save is kept next to it as `progress.json.bak`, and is loaded if the main file is damaged.

To look at every screen after a UI change, without opening a window:

```powershell
cargo test render_screens -- --ignored
```

The images are written to `target\snapshots`.

If you already finished earlier labs, open **Setup** at the bottom of Learn and find **Already finished earlier phases?** Pick the phase you want to start. The app asks you to confirm, then marks the earlier lessons done for this pass.
