import argparse
import hashlib
import json
import os
from pathlib import Path
from shutil import copyfile
from tempfile import NamedTemporaryFile

from PIL import Image
from pypdf import PdfReader

from layout_nanjing import PROJECT, read_source


ROOT = PROJECT
INDEX = "进度索引.json"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def atomic_copy(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile(dir=target.parent, prefix=".pending-", delete=False) as handle:
        temp = Path(handle.name)
    try:
        copyfile(source, temp)
        temp.chmod(0o644)
        os.replace(temp, target)
    finally:
        temp.unlink(missing_ok=True)


def pending_updates(stages, existing, allow_revisions):
    volumes = {volume["起始图号"]: volume for volume in existing["分册"]}
    files = []
    for stage in stages:
        staged = read_json(stage / INDEX)
        for volume in staged["分册"]:
            first = volume["起始图号"]
            previous = volumes.get(first)
            if previous:
                assert allow_revisions and previous["结束图号"] == volume["结束图号"], first
            volumes[first] = volume
            pdf_path = stage / volume["文件"]
            assert len(PdfReader(pdf_path).pages) == len(volume["条目"])
            files.append((pdf_path, ROOT / volume["文件"]))
            for entry in volume["条目"]:
                raw_path = stage / entry["插画"]
                raw_target = ROOT / entry["插画"]
                assert digest(raw_path) == entry["插画SHA256"], raw_path
                if raw_target.exists():
                    assert digest(raw_target) == entry["插画SHA256"], raw_target
                else:
                    files.append((raw_path, raw_target))
                page_path = stage / entry["图页"]
                with Image.open(page_path) as page:
                    assert page.size == (1800, 1408), page_path
                    page.verify()
                files.append((page_path, ROOT / entry["图页"]))
    return list(dict(sorted(volumes.items())).values()), files, staged


def publish(stages, allow_revisions):
    source = read_source()
    current = read_json(ROOT / INDEX)
    volumes, files, most_recent = pending_updates(stages, current, allow_revisions)
    complete = [entry for volume in volumes for entry in volume["条目"]]
    for entry in complete:
        for key, value in source[entry["图号"]].items():
            assert entry[key] == value, (entry["图号"], key)
        assert entry.get("白话解读"), entry["图号"]
    figures = [entry["图号"] for entry in complete]
    assert figures == list(source)[:len(complete)]
    assert len({entry["插画SHA256"] for entry in complete}) == len(complete)
    remaining = list(source.values())[len(complete):]
    next_row = remaining[0] if remaining else {}
    merged = {
        **most_recent,
        "累计已完成": len(complete),
        "已完成至": figures[-1],
        "下次起始图号": next_row.get("图号"),
        "下次起始工作表行": next_row.get("工作表行"),
        "下次起始章次": next_row.get("章次"),
        "分册": volumes,
    }
    for original, target in files:
        atomic_copy(original, target)
    for volume in volumes:
        assert (ROOT / volume["文件"]).is_file()
        for entry in volume["条目"]:
            assert (ROOT / entry["插画"]).is_file()
            assert (ROOT / entry["图页"]).is_file()
    verified_index = stages[-1] / "合并后进度索引.json"
    verified_index.write_text(json.dumps(merged, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    atomic_copy(verified_index, ROOT / INDEX)
    assert read_json(ROOT / INDEX) == merged
    print(f"已完成 {len(complete)}/{len(source)}，下次起始图号 {next_row.get('图号')}。")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("stages", nargs="+", type=Path)
    parser.add_argument("--允许改版", dest="allow_revisions", action="store_true")
    args = parser.parse_args()
    publish(args.stages, args.allow_revisions)
