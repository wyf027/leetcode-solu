import argparse
import hashlib
import json
import os
import shutil
import subprocess
from datetime import datetime
from pathlib import Path
from zoneinfo import ZoneInfo

from PIL import Image
from pypdf import PdfReader
from reportlab.lib.colors import HexColor
from reportlab.lib.utils import ImageReader
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas


PROJECT = Path(__file__).resolve().parents[1]
SOURCE = PROJECT / "来源/难经逐句清单.json"
FONT = "/System/Library/Fonts/Supplemental/Songti.ttc"
BOOK = "《难经》"
HEADER_FONT = "SongtiTitle"
BODY_FONT = "SongtiText"
PAPER = HexColor("#faf7ef")
INK = HexColor("#29241e")
MUTED = HexColor("#695e4f")
ACCENT = HexColor("#894838")
RULE = HexColor("#d1c5b3")
CAPTION_LABEL = "白话解读"
WIDTH = 900
HEIGHT = 704
MARGIN = 60
CONTENT_WIDTH = WIDTH - MARGIN * 2


def read_source():
    keys = ("图号", "章次", "工作表行", "段序", "段内句序", "原文")
    entries = json.loads(SOURCE.read_text(encoding="utf-8"))["条目"]
    rows = {entry["图号"]: {key: entry[key] for key in keys} for entry in entries}
    assert len(entries) == len(rows) == 649
    assert list(rows) == [f"01-{number:05d}" for number in range(1, 650)]
    return rows


def select_font(name, variable, mac_face):
    supplied = os.environ.get(variable)
    if supplied:
        return TTFont(name, supplied)
    return TTFont(name, FONT, subfontIndex=mac_face)


def print_lines(text, font_size):
    ending_punctuation = "，。！？；：、）》」』】〕〉”’"
    opening_punctuation = "（《「『【〔〈“‘"
    sentence_boundaries = "。！？；"
    while text:
        if pdfmetrics.stringWidth(text, BODY_FONT, font_size) <= CONTENT_WIDTH:
            yield text
            return
        for index in range(len(text) - 1, 0, -1):
            if (
                text[index] not in ending_punctuation
                and text[index - 1] not in opening_punctuation
                and pdfmetrics.stringWidth(text[:index], BODY_FONT, font_size) <= CONTENT_WIDTH
            ):
                if len(text) - index < 9:
                    earlier_break = next(
                        (point for point in range(index, max(1, index // 2), -1)
                         if text[point - 1] in sentence_boundaries
                         and len(text) - point >= 9
                         and text[point] not in ending_punctuation),
                        None,
                    )
                    index = earlier_break or index - (9 - (len(text) - index))
                    while text[index] in ending_punctuation or text[index - 1] in opening_punctuation:
                        index -= 1
                yield text[:index]
                text = text[index:]
                break
        else:
            raise ValueError(f"无法断行：{text}")


def plain_chapter(chapter):
    return "第" + chapter.replace("難", "难")


def draw_page(pdf, row, raw_art, plain, note):
    page_label = row["图号"]
    modern_chapter = plain_chapter(row["章次"])
    lines = list(print_lines(plain, 19))
    y_caption = 94 + 23 * max(0, len(lines) - 3)
    art_y = y_caption + 22
    assert art_y < 270, f"{page_label} 白话需要更高的文字区"
    pdf.bookmarkPage(page_label)
    pdf.addOutlineEntry(f'{page_label}  {modern_chapter}', page_label)
    pdf.setFillColor(PAPER)
    pdf.rect(0, 0, WIDTH, HEIGHT, stroke=0, fill=1)
    pdf.setFillColor(INK)
    pdf.setFont(HEADER_FONT, 27)
    pdf.drawString(MARGIN - 12, 658, BOOK)
    pdf.setFillColor(MUTED)
    pdf.setFont(BODY_FONT, 16)
    pdf.drawString(MARGIN + 106, 660, modern_chapter)
    pdf.setFillColor(ACCENT)
    pdf.setFont("Courier", 14)
    pdf.drawRightString(WIDTH - MARGIN, 661, page_label)
    pdf.setStrokeColor(RULE)
    pdf.setLineWidth(0.55)
    pdf.line(MARGIN, 646, WIDTH - MARGIN, 646)

    pdf.drawImage(
        ImageReader(str(raw_art)),
        MARGIN,
        art_y,
        width=CONTENT_WIDTH,
        height=636 - art_y,
        preserveAspectRatio=True,
        anchor="c",
    )
    pdf.setFont(BODY_FONT, 11)
    pdf.setFillColor(MUTED)
    pdf.drawString(MARGIN, y_caption, CAPTION_LABEL)
    if note:
        pdf.setFillColor(ACCENT)
        pdf.drawRightString(WIDTH - MARGIN, y_caption, note)

    pdf.setFillColor(INK)
    pdf.setFont(BODY_FONT, 19)
    for index, line in enumerate(lines):
        pdf.drawString(MARGIN, y_caption - 28 - index * 23, line)
    pdf.showPage()


def build_album(items, stage):
    source_rows = read_source()
    figures = [item["id"] for item in items]
    number = int(figures[0].split("-")[-1])
    assert figures == list(source_rows)[number - 1:number - 1 + len(figures)]
    figure_after = list(source_rows)[number - 1 + len(figures):number + len(figures)]
    next_figure = figure_after[0] if figure_after else None
    first_figure, last_figure = figures[0], figures[-1]
    album_filename = f"{first_figure}至{last_figure}｜难经图册.pdf"
    album_path = stage / album_filename
    originals = stage / "插画"
    pages = stage / "图页"
    for directory in (originals, pages):
        directory.mkdir(parents=True, exist_ok=True)

    title_font = select_font(HEADER_FONT, "NANJING_TITLE_TTF", 1)
    body_font = select_font(BODY_FONT, "NANJING_BODY_TTF", 6)
    assert all(ord(char) in title_font.face.charToGlyph for char in BOOK)
    body_texts = [CAPTION_LABEL]
    for item in items:
        row = source_rows[item["id"]]
        body_texts.extend([plain_chapter(row["章次"]), item["plain"], item.get("note", "")])
    unsupported = {char for line in body_texts for char in line if ord(char) not in body_font.face.charToGlyph}
    assert not unsupported, f"字体缺字：{unsupported}"
    pdfmetrics.registerFont(title_font)
    pdfmetrics.registerFont(body_font)
    pdf = canvas.Canvas(str(album_path), pagesize=(WIDTH, HEIGHT), pageCompression=1)
    pdf.setTitle(f"{BOOK}逐句图册 {first_figure}至{last_figure}")
    pdf.setSubject("逐句插画和白话解读")
    entries = []
    for page_number, item in enumerate(items, 1):
        figure = item["id"]
        raw = originals / f"{figure}.png"
        shutil.copyfile(item["src"], raw)
        with Image.open(raw) as illustration:
            assert illustration.format == "PNG" and illustration.width > illustration.height
            illustration.verify()

        row = source_rows[figure]
        note = item.get("note", "")
        plain = item["plain"]
        assert plain.strip() == plain and plain and plain != row["原文"], figure
        draw_page(pdf, row, raw, plain, note)
        with raw.open("rb") as stream:
            raw_digest = hashlib.file_digest(stream, "sha256").hexdigest()
        entries.append({
            **row,
            "图页章次": plain_chapter(row["章次"]),
            "白话解读": plain,
            "插画": str(raw.relative_to(stage)),
            "图页": f"图页/{figure}.png",
            "分册页码": page_number,
            **({"短注": note} if note else {}),
            "实际生图提示": item["prompt"],
            "插画SHA256": raw_digest,
        })
    pdf.save()

    assert len({entry["插画SHA256"] for entry in entries}) == len(entries)
    pdf_reader = PdfReader(album_path)
    assert len(pdf_reader.pages) == len(entries)
    for page, entry in zip(pdf_reader.pages, entries):
        lines = page.extract_text().splitlines()
        expected = [BOOK, entry["图页章次"], entry["图号"], CAPTION_LABEL]
        if "短注" in entry:
            expected.append(entry["短注"])
        expected.extend(print_lines(entry["白话解读"], 19))
        assert lines == expected, (entry["图号"], lines)
        assert len(page.images) == 1, (entry["图号"], len(page.images))
    render_prefix = pages / ".rendered"
    subprocess.run(
        ["pdftoppm", "-png", "-r", "144", str(album_path), str(render_prefix)],
        check=True,
    )
    rendered_pages = sorted(
        pages.glob(".rendered-*.png"), key=lambda path: int(path.stem.rsplit("-", 1)[-1])
    )
    assert len(rendered_pages) == len(entries)
    for rendered, entry in zip(rendered_pages, entries):
        rendered.replace(stage / entry["图页"])

    index = {
        "书名": BOOK,
        "来源": {"清单": "中医图册逐句生图清单.xlsx", "仓库快照": "来源/难经逐句清单.json", "工作表": "难经", "总条数": len(source_rows)},
        "最近更新": datetime.now(ZoneInfo("Asia/Shanghai")).isoformat(timespec="seconds"),
        "本批张数": len(entries),
        "已完成至": last_figure,
        "下次起始图号": next_figure,
        "下次起始工作表行": source_rows[next_figure]["工作表行"] if next_figure else None,
        "下次起始章次": source_rows[next_figure]["章次"] if next_figure else None,
        "生图方式": "内置图像生成工具，每句独立生成",
        "排版方式": "横版水墨线描，每页一张图。图页和PDF分册使用简体白话，原文逐条保留在本索引。",
        "分册": [{
            "起始图号": first_figure,
            "结束图号": last_figure,
            "章次": list(dict.fromkeys(entry["章次"] for entry in entries)),
            "文件": album_filename,
            "条目": entries,
        }],
    }
    (stage / "进度索引.json").write_text(
        json.dumps(index, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"{first_figure}–{last_figure}：{len(entries)} 页，每页图号、章次、白话图注和图像均已核对。")
    print(f"下次起始：{next_figure}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("manifest", type=Path)
    parser.add_argument("stage", type=Path)
    arguments = parser.parse_args()
    build_album(json.loads(arguments.manifest.read_text()), arguments.stage)
