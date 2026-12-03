# 清代史逐句图册交接

请接手六本清代历史与文化著作的逐句配图任务。我的要求是“一句话配一张图，不要少”。按书分派并行子任务，从已保存的原编号缺口继续。

## 恢复交接资料

五个分卷和校验文件保存在 `wyf027/leetcode-solu` 的公开分支 `qing-atlas-handoff`，分卷由 Git LFS 管理。准备约 14 GiB 可用磁盘空间，用于下载分卷、Git LFS 缓存及解包。需要 `git-lfs`、`zstd`、`tar` 和 `sha256sum`。

[交接分支文件](https://github.com/wyf027/leetcode-solu/tree/qing-atlas-handoff)

在新的工作目录中运行以下命令：

```bash
set -euo pipefail
GIT_LFS_SKIP_SMUDGE=1 git clone --depth 1 --single-branch \
  --branch qing-atlas-handoff https://github.com/wyf027/leetcode-solu.git qing-atlas-download
cd qing-atlas-download
git lfs install --local
git lfs pull --include='atlas.tar.zst.part-*' --exclude=''
sha256sum -c SHA256SUMS
mkdir -p restored
cat atlas.tar.zst.part-0[0-4] | zstd -dc | tar -xf - -C restored
```

- 成品在 `restored/shared/downloads/逐句图册/续编/`。五本阶段合订本在其下的 `按书合订/`，《清代学术概论》的合订本在成品目录顶层。
- 缺图清单是成品目录内的 `逐句图册-缺图与缺底本清单.csv`。可先从交接分支直接下载这份清单。
- 续制资料在 `restored/scratch/清史图册续制/`。其中含已有图、图注、句号索引和排版脚本。旧脚本中的 `/workspace`、`/tmp/qing-next` 和 `/tmp/wang-*` 等路径需要映射到解包后的实际位置。先验证小批量输出，保存到新文件。

## 六本书的交付基线

| 书名 | 图页 | 已知缺口 |
|---|---:|---|
| 《清代学术概论》 | 1,790 | 三篇序、正文三十三节均有图。正文是对应1924年版的简体转写，尚未逐字校勘。扫描原书已在成品目录。 |
| 《叫魂》 | 4,220 | 缺930幅。第五、六、八、九、十章依次缺81、64、257、497、31幅。 |
| 《权力的毛细管作用》 | 6,012 | 缺3,249幅。第七至十二章依次缺126、1,261、330、439、470、536幅，附录缺87幅。 |
| 《明清福建家族组织与社会变迁》 | 4,514 | 缺1,806幅。第三至五章分别缺209、919、48幅，附录一、二分别缺203、427幅。 |
| 《何为中国？》 | 267 | 公开试读在导论注23中断，需完整中文底本。 |
| 《中国现代国家的起源》 | 192 | 公开试读在译者导言印刷页第11页中断，需完整中文底本。同一合订本的序言材料来自不同版本。 |

已有16,995图页，含注释、书目、图表和部分封面。请先用合订本与缺图清单复核。已知缺号合计5,985项，两本缺完整底本的书尚无法统计剩余句数。

- 《叫魂》采用上海三联1999年版扫描本及已有补序来源。[原书扫描](https://law.scu.edu.cn/__local/C/AB/BC/182BE9CE819602CEDECB9F38DCD_9C500276_CDB1A2.pdf)
- 《权力的毛细管作用》采用2013年初版。[台湾华文电子书库](https://taiwanebook.ncl.edu.tw/zh-tw/book/NCL-004439700/reader)
- 《明清福建家族组织与社会变迁》采用2009年版。[厦门大学原书页面](https://crlhd.xmu.edu.cn/info/1035/4151.htm)
- 《何为中国？》找到完整中文版后，先核对目录及导论注22至23的衔接。[牛津大学出版社试读](https://www.oupchina.com.hk/website/var/assets/at/2014/2014_03_preview.pdf)
- 《中国现代国家的起源》找到完整中文版后，先核对版次及导言第11页的跨页残句。[香港中文大学出版社试读](https://cup.cuhk.edu.hk/image/catalog/preview/9789882373648_SampleChapter.pdf)

## 制作和验收

1. 先从已有底本的三本书并行补图，同时查找另外两本完整中文底本。遇到底本访问或绘图额度限制时，记录受影响的范围，并继续可以完成的部分。
2. 按原句逐条制图，保留版本、章内原编号、页码和图片路径。抽象论述可用关系图，数据可用图表。续作沿用原版式，缺号插回原位。用独立配图覆盖每条，避免占位、重复和一图拆分填数。
3. 每批核对图义、漏号、重号、跨页定位及空白页。保留可重跑的索引和剩余缺号清单。
4. 按书交付带章节书签的合订PDF，分别报告新增图页、累计图页、剩余缺号及缺底本范围。底本完整且逐条核对通过后，方可标记全书完成。
