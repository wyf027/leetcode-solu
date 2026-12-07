import argparse

from PIL import Image
from pypdf import PdfReader

from make_plain_volume import DISPLAY_BOOK, SOURCE_ROWS, check_source, read_json
from make_illustrated_volume import DEST, INDEX, digest, next_id


def check_entries(entries, doc, check_files):
    assert len(doc.pages) == len(entries)
    for number, (entry, page) in enumerate(zip(entries, doc.pages, strict=True), start=1):
        assert entry["pdf_page"] == number
        fields = page.extract_text().splitlines()
        assert fields[:4] == [DISPLAY_BOOK, entry["display_chapter"], entry["image_id"], entry["caption"]]
        assert "".join(fields[4:]) == entry["plain_text"]
        assert len(page.images) == 1
        if check_files:
            plain_png = DEST / entry["image"]
            raw_png = DEST / entry["raw_image"]
            assert digest(plain_png) == entry["sha256"]
            assert digest(raw_png) == entry["raw_sha256"]
            with Image.open(plain_png) as page_image, Image.open(raw_png) as artwork:
                assert page_image.size == (1700, 1417)
                assert artwork.width > artwork.height


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--all-files", action="store_true")
    parser.add_argument("--complete", action="store_true")
    parser.add_argument("--latest-batch", action="store_true")
    args = parser.parse_args()
    if args.complete and args.latest_batch:
        parser.error("--complete must verify every booklet")
    index = read_json(INDEX)
    sources = read_json(SOURCE_ROWS)
    entries = index["entries"]
    n_completed = len(entries)
    assert index["plain_completed"] == index["completed"] == n_completed
    assert index["total"] == len(sources)
    assert index["next_image_id"] == next_id(sources, n_completed)
    assert len(set(entry["raw_sha256"] for entry in entries)) == n_completed
    assert [entry["image_id"] for entry in entries] == [row["image_id"] for row in sources[:n_completed]]
    number = 0
    latest = None
    for batch in index["batches"]:
        expected = entries[number:number + batch["count"]]
        assert expected[0]["image_id"] == batch["start_image_id"]
        assert expected[-1]["image_id"] == batch["end_image_id"]
        assert all(entry["pdf"] == batch["pdf"] for entry in expected)
        number += len(expected)
        if not args.latest_batch or number == n_completed:
            pdf_path = DEST / batch["pdf"]
            assert digest(pdf_path) == batch["pdf_sha256"]
            check_entries(expected, PdfReader(pdf_path), args.all_files)
            latest = expected
    assert number == n_completed
    check_source(index, latest if args.latest_batch else entries)
    if args.complete:
        assert index["total"] == n_completed
        assert {path.stem for path in (DEST / "插画").glob("*.png")} == {row["image_id"] for row in sources}
        assert {path.stem for path in (DEST / "无字底图").glob("*.png")} == {row["image_id"] for row in sources}
    if args.latest_batch:
        print(f"最新一册 {latest[0]['image_id']} 至 {latest[-1]['image_id']} 核对通过，累计 {n_completed}/{len(sources)} 条。")
    else:
        print(f"{n_completed}/{len(sources)} 条的图册和进度索引检查通过。")
    print(f'下一条图号为 {index["next_image_id"] or "全书完成"}。')


if __name__ == "__main__":
    main()
