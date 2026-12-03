"""Check the correspondence between the workbook snapshot, text and scene drafts."""

import argparse
import json
from pathlib import Path


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def check_drafts(work, require_complete):
    source_rows = read_json(work / "伤寒论原表.json")
    source = {row["image_id"]: row for row in source_rows}
    covered = []
    for plain_path in sorted(work.glob("白话_02-*.json")):
        plain = read_json(plain_path)
        range_ids = list(plain["rows"])
        assert range_ids, plain_path
        assert plain_path.stem == f"白话_{range_ids[0]}_{range_ids[-1]}", plain_path
        for image_id, strings in plain["rows"].items():
            assert source[image_id]["chapter"] in plain["chapter_names"], image_id
            assert len(strings) == 2 and all(s.strip() for s in strings), image_id

        scenes_path = work / plain_path.name.replace("白话_", "scenes_", 1)
        # The first booklet predates the per-batch scene file; its published index has the prompts.
        if range_ids[0] != "02-00001" or scenes_path.exists():
            scenes = read_json(scenes_path)
            assert scenes["shared_prompt"].strip(), scenes_path
            assert [scene[0] for scene in scenes["scenes"]] == range_ids, scenes_path
            for image_id, title, prompt in scenes["scenes"]:
                assert title.strip() and len(prompt.strip()) > 25, image_id
        covered.extend(range_ids)

    expected = list(source) if require_complete else list(source)[: len(covered)]
    assert covered == expected, "Drafts must match workbook order without gaps or duplicates."
    print(f"Drafted and structurally checked {len(covered)}/{len(source)} entries, through {covered[-1]}.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--complete", action="store_true")
    args = parser.parse_args()
    check_drafts(Path(__file__).resolve().parent, args.complete)
