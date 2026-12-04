import argparse
from pathlib import Path

from PIL import Image


def make_contact_sheets(stages):
    for stage in stages:
        page_paths = sorted((stage / "图页").glob("*.png"))
        assert page_paths, stage
        for offset in range(0, len(page_paths), 12):
            group = page_paths[offset:offset + 12]
            columns, width, height = 4, 325, 255
            rows = (len(group) + columns - 1) // columns
            panel = Image.new("RGB", (columns * (width + 8) + 8, rows * (height + 8) + 8), "#e3dcd1")
            for index, path in enumerate(group):
                with Image.open(path) as page:
                    assert page.size == (1800, 1408), path
                    page.thumbnail((width, height), Image.Resampling.LANCZOS)
                    point = (
                        8 + index % columns * (width + 8),
                        8 + index // columns * (height + 8),
                    )
                    panel.paste(page, point)
            target = stage.parent / f"{stage.name}核对-{group[0].stem}-{group[-1].stem}.jpg"
            panel.save(target, quality=91)
            print(target.resolve())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("stages", nargs="+", type=Path)
    inputs = parser.parse_args()
    make_contact_sheets(inputs.stages)
