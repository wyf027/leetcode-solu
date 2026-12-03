# 《伤寒论》白话插画图册

> 此草稿已附全部 23 册 PDF（02-00001 至 02-00366），以及续做用的全部 39 张待审底图。进度索引记录本机核对后的完整进度。前 366 页的独立 PNG 正在补传。

全书按清单中的 1,761 条原文顺序，每条配一张横版水墨线描。每张成品图和对应的 PDF 页都配简体白话标题与正文。图号、原章次、原句和清单行号可以在[进度索引](进度索引.json)中查到。

## 这次提交的进度

- **02-00001 至 02-00366** 已排版并逐页核对，共 366 张成品图和 23 册 PDF。 [最近一册](分册/伤寒论_02-00351_02-00366.pdf)
- **02-00367 至 02-00405** 已有 39 张底图，等审图和排版。 [待审底图索引](待审底图/索引.json)
- 全书的白话稿和构图草案已准备齐。先从 **02-00367** 审图和排版，再从 **02-00406** 继续生图。

## 目录

- [分册](分册)存放可查找文字的 PDF。
- [插画](插画)存放按图号命名的独立白话图页。
- [无字底图](无字底图)存放已入册图页使用的原始插画。
- [待审底图](待审底图)存放已有图像、尚未入册的条目。
- [work](work)存放原表快照、白话稿、每条构图草案和续做脚本。

## 续做

用 Git LFS 取回本项目的 PNG 和 PDF。以下命令从仓库根目录运行。

```sh
git lfs pull --include='project/shanghan-lun-atlas/**' --exclude=''
cd project/shanghan-lun-atlas
```

排版使用 Python 3.12、Pillow、openpyxl、pypdf、ReportLab、Poppler 的 `pdftoppm` 和 macOS 宋体字体。可以用 `SHANGHAN_SONGTI_FONT` 指定宋体 TTC 文件。如果接手环境有共享 Excel，可以将 `SHANGHAN_SOURCE_WORKBOOK` 指向它来核对原表。仓库另带逐行校验过的《伤寒论》工作表快照，供没有共享 Excel 的环境使用。

```sh
python3 work/batch_status.py
python3 work/check_plain_drafts.py --complete
python3 work/check_plain_progress.py --all-files
```

以进度索引的 `next_image_id` 为准。先处理已有待审底图，确认内容与本句相符，画面没有模型生成的文字。缺图时在 Codex 里使用内置 ImageGen，让每条原文独立生成一张。构图文件的 `shared_prompt` 规定统一的画风，`scenes` 给出每条的画面。可在 `functions.exec` 里载入 `work/generate_batch.js`，传入文件名里的批次范围、`tools`、`text` 和 `yield_control`。脚本按图号跳过已有记录。

每册先运行 `prepare`，再用 `preview_volume.py` 生成拼版、检查画面和文字。确认后运行 `publish`。以下是处理当前第一册待审底图的命令。

```sh
batch=02-00367_02-00382
python3 work/make_plain_volume.py prepare "work/白话_${batch}.json"
python3 work/preview_volume.py "work/白话版_${batch}/伤寒论_${batch}.pdf" "work/白话版_${batch}" 16 --use-existing
# 先逐页检查拼版，确认之后再执行下面两行。
python3 work/make_plain_volume.py publish "work/白话_${batch}.json"
python3 work/check_plain_progress.py --all-files --latest-batch
```

全书完工时，使用 `python3 work/check_plain_progress.py --all-files --complete`，核对 1,761 条成品、底图、索引和所有分册。
