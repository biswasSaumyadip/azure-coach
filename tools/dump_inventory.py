from pathlib import Path
import tomllib

root = Path(__file__).resolve().parents[1] / "content"
out = Path(__file__).resolve().parents[1] / "target" / "lesson-inventory.txt"
out.parent.mkdir(parents=True, exist_ok=True)
lines = []
for p in sorted(root.glob("phase-*/lesson-*.toml")):
    d = tomllib.loads(p.read_text(encoding="utf-8"))
    lines.append("=" * 70)
    opt = "optional" if d.get("optional") else "must"
    lines.append(f"{d['id']} {d['title']} {opt}")
    for i, s in enumerate(d.get("steps", [])):
        cmd = (s.get("command") or "").replace("\n", " | ")[:120]
        q = "Q" if s.get("question") else "-"
        look = s.get("look_for") or []
        title = (s.get("title") or "")[:55]
        check = (s.get("check") or "")[:45]
        lines.append(f"  {i} {s.get('kind'):8} {title:55} check={check} {q} look={look}")
        if cmd:
            lines.append(f"      cmd: {cmd}")
out.write_text("\n".join(lines), encoding="utf-8")
print("wrote", out, "lines", len(lines))
