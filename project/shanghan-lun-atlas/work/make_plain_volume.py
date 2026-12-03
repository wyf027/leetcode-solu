import argparse
import io
import json
import os
import re
import shutil
import subprocess
from datetime import datetime
from pathlib import Path
from tempfile import TemporaryDirectory
from zoneinfo import ZoneInfo

from openpyxl import load_workbook
from PIL import Image, ImageChops, ImageStat
from pypdf import PdfReader
from reportlab.lib.utils import ImageReader
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas

from make_illustrated_volume import (
    ACCENT, BODY, CJK_FONT, DEST, HEADING, INDEX, INK, MARGIN, MUTED, PAGE, SOURCE,
    NO_LINE_END, NO_LINE_START, PAPER, PREFERRED_BREAK, RULE, WORK,
    digest, next_id, source_lines, validate_png, write_json,
)

DISPLAY_BOOK = "伤寒论"
PUBLIC_OUTPUT = WORK.parent / "outputs"
SOURCE_ROWS = WORK / "伤寒论原表.json"
PENDING_INDEX = DEST / "待审底图" / "索引.json"
LAYOUT = {
    "version": "简体白话版",
    "page_size_mm": [270, 225],
    "visible_sections": ["书名、白话章名和图号", "横版水墨线描", "白话图题", "与原句一一对应的白话正文"],
    "standalone_png": "每条一张带文字的横版图页，内容与 PDF 同页相同。",
    "production_art": "无字底图用于后续调整文字。",
    "source_text": "每条原文和章次逐字保存在索引的 text、chapter 字段。",
    "font": "宋体",
    "paper_color": "#f9f6ee",
    "caption_color": "#854d3e",
}
BODY_SIZE = 18
LEADING = 24.5
INSIDE_WIDTH = PAGE[0] - 2 * MARGIN
MAX_ART_ERROR = 2


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def register_fonts(entries):
    pdfmetrics.registerFont(TTFont(BODY, CJK_FONT, subfontIndex=3))
    pdfmetrics.registerFont(TTFont(HEADING, CJK_FONT, subfontIndex=1))
    texts = {
        BODY: [entry[key] for entry in entries for key in ("plain_text", "display_chapter")],
        HEADING: [DISPLAY_BOOK, *(entry["caption"] for entry in entries)],
    }
    for font, values in texts.items():
        glyphs = pdfmetrics.getFont(font).face.charToGlyph
        missing = {char for value in values for char in value if not char.isspace() and not glyphs.get(ord(char))}
        if missing:
            raise ValueError(f"{font} missing glyphs: {''.join(sorted(missing))}")


def wrap_plain(text):
    protected_breaks = {
        position
        for phrase in re.finditer(r"《[^《》\n]+》|“[^“”\n]{1,12}”", text)
        for position in range(phrase.start() + 1, phrase.end())
    }
    lines = source_lines(text, BODY_SIZE, INSIDE_WIDTH, protected_breaks)
    if len(lines) < 2 or len(lines[-1]) > 5:
        return lines
    tail = lines[-2] + lines[-1]
    tail_offset = len(text) - len(tail)
    positions = [
        i for i in range(max(1, len(tail) - 17), len(tail) - 7)
        if tail[i] not in NO_LINE_START and tail[i - 1] not in NO_LINE_END
        and tail_offset + i not in protected_breaks
    ]
    if not positions:
        return lines
    split = next((i for i in reversed(positions) if tail[i - 1] in PREFERRED_BREAK), positions[-1])
    return [*lines[:-2], tail[:split], tail[split:]]


def artwork_difference(left, right):
    return max(ImageStat.Stat(ImageChops.difference(left, right)).mean)


def pdf_artwork(art):
    rgb = art.convert("RGB")
    encoded = io.BytesIO()
    rgb.save(encoded, "JPEG", quality=95, subsampling=0, optimize=True)
    encoded.seek(0)
    with Image.open(encoded) as compressed:
        if artwork_difference(rgb, compressed) >= MAX_ART_ERROR:
            return ImageReader(rgb)
    encoded.seek(0)
    return ImageReader(encoded)


def draw_page(pdf, item):
    width, height = PAGE
    right = width - MARGIN
    pdf.setFillColor(PAPER)
    pdf.rect(0, 0, width, height, fill=1, stroke=0)
    pdf.setFillColor(INK)
    pdf.setFont(HEADING, 21)
    pdf.drawString(MARGIN, height - 38, DISPLAY_BOOK)
    pdf.setFillColor(MUTED)
    pdf.setFont(BODY, 12)
    pdf.drawString(MARGIN + 87, height - 37, item["display_chapter"])
    pdf.setFont("Helvetica", 11)
    pdf.drawRightString(right, height - 37, item["image_id"])
    pdf.setStrokeColor(RULE)
    pdf.setLineWidth(0.65)
    pdf.line(MARGIN, height - 51, right, height - 51)

    lines = wrap_plain(item["plain_text"])
    text_y = 36 + (len(lines) - 1) * LEADING
    title_y = text_y + 30
    art_top = height - 65
    art_bottom = title_y + 23
    if art_top - art_bottom < 205:
        raise ValueError(f'{item["image_id"]} 的白话文字太长，需要调整版面')
    with Image.open(item["asset_path"]) as art:
        scale = min(INSIDE_WIDTH / art.width, (art_top - art_bottom) / art.height)
        art_width, art_height = art.width * scale, art.height * scale
        x = MARGIN + (INSIDE_WIDTH - art_width) / 2
        y = art_top - art_height
        pdf.drawImage(pdf_artwork(art), x, y, art_width, art_height)
        pdf.setStrokeColor(RULE)
        pdf.setLineWidth(0.45)
        pdf.rect(x, y, art_width, art_height, fill=0, stroke=1)

    pdf.setStrokeColor(ACCENT)
    pdf.setLineWidth(1.1)
    pdf.line(MARGIN, title_y + 4.5, MARGIN + 16, title_y + 4.5)
    pdf.setFillColor(ACCENT)
    pdf.setFont(HEADING, 14)
    pdf.drawString(MARGIN + 23, title_y, item["caption"])
    pdf.setFillColor(INK)
    pdf.setFont(BODY, BODY_SIZE)
    for position, line in enumerate(lines):
        pdf.drawString(MARGIN, text_y - position * LEADING, line)
    pdf.showPage()


def check_pdf(pdf_path, entries, compare_art=False):
    reader = PdfReader(pdf_path)
    assert len(reader.pages) == len(entries)
    for page, item in zip(reader.pages, entries, strict=True):
        expected = [DISPLAY_BOOK, item["display_chapter"], item["image_id"], item["caption"]]
        expected.extend(wrap_plain(item["plain_text"]))
        assert page.extract_text().splitlines() == expected, item["image_id"]
        assert len(page.images) == 1, item["image_id"]
        if compare_art:
            with Image.open(item["asset_path"]) as raw, Image.open(io.BytesIO(page.images[0].data)) as embedded:
                assert raw.size == embedded.size
                assert artwork_difference(raw.convert("RGB"), embedded.convert("RGB")) < MAX_ART_ERROR, item["image_id"]


def procurement(editorial, index):
    lookup = {item["image_id"]: item for item in read_json(SOURCE_ROWS)}
    existing = {item["image_id"]: item for item in index["entries"]}
    pending = {item["image_id"]: item for item in read_json(PENDING_INDEX)["entries"]} if PENDING_INDEX.is_file() else {}
    rows = list(editorial["rows"])
    assert rows and all(code in lookup for code in rows)
    start_number = int(rows[0].split("-")[1])
    assert rows == [f"02-{i:05d}" for i in range(start_number, start_number + len(rows))]
    assert rows[-1] in existing or start_number == index["completed"] + 1
    for code in rows:
        source = lookup[code]
        before = existing.get(code)
        if before is None:
            approved = WORK / f"approved_{code}.json"
            generated = WORK / f"asset_{code}.json"
            if approved.exists() or generated.exists():
                art = read_json(approved if approved.exists() else generated)
                asset_path = Path(art["generated_path"])
            else:
                art = pending[code]
                asset_path = DEST / art["raw_image"]
                assert digest(asset_path) == art["sha256"], f"{code} 的待审底图校验失败。请确认已取回对应的 Git LFS 文件。"
            scene_prompt = art["scene_prompt"]
            assert art["image_id"] == code
        else:
            art = before
            asset_path = DEST / before.get("raw_image", before["image"])
            assert digest(asset_path) == before.get("raw_sha256", before["sha256"])
            scene_prompt = before["scene_prompt"]
        validate_png(asset_path)
        caption, plain_text = editorial["rows"][code]
        assert caption and plain_text
        yield {
            **{key: source[key] for key in ("image_id", "chapter", "sheet_row", "paragraph", "sentence", "text")},
            "display_chapter": editorial["chapter_names"][source["chapter"]],
            "caption": caption,
            "plain_text": plain_text,
            "scene_prompt": scene_prompt,
            **({"edit_prompt": art["edit_prompt"]} if "edit_prompt" in art else {}),
            "asset_path": str(asset_path),
            "raw_image": f"无字底图/{code}.png",
            "raw_sha256": digest(asset_path),
            "image": f"插画/{code}.png",
        }


def check_source(index, entries):
    keys = ("image_id", "chapter", "paragraph", "sentence", "text")
    if SOURCE == SOURCE_ROWS:
        assert digest(SOURCE_ROWS) == index["source_snapshot_sha256"]
        snapshot = {row["sheet_row"]: row for row in read_json(SOURCE_ROWS)}
        for entry in entries:
            original = snapshot[entry["sheet_row"]]
            assert all(original[key] == entry[key] for key in keys), entry["image_id"]
        return
    with SOURCE.open("rb") as source:
        book = load_workbook(source, read_only=True, data_only=True)
        try:
            rows = book[index["source_sheet"]].iter_rows(
                min_row=entries[0]["sheet_row"], max_row=entries[-1]["sheet_row"],
                min_col=2, max_col=6, values_only=True,
            )
            for entry, row in zip(entries, rows, strict=True):
                expected = tuple(entry[key] for key in keys)
                assert row == expected, entry["image_id"]
        finally:
            book.close()


def render_volume(editorial, index, folder, preparation_date, source_index_sha256):
    entries = list(procurement(editorial, index))
    check_source(index, entries)
    register_fonts(entries)
    start, end = entries[0]["image_id"], entries[-1]["image_id"]
    pdf_name = f"伤寒论_{start}_{end}.pdf"
    pdf_path = folder / pdf_name
    pdf = canvas.Canvas(str(pdf_path), pagesize=PAGE, pageCompression=1, invariant=1)
    pdf.setDateFormatter(lambda *_: preparation_date.strftime("D:%Y%m%d"))
    pdf.setTitle(f"《伤寒论》白话插画图册 {start}–{end}")
    pdf.setSubject("《伤寒论》逐句插画和白话正文")
    pdf.setCreator("Codex")
    pdf.setAuthor("")
    for item in entries:
        draw_page(pdf, item)
    pdf.save()
    check_pdf(pdf_path, entries, compare_art=True)
    subprocess.run(["pdftoppm", "-scale-to", "1700", "-png", str(pdf_path), str(folder / "page")], check=True)
    pngs = sorted(folder.glob("page-*.png"))
    assert len(pngs) == len(entries)
    for number, (item, image_path) in enumerate(zip(entries, pngs, strict=True), 1):
        validate_png(image_path)
        item["staged_page"] = image_path.name
        item["sha256"] = digest(image_path)
        item["pdf"] = f"分册/{pdf_name}"
        item["pdf_page"] = number
    prior_batch = next((batch for batch in index["batches"] if batch["start_image_id"] == start), None)
    if prior_batch:
        shared_prompt = prior_batch["shared_prompt"]
    else:
        shared_prompt = read_json(WORK / f"scenes_{start}_{end}.json")["shared_prompt"]
    batch = {
        "start_image_id": start,
        "end_image_id": end,
        "count": len(entries),
        "pdf": f"分册/{pdf_name}",
        "pdf_sha256": digest(pdf_path),
        "date": preparation_date.isoformat(),
        "image_tool": "image_gen",
        "shared_prompt": shared_prompt,
        "edition": LAYOUT["version"],
    }
    write_json(folder / "prepared.json", {
        "source_index_sha256": source_index_sha256,
        "batch": batch,
        "entries": entries,
    })
    return pdf_name


def prepare(editorial, index, folder, preparation_date):
    source_index_sha256 = digest(INDEX)
    folder.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix=".prepare-", dir=folder) as temporary_path:
        temporary = Path(temporary_path)
        pdf_name = render_volume(editorial, index, temporary, preparation_date, source_index_sha256)
        artifacts = [temporary / pdf_name, *sorted(temporary.glob("page-*.png"))]
        for artifact in artifacts:
            os.replace(artifact, folder / artifact.name)
        os.replace(temporary / "prepared.json", folder / "prepared.json")
    print(folder / pdf_name)


def publish_file(source, target, checksum):
    if target.exists() and digest(target) == checksum:
        return
    assert digest(source) == checksum, source
    target.parent.mkdir(exist_ok=True, parents=True)
    staging = target.with_name(f".{target.name}.{os.getpid()}.tmp")
    try:
        try:
            os.link(source, staging)
        except OSError:
            shutil.copy2(source, staging)
        os.replace(staging, target)
    finally:
        staging.unlink(missing_ok=True)
    assert digest(target) == checksum, target


def publish(index, folder, expose_locally):
    prepared = read_json(folder / "prepared.json")
    assert digest(INDEX) == prepared["source_index_sha256"], "进度索引在排版期间发生了变化"
    entries, batch = prepared["entries"], prepared["batch"]
    register_fonts(entries)
    pdf_path = folder / Path(batch["pdf"]).name
    check_pdf(pdf_path, entries)

    for item in entries:
        source = Path(item.pop("asset_path"))
        publish_file(source, DEST / item["raw_image"], item["raw_sha256"])
    for item in entries:
        source = folder / item.pop("staged_page")
        publish_file(source, DEST / item["image"], item["sha256"])
    pdf_target = DEST / batch["pdf"]
    publish_file(pdf_path, pdf_target, batch["pdf_sha256"])
    current = {item["image_id"]: item for item in index["entries"]}
    current.update({item["image_id"]: item for item in entries})
    index["entries"] = [current[code] for code in sorted(current)]
    index["batches"] = sorted(
        [prior for prior in index["batches"] if prior["start_image_id"] != batch["start_image_id"]] + [batch],
        key=lambda item: item["start_image_id"],
    )
    records = read_json(SOURCE_ROWS)
    index["layout"] = LAYOUT
    index["completed"] = len(index["entries"])
    index["plain_completed"] = sum("plain_text" in item for item in index["entries"])
    assert [item["image_id"] for item in index["entries"]] == [item["image_id"] for item in records[:index["completed"]]]
    index["next_image_id"] = next_id(records, index["completed"])
    index["next_source"] = (
        {key: records[index["completed"]][key] for key in ("sheet_row", "chapter")}
        if index["next_image_id"]
        else None
    )
    write_json(INDEX, index)
    if expose_locally:
        publish_file(pdf_target, PUBLIC_OUTPUT / pdf_target.name, batch["pdf_sha256"])
        snapshot = f'伤寒论进度索引_{batch["end_image_id"]}.json'
        publish_file(INDEX, PUBLIC_OUTPUT / snapshot, digest(INDEX))
    print(pdf_target)
    print(INDEX)
    print(f'{index["plain_completed"]}/{index["total"]} 白话配图完成，下一条 {index["next_image_id"]}')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("phase", choices=["prepare", "publish"])
    parser.add_argument("editorial", type=Path)
    parser.add_argument("--show-output", action="store_true")
    args = parser.parse_args()
    editorial = read_json(args.editorial)
    sequence = list(editorial["rows"])
    folder = WORK / f"白话版_{sequence[0]}_{sequence[-1]}"
    index = read_json(INDEX)
    if args.phase == "prepare":
        prepare(editorial, index, folder, datetime.now(ZoneInfo("Asia/Shanghai")).date())
    else:
        publish(index, folder, args.show_output)


if __name__ == "__main__":
    main()
