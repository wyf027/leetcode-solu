# 维护与迁移记录

## 新增题目

在仓库根目录使用 Python 3.10 或更高版本。执行 `python3 scripts/library.py new 300` 可在该题目录新建 notes.md，已有同名文件会受到保护。也可直接添加源文件。普通 LeetCode 题号至少四位，使用 0300 这样的目录名。同题的不同解法用不同文件名，例如 动态规划.md 和 线段树.md。其他平台按 problems 下的平台存放，竞赛按场次放在 contests。专题、模板、课程与复习资料分别放在 topics、templates、courses 和 review。

运行 `python3 scripts/library.py check` 更新导航并检查链接。运行 `python3 scripts/library.py duplicates` 查看内容相同的文件。空白占位文件保留，标记为待补。相同内容可能来自不同的学习上下文，检查程序不会自行删除。跨仓资料的基准清单在 catalog 下，修改 pages.json、projects.json 和 videos.json 即可重新生成导航。原路径保存在 paths.json，修改旧题位置时同步修改它。可直接打开 [检索页](docs/index.html)，或使用 [Markdown 索引](INDEX.md)。

## 从旧仓库查找文件

迁移基线为 [75fe4492](https://github.com/wyf027/leetcode-solu/tree/75fe449203e30a0652725b781a3e2e02653005f1)。原有题解与其他学习文件都保留了原始内容。按文件名、正文和解法修正了部分题号，资料尚未逐题判题。2022 年 7 月的旧目录说明按原文归档到 archive/2022-07.txt。Issue 事件记录也在 archive 中，旧工作流已移除。维护新资料时使用 [Issue 分类](https://github.com/wyf027/leetcode-solu/labels)，不再因编辑 Issue 产生额外提交。

| 原路径 | 新位置 |
| --- | --- |
| project/ 下的 LeetCode、NOI、蓝桥杯、最大异或演示及视频脚本 | [算法演示](https://github.com/wyf027/algorithm-visualization) |
| project/ 下的古籍与科幻图册 | [图册仓库](https://github.com/wyf027/illustrated-library) |
| 其他项目、前端工具、实验与旧工程配置 | [实验室](https://github.com/wyf027/personal-lab) |
| reports/ 与资讯解析脚本 | [研究报告](https://github.com/wyf027/daily-research) |
| Agent 快照、工具配置和工作记录 | [私有配置](https://github.com/wyf027/agent-config) |
| output/ 与 leetcode-videos/ | [独立 media 分支](https://github.com/wyf027/leetcode-solu/tree/media) |

已有项目的 project/ 相对路径保持不变。旧 PR 仍指向原仓库，合并前请在对应目标仓库重放差异，避免将已迁出的目录引回主分支。外部定时任务、部署和旧书签需要使用新路径。

## 存储与恢复

历史未重写。主分支的浅克隆可用 `git clone --depth 1 --single-branch https://github.com/wyf027/leetcode-solu.git`。完整克隆仍包含历史大文件。图册指针沿用原仓库的 LFS 存储，不能清理这些对象。私有配置仓的访问限制仅覆盖新仓，既有公开提交仍可访问。若曾提交有效凭证，请在对应服务吊销。

恢复单份文件可在迁移基线中查阅原路径。跨仓核对时比较 Git blob SHA 与文件模式。不要为恢复个别文件回退整个主分支。
