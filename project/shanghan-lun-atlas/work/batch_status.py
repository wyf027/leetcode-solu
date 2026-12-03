"""Show pending artwork for the next booklets without changing publication state."""

from make_illustrated_volume import DEST, INDEX, WORK
from make_plain_volume import read_json


def ready_for_layout(image_id):
    return (DEST / "待审底图" / f"{image_id}.png").is_file() or any(
        (WORK / f"{prefix}_{image_id}.json").is_file() for prefix in ("approved", "asset")
    )


def main():
    index = read_json(INDEX)
    print(f"成品 {index['plain_completed']}/{index['total']}，续做 {index['next_image_id']}")
    if not index["next_image_id"]:
        return
    last_published = index["plain_completed"]
    remaining = (
        batch for batch in sorted(WORK.glob("白话_02-*.json"))
        if int(batch.stem.rsplit("-", 1)[1]) > last_published
    )
    for _, batch in zip(range(4), remaining):
        ids = list(read_json(batch)["rows"])
        missing = [image_id for image_id in ids if not ready_for_layout(image_id)]
        count = len(ids) - len(missing)
        suffix = "底图齐全" if not missing else "缺 " + "、".join(missing)
        print(f"{ids[0]}_{ids[-1]} {count}/{len(ids)} {suffix}")


if __name__ == "__main__":
    main()
