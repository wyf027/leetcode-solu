# 中医逐句图册阅读器

在一个页面中按章浏览《推拿手法学》和《伤寒论》。左侧是全书目录，中间连续展示插画，右侧可以按分册展开图注并跳转。图片从固定的 GitHub 提交加载，进入视口时才发起请求，原图可在页内弹窗打开。

[在线阅读](https://zhongyi-atlas-20261204.w027.workers.dev/)

## 本地预览和构建

用浏览器打开此目录的 `index.html` 即可预览。需要联网加载 GitHub 上的插画。

在此目录运行 `python3 build.py`，生成可直接部署的 `dist/index.html`。产物内嵌界面代码、目录、字体和空白占位图。

`catalogue.js` 记录章节、图注和 6,458 张插画的链接。章节、分册和图片链接可通过页面的 URL 片段直接访问。

Geist Mono 字体按 [SIL Open Font License 1.1](assets/geist-mono.OFL.txt) 分发。
