from pathlib import Path
import tomllib
import re

# Reuse emitter from enhance_lessons
import importlib.util

root = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("enhance", root / "tools" / "enhance_lessons.py")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)

EXTRA_LOOK = {
    ("0.4", "Create the account"): ["storage account name", "Standard_LRS"],
    ("0.4", "Bad_Name must fail"): ["the create error"],
    ("0.5", "Remove the lock and delete the group"): ["rg-p0-basics gone from the list"],
    ("1.6", "Optional service principal"): ["appId", "Reader on the group"],
    ("1.7", "Delete rg-p1-identity the same day"): ["rg-p1-identity gone"],
    ("2.7", "Delete rg-p2-network today"): ["rg-p2-network gone"],
    ("3.8", "Delete rg-p3-data"): ["rg-p3-data gone", "deleted vaults listed"],
    ("4.5", "Map the app identity if login worked"): ["AADUSER or a tenant block you wrote down"],
    ("4.6", "JDBC URL"): ["sslMode=REQUIRED"],
    ("4.6", "Delete rg-p4-mysql"): ["rg-p4-mysql gone"],
    ("6.3", "Spring Cloud Gateway routes"): ["/api/orders", "/api/documents"],
    ("6.3", "Gateway and HTTPRoute YAML"): ["public-gateway", "api-gateway"],
    ("9.2", "Delete rg-p9-messaging"): ["rg-p9-messaging gone"],
}

for path in sorted((root / "content").glob("phase-*/lesson-*.toml")):
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    for step in data.get("steps") or []:
        body = step.get("pass2_body") or ""
        if " Fill the flags" in body:
            step["pass2_body"] = body.replace(" Fill the flags", ". Fill the flags").replace(".. Fill", ". Fill")
        key = (data["id"], step.get("title") or "")
        if key in EXTRA_LOOK and not step.get("look_for"):
            step["look_for"] = EXTRA_LOOK[key]
    path.write_text(mod.emit_lesson(data), encoding="utf-8")
print("fixed pass2 punctuation and remaining look_for")
