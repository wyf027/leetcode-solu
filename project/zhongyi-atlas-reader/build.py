from base64 import b64encode
import json
from pathlib import Path


root = Path(__file__).resolve().parent
template = (root / "index.html").read_text(encoding="utf-8")
stylesheet = (root / "style.css").read_text(encoding="utf-8")

for path, media_type, signature in (
    ("assets/atlas-placeholder-blank.png", "image/png", b"\x89PNG\r\n\x1a\n"),
    ("assets/geist-mono.woff2", "font/woff2", b"wOF2"),
):
    asset = (root / path).read_bytes()
    if not asset.startswith(signature) or stylesheet.count(path) != 1:
        raise ValueError(f"Invalid stylesheet asset: {path}")
    encoded = b64encode(asset).decode("ascii")
    stylesheet = stylesheet.replace(path, f"data:{media_type};base64,{encoded}")

font_license = (root / "assets/geist-mono.OFL.txt").read_text(encoding="utf-8")
if "-->" in font_license:
    raise ValueError("Font license cannot be embedded as an HTML comment.")

for tag, replacement in (
    ('<link rel="stylesheet" href="style.css">', f"<!--\n{font_license}\n-->\n<style>\n{stylesheet}</style>"),
    ('<script src="catalogue.js" defer></script>', ""),
    ('<script src="reader.js" defer></script>', ""),
):
    if template.count(tag) != 1:
        raise ValueError(f"Missing or repeated template element: {tag}")
    template = template.replace(tag, replacement)

prefix = "window.ATLAS_CATALOGUE = "
catalogue_file = (root / "catalogue.js").read_text(encoding="utf-8").strip()
if not catalogue_file.startswith(prefix) or not catalogue_file.endswith(";"):
    raise ValueError("Invalid catalogue declaration.")
catalogue = json.loads(catalogue_file[len(prefix):-1])
data = json.dumps(catalogue, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
reader = (root / "reader.js").read_text(encoding="utf-8")
if "</script" in reader.lower() or template.count("</body>") != 1:
    raise ValueError("Invalid reader script or template.")
html = template.replace("</body>", f"<script>\n{prefix}{data};\n{reader}</script>\n</body>")
output = root / "dist" / "index.html"
output.parent.mkdir(exist_ok=True)
output.write_text(html, encoding="utf-8")
print(output)
