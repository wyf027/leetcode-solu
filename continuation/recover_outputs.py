"""Recover the local images and the updated Wang volume from the PR PDFs."""

import argparse
import csv
from pathlib import Path

import pymupdf


BUNDLE = Path(__file__).resolve().parent
REPO = BUNDLE.parent
WANG = "权力的毛细管作用"
IMAGE_INDEXES = [
    ("叫魂-累计校样.csv", "校样PDF", "阶段合订校样页", "独立图文件"),
    ("明清福建家族组织与社会变迁-累计校样.csv", "校样PDF", "全书校样页", "图片路径"),
    ("中国现代国家的起源-入册索引.csv", "合订PDF", "合订PDF页", "独立图文件"),
    ("权力的毛细管作用-附录入册索引.csv", "增补PDF", "批次PDF页", "独立图文件"),
]


def export_images():
    for filename, pdf_column, page_column, image_column in IMAGE_INDEXES:
        with (BUNDLE / "index" / filename).open(encoding="utf-8-sig", newline="") as stream:
            rows = [row for row in csv.DictReader(stream) if row[page_column]]
        paths = {row[pdf_column] for row in rows}
        if len(paths) != 1:
            raise ValueError(f"Unexpected PDF references in {filename}")
        with pymupdf.open(REPO / paths.pop()) as document:
            for row in rows:
                page_number = int(row[page_column]) - 1
                images = document[page_number].get_images()
                if len(images) != 1:
                    raise ValueError(f"Expected one illustration in {filename} at page {page_number + 1}")
                image, mask = images[0][:2]
                bitmap = pymupdf.Pixmap(document, image)
                if bitmap.colorspace and bitmap.colorspace.n > 3:
                    bitmap = pymupdf.Pixmap(pymupdf.csRGB, bitmap)
                if mask:
                    bitmap = pymupdf.Pixmap(bitmap, pymupdf.Pixmap(document, mask))
                destination = REPO / row[image_column]
                destination.parent.mkdir(parents=True, exist_ok=True)
                bitmap.save(destination)
        print(f"{filename}: {len(rows)} images")


def merge_wang(restored):
    original = restored / "shared" / "downloads" / "逐句图册" / "续编" / "按书合订" / f"{WANG}-已核图页.pdf"
    patch = BUNDLE / "pdf" / f"{WANG}-附录-第001批.pdf"
    destination = BUNDLE / "local" / f"{WANG}-阶段合订.pdf"
    destination.parent.mkdir(parents=True, exist_ok=True)
    staged = destination.with_suffix(".tmp")
    with pymupdf.open(original) as old, pymupdf.open(patch) as new, pymupdf.open() as combined:
        toc = old.get_toc()
        rear = next(i for i, entry in enumerate(toc) if entry[:2] == [1, "作者介绍与封底"])
        start = toc[rear][2] - 1
        if (len(old), len(new), start) != (6012, 16, 6000):
            raise ValueError("The restored baseline or the appendix batch has changed")
        combined.insert_pdf(old, from_page=0, to_page=start - 1, links=True)
        combined.insert_pdf(new, links=True)
        combined.insert_pdf(old, from_page=start, to_page=len(old) - 1, links=True)
        updated = toc[:rear] + [[1, "附录已配图部分", start + 1]] + [
            [level, label, page + len(new)] for level, label, page in toc[rear:]
        ]
        combined.set_toc(updated)
        combined.set_metadata(dict(title=f"{WANG} · 逐句图册阶段合订"))
        combined.save(staged, garbage=0)
        with pymupdf.open(staged) as result:
            if len(result) != 6028 or result.get_toc() != updated:
                raise ValueError("The merged document did not preserve its page count or bookmarks")
            for offset in range(len(new)):
                if result[start + offset].get_text() != new[offset].get_text():
                    raise ValueError(f"Unexpected content at inserted page {start + offset + 1}")
    staged.replace(destination)
    print(f"{destination}: 6028 pages")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--extract-images", action="store_true")
    parser.add_argument("--merge-wang", action="store_true")
    parser.add_argument("--restored", type=Path, default=REPO / "restored")
    args = parser.parse_args()
    if not (args.extract_images or args.merge_wang):
        parser.error("choose --extract-images or --merge-wang")
    if args.extract_images:
        export_images()
    if args.merge_wang:
        merge_wang(args.restored)


if __name__ == "__main__":
    main()
