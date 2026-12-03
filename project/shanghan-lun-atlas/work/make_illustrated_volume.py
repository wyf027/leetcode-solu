import argparse
import hashlib
import io
import json
import os
import shutil
import tempfile
from datetime import date, datetime
from pathlib import Path
from zoneinfo import ZoneInfo

from PIL import Image
from pypdf import PdfReader
from reportlab.lib.colors import HexColor
from reportlab.lib.units import mm
from reportlab.lib.utils import ImageReader
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas


WORK = Path(__file__).resolve().parent
SOURCE = Path(os.environ.get("SHANGHAN_SOURCE_WORKBOOK", WORK / "伤寒论原表.json")).resolve()
DEST = Path(os.environ.get("SHANGHAN_ATLAS_ROOT", WORK.parent)).resolve()
INDEX = DEST / "进度索引.json"
BOOK = "傷寒論"
PAGE = (270 * mm, 225 * mm)
MARGIN = 45
INK = HexColor("#27231f")
MUTED = HexColor("#635a51")
RULE = HexColor("#d6cbbc")
ACCENT = HexColor("#854d3e")
PAPER = HexColor("#f9f6ee")
CJK_FONT = os.environ.get("SHANGHAN_SONGTI_FONT", "/System/Library/Fonts/Supplemental/Songti.ttc")
BODY = "SongBody"
HEADING = "SongHeading"
NO_LINE_START = set("，。、；：？！）》】〉」』〕”’…")
NO_LINE_END = set("（《【〈「『〔“‘")
PREFERRED_BREAK = set("，。、；：？！")


def write_json(path, payload):
    draft = path.with_name(f".{path.name}.{os.getpid()}.tmp")
    draft.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    os.replace(draft, path)


def digest(path):
    with path.open("rb") as document:
        return hashlib.file_digest(document, "sha256").hexdigest()


def validate_png(path):
    with Image.open(path) as artwork:
        assert artwork.format == "PNG" and artwork.width >= 1300
        assert artwork.width > artwork.height
        artwork.verify()


def publish_illustrations(entries):
    folder = DEST / "插画"
    folder.mkdir(parents=True, exist_ok=True)
    for item in entries:
        source = Path(item.pop("generated_path"))
        validate_png(source)
        target = folder / f'{item["image_id"]}.png'
        if target.exists():
            if digest(target) != digest(source):
                raise FileExistsError(target)
        else:
            scratch = target.with_name(f".{target.name}.{os.getpid()}.tmp")
            shutil.copyfile(source, scratch)
            try:
                os.link(scratch, target)
            finally:
                scratch.unlink()
        item["image"] = str(target.relative_to(DEST))
        item["sha256"] = digest(target)


def register_fonts(strings):
    pdfmetrics.registerFont(TTFont(BODY, CJK_FONT, subfontIndex=5))
    pdfmetrics.registerFont(TTFont(HEADING, CJK_FONT, subfontIndex=2))
    for font in (BODY, HEADING):
        glyphs = pdfmetrics.getFont(font).face.charToGlyph
        missing = {char for value in strings for char in value if not char.isspace() and not glyphs.get(ord(char))}
        if missing:
            raise ValueError(f"{font} missing glyphs: {''.join(sorted(missing))}")


def source_lines(text, size, max_width, avoid_breaks=None):
    if "\n" in text:
        return [line for paragraph in text.split("\n") for line in source_lines(paragraph, size, max_width)]
    widths = {char: pdfmetrics.stringWidth(char, BODY, size) for char in set(text)}
    lines = []
    start = 0
    current_width = 0
    avoid_breaks = avoid_breaks or set()
    for position, char in enumerate(text):
        current_width += widths[char]
        if current_width > max_width:
            split = position
            if char in NO_LINE_START or text[position - 1] in NO_LINE_END:
                split -= 1
            while split > start + 1 and split in avoid_breaks:
                split -= 1
            for candidate in range(split, max(start + 1, split - 4) - 1, -1):
                if (
                    candidate not in avoid_breaks
                    and text[candidate - 1] in PREFERRED_BREAK
                    and text[candidate] not in NO_LINE_START
                ):
                    split = candidate
                    break
            lines.append(text[start:split])
            start = split
            current_width = sum(widths[letter] for letter in text[start:position + 1])
    lines.append(text[start:])
    assert "".join(lines) == text
    assert all(pdfmetrics.stringWidth(line, BODY, size) <= max_width + 0.01 for line in lines)
    return lines


def draw_entry(pdf, item):
    width, height = PAGE
    inside = width - 2 * MARGIN
    right = width - MARGIN
    pdf.setFillColor(PAPER)
    pdf.rect(0, 0, width, height, fill=1, stroke=0)
    pdf.setFillColor(INK)
    pdf.setFont(HEADING, 21)
    pdf.drawString(MARGIN, height - 38, BOOK)
    pdf.setFillColor(MUTED)
    pdf.setFont(BODY, 12)
    pdf.drawString(MARGIN + 86, height - 37, item["chapter"])
    pdf.setFont("Helvetica", 11)
    pdf.drawRightString(right, height - 37, item["image_id"])
    pdf.setStrokeColor(RULE)
    pdf.setLineWidth(0.65)
    pdf.line(MARGIN, height - 51, right, height - 51)

    source_size = 18.5
    leading = 24.5
    lines = source_lines(item["text"], source_size, inside)
    source_y = 38 + (len(lines) - 1) * leading
    caption_y = source_y + 33
    artwork_bottom = caption_y + 17
    artwork_top = height - 65
    with Image.open(DEST / item["image"]) as artwork:
        scale = min(inside / artwork.width, (artwork_top - artwork_bottom) / artwork.height)
        image_width, image_height = artwork.width * scale, artwork.height * scale
        x_pos = MARGIN + (inside - image_width) / 2
        y_pos = artwork_top - image_height
        image_buffer = io.BytesIO()
        artwork.convert("RGB").save(image_buffer, format="JPEG", quality=95, subsampling=0, optimize=True)
        image_buffer.seek(0)
        pdf.drawImage(ImageReader(image_buffer), x_pos, y_pos, image_width, image_height)
        pdf.setLineWidth(0.45)
        pdf.rect(x_pos, y_pos, image_width, image_height, fill=0, stroke=1)

    pdf.setStrokeColor(ACCENT)
    pdf.setLineWidth(1.1)
    pdf.line(MARGIN, caption_y + 3.7, MARGIN + 16, caption_y + 3.7)
    pdf.setFillColor(ACCENT)
    pdf.setFont(HEADING, 12)
    pdf.drawString(MARGIN + 23, caption_y, item["caption"])
    pdf.setFillColor(INK)
    pdf.setFont(BODY, source_size)
    for i, line in enumerate(lines):
        pdf.drawString(MARGIN, source_y - i * leading, line)
    pdf.showPage()


def prepare_volume(pdf_path, entries, range_name, production_date):
    register_fonts([BOOK, *(item[key] for item in entries for key in ("chapter", "text", "caption"))])
    pdf = canvas.Canvas(str(pdf_path), pagesize=PAGE, pageCompression=1, invariant=1)
    pdf.setDateFormatter(lambda *_: production_date.strftime("D:%Y%m%d"))
    pdf.setTitle(f"《{BOOK}》逐句插畫圖冊 {range_name}")
    pdf.setSubject("中醫圖冊逐句生圖清單 · 傷寒論")
    pdf.setCreator("Codex")
    pdf.setAuthor("")
    for item in entries:
        draw_entry(pdf, item)
    pdf.save()
    check_volume(pdf_path, entries)


def check_volume(pdf_path, entries):
    reader = PdfReader(pdf_path)
    assert len(reader.pages) == len(entries)
    for page, item in zip(reader.pages, entries, strict=True):
        lines = page.extract_text().split("\n")
        expected = [BOOK, item["chapter"], item["image_id"], item["caption"]]
        expected.extend(source_lines(item["text"], 18.5, PAGE[0] - 2 * MARGIN))
        if lines != [*expected, ""]:
            raise ValueError(f"{item['image_id']} PDF text mismatch: {lines!r}")
        assert len(page.images) == 1, item["image_id"]


def next_id(records, n_completed):
    return records[n_completed]["image_id"] if n_completed < len(records) else None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("phase", choices=["prepare", "commit"])
    parser.add_argument("artwork_plan", type=Path)
    parser.add_argument("--date", type=date.fromisoformat, default=datetime.now(ZoneInfo("Asia/Shanghai")).date())
    args = parser.parse_args()
    records = json.loads((WORK / "伤寒论原表.json").read_text(encoding="utf-8"))
    plan = json.loads(args.artwork_plan.read_text(encoding="utf-8"))
    index = json.loads(INDEX.read_text(encoding="utf-8")) if INDEX.exists() else {
        "book": "伤寒论",
        "source_workbook": str(SOURCE),
        "source_sheet": "伤寒论",
        "total": len(records),
        "completed": 0,
        "next_image_id": records[0]["image_id"],
        "layout": {
            "page_size_mm": [270, 225],
            "reading_order": ["书名、原表章次、图号", "插画", "短图题", "原文"],
            "font": "宋体",
            "paper_color": "#f9f6ee",
            "caption_color": "#854d3e",
        },
        "batches": [],
        "entries": [],
    }
    assert index["total"] == len(records)
    first_offset = index["completed"]
    assert [item["image_id"] for item in index["entries"]] == [r["image_id"] for r in records[:first_offset]]
    assert index["next_image_id"] == next_id(records, first_offset)
    active_source = records[first_offset:first_offset + len(plan["illustrations"])]
    entries = []
    for art, source in zip(plan["illustrations"], active_source, strict=True):
        assert art["image_id"] == source["image_id"]
        entries.append({**{k: source[k] for k in ("image_id", "sheet_row", "chapter", "paragraph", "sentence", "text")}, **art})
    start, end = entries[0]["image_id"], entries[-1]["image_id"]
    range_name = f"{start}–{end}"
    vol_name = f"伤寒论_{start}_{end}.pdf"
    pdf_path = WORK / vol_name
    batch = {
        "start_image_id": start,
        "end_image_id": end,
        "count": len(entries),
        "pdf": f"分册/{vol_name}",
        "date": args.date.isoformat(),
        "image_tool": "image_gen",
        "shared_prompt": plan["shared_prompt"],
    }
    target = DEST / batch["pdf"]
    if args.phase == "prepare":
        publish_illustrations(entries)
        prepare_volume(pdf_path, entries, range_name, args.date)
        write_json(WORK / "prepared_batch.json", {"batch": batch, "entries": entries})
        print(pdf_path)
        return

    prepared = json.loads((WORK / "prepared_batch.json").read_text(encoding="utf-8"))
    assert prepared["batch"] == batch
    for page, (item, original) in enumerate(zip(prepared["entries"], entries, strict=True), start=1):
        assert item["image_id"] == original["image_id"]
        assert digest(DEST / item["image"]) == item["sha256"]
        item["pdf"] = batch["pdf"]
        item["pdf_page"] = page
    register_fonts([BOOK, *(item[key] for item in prepared["entries"] for key in ("chapter", "text", "caption"))])
    check_volume(pdf_path, prepared["entries"])
    target.parent.mkdir(parents=True, exist_ok=True)
    batch["pdf_sha256"] = digest(pdf_path)
    if target.exists():
        if digest(target) != batch["pdf_sha256"]:
            raise FileExistsError(target)
    else:
        with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as tmp:
            staging = Path(tmp.name)
            with pdf_path.open("rb") as source:
                shutil.copyfileobj(source, tmp)
        try:
            os.link(staging, target)
        finally:
            staging.unlink()
    index["entries"].extend(prepared["entries"])
    index["batches"].append(batch)
    index["completed"] = len(index["entries"])
    index["next_image_id"] = next_id(records, index["completed"])
    index["next_source"] = (
        {key: records[index["completed"]][key] for key in ("sheet_row", "chapter")}
        if index["next_image_id"]
        else None
    )
    write_json(INDEX, index)
    print(target)
    print(INDEX)
    print(f'{index["completed"]}/{index["total"]}; next {index["next_image_id"]}')


if __name__ == "__main__":
    main()
