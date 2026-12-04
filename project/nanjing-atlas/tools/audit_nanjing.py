from PIL import Image
from pypdf import PdfReader

from layout_nanjing import BOOK, CAPTION_LABEL, read_source
from publish_nanjing import INDEX, ROOT, digest, read_json


def audit():
    source = read_source()
    index = read_json(ROOT / INDEX)
    volumes = index["分册"]
    image_paths = set()
    page_paths = set()
    pdf_paths = set()
    hashes = set()
    figures = []

    assert index["来源"]["总条数"] == len(source)
    for volume in volumes:
        pdf_path = ROOT / volume["文件"]
        pdf_paths.add(pdf_path)
        entries = volume["条目"]
        assert volume["起始图号"] == entries[0]["图号"]
        assert volume["结束图号"] == entries[-1]["图号"]
        reader = PdfReader(pdf_path)
        assert len(reader.pages) == len(entries)
        for number, (entry, pdf_page) in enumerate(zip(entries, reader.pages), 1):
            figure = entry["图号"]
            figures.append(figure)
            assert entry["分册页码"] == number, figure
            assert all(entry[k] == v for k, v in source[figure].items()), figure
            assert entry["白话解读"] != entry["原文"], figure
            assert len(pdf_page.images) == 1, figure
            lines = pdf_page.extract_text().splitlines()
            assert lines[:4] == [BOOK, entry["图页章次"], figure, CAPTION_LABEL], figure
            if "短注" in entry:
                assert lines.pop(4) == entry["短注"], figure
            assert "".join(lines[4:]) == entry["白话解读"], figure
            raw_path = ROOT / entry["插画"]
            page_path = ROOT / entry["图页"]
            assert raw_path.name == page_path.name == f"{figure}.png", figure
            image_paths.add(raw_path)
            page_paths.add(page_path)
            fingerprint = digest(raw_path)
            assert fingerprint == entry["插画SHA256"] and fingerprint not in hashes, figure
            hashes.add(fingerprint)
            with Image.open(raw_path) as image:
                assert image.format == "PNG" and image.width > image.height, figure
                image.verify()
            with Image.open(page_path) as image:
                assert image.format == "PNG" and image.size == (1800, 1408), figure
                image.verify()

    assert len(figures) == index["累计已完成"]
    assert figures == list(source)[:len(figures)]
    assert index["已完成至"] == (figures[-1] if figures else None)
    next_figures = list(source)[len(figures):]
    assert index["下次起始图号"] == (next_figures[0] if next_figures else None)
    assert image_paths == set((ROOT / "插画").glob("*.png"))
    assert page_paths == set((ROOT / "图页").glob("*.png"))
    assert pdf_paths == set(ROOT.glob("*.pdf"))
    print(f"已核验 {len(figures)}/{len(source)} 个连续图号和 {len(volumes)} 册 PDF。下一图 {index['下次起始图号']}。")


if __name__ == "__main__":
    audit()
