import argparse
import subprocess
from pathlib import Path

from PIL import Image


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("pdf", type=Path)
    parser.add_argument("preview_dir", type=Path)
    parser.add_argument("page_count", type=int)
    parser.add_argument("--use-existing", action="store_true")
    args = parser.parse_args()
    folder = args.preview_dir
    folder.mkdir(exist_ok=True)
    if not args.use_existing:
        subprocess.run(["pdftoppm", "-r", "95", "-png", str(args.pdf), str(folder / "page")], check=True)
    pages = sorted(folder.glob("page-*.png"))
    assert len(pages) == args.page_count
    for start in range(0, len(pages), 8):
        group = pages[start:start + 8]
        columns = min(4, len(group))
        rows = (len(group) + columns - 1) // columns
        width, height, padding = 340, 285, 14
        sheet = Image.new("RGB", (columns * (width + padding) + padding, rows * (height + padding) + padding), "#d9d3c8")
        for i, page in enumerate(group):
            with Image.open(page) as original:
                preview = original.convert("RGB")
                preview.thumbnail((width, height), Image.Resampling.LANCZOS)
            x = padding + (i % columns) * (width + padding)
            y = padding + (i // columns) * (height + padding)
            sheet.paste(preview, (x, y))
        sheet.save(folder / f"overview-{start + 1:02d}-{start + len(group):02d}.jpg", quality=91)


if __name__ == "__main__":
    main()
