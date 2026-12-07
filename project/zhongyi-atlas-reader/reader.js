"use strict";

const catalogue = window.ATLAS_CATALOGUE;
const root = document.querySelector("#app");
const homeLink = document.querySelector("#home-link");
const topbar = document.querySelector(".topbar");
const number = new Intl.NumberFormat("zh-CN");
const desktop = window.matchMedia("(min-width: 1040px)");
const pendingImages = new Map();
const intersectingImages = new Set();
const imageObserver = "IntersectionObserver" in window
  ? new IntersectionObserver(entries => {
    for (const {target, isIntersecting, intersectionRect} of entries) {
      if (pendingImages.has(target) && isIntersecting && intersectionRect.width > 0 && intersectionRect.height > 0) {
        intersectingImages.add(target);
      } else {
        intersectingImages.delete(target);
      }
    }
    scheduleOutline();
  })
  : null;
let lastSelection = "";
let refreshOutline = () => {};
let outlineFrame = 0;

function node(tag, className, value) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (value !== undefined) element.textContent = value;
  return element;
}

function link(label, href, className) {
  const anchor = node("a", className, label);
  anchor.href = href;
  return anchor;
}

function routeFor(book, chapter, part) {
  const chapterRoute = "#" + book.slug + "/" + chapter.id;
  return part === undefined ? chapterRoute : chapterRoute + "/" + String(part + 1);
}

function selectedLink(anchor) {
  anchor.classList.add("selected");
  anchor.setAttribute("aria-current", "page");
}

function focusHeading(heading, key) {
  heading.tabIndex = -1;
  if (lastSelection && lastSelection !== key) heading.focus({preventScroll: true});
  lastSelection = key;
}

function isPlainClick(event) {
  return event.button === 0 && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey;
}

function loadPendingImage(surface, priority = "auto") {
  const load = pendingImages.get(surface);
  if (!load || !surface.isConnected) return;
  pendingImages.delete(surface);
  intersectingImages.delete(surface);
  imageObserver?.unobserve(surface);
  load(priority);
}

function loadViewportImages(preferred, candidates = pendingImages.keys(), priority = "high") {
  const top = Math.max(0, topbar.getBoundingClientRect().bottom);
  const visible = [];
  for (const surface of candidates) {
    const box = surface.getBoundingClientRect();
    if (box.width > 0 && box.height > 0 && box.bottom > top && box.top < window.innerHeight &&
        box.right > 0 && box.left < window.innerWidth) {
      visible.push(surface);
    }
  }
  if (visible.includes(preferred)) loadPendingImage(preferred, priority);
  for (const surface of visible) {
    if (surface !== preferred) loadPendingImage(surface, priority);
  }
}

function resetPendingImages() {
  imageObserver?.disconnect();
  pendingImages.clear();
  intersectingImages.clear();
}

function deferredImage(surface, image, source, {retryLabel, eager = false} = {}) {
  const placeholder = node("div", "image-placeholder");
  placeholder.setAttribute("aria-hidden", "true");
  const retry = retryLabel && node("button", "image-retry", "重试加载");
  surface.dataset.imageState = "pending";
  image.decoding = "async";
  surface.append(placeholder, image);

  function load(priority) {
    if (retry) retry.hidden = true;
    surface.dataset.imageState = "loading";
    image.removeAttribute("src");
    image.fetchPriority = priority;
    image.src = source;
  }
  image.addEventListener("load", () => {
    surface.dataset.imageState = "ready";
    scheduleOutline();
  });
  image.addEventListener("error", () => {
    surface.dataset.imageState = "error";
    if (retry) retry.hidden = false;
  });
  if (retry) {
    retry.type = "button";
    retry.hidden = true;
    retry.setAttribute("aria-label", retryLabel);
    retry.addEventListener("click", () => load("high"));
    surface.append(retry);
  }

  if (eager) {
    load("high");
  } else {
    pendingImages.set(surface, load);
    imageObserver?.observe(surface);
  }
}

function home() {
  document.title = "逐句图册";
  document.body.classList.remove("reading");
  root.classList.remove("reader-frame");
  refreshOutline = () => {};
  homeLink.hidden = true;
  const heading = node("h1", "home-title", "全部图册");
  const shelf = node("section", "shelf");
  shelf.setAttribute("aria-label", "图册列表");
  for (const book of catalogue) {
    const card = link("", routeFor(book, book.chapters[0]), "book-card " + book.slug);
    const picture = node("div", "cover image-media");
    const image = node("img");
    image.alt = "";
    deferredImage(picture, image, book.cover);
    const content = node("div", "card-content");
    const label = node("p", "edition", book.subtitle);
    const title = node("h2", "card-title", book.title);
    const counts = node("p", "counts", book.chapters.length + " 个章节入口 · " + book.volumes + " 册 · " + number.format(book.pages) + " 张插画");
    const open = node("span", "card-open", "按章阅读");
    content.append(label, title, counts, open);
    card.append(picture, content);
    shelf.append(card);
  }
  root.replaceChildren(heading, shelf);
  focusHeading(heading, "home");
}

function illustration(book, [id, description, url]) {
  const figure = node("figure", "image-figure");
  const surface = node("div", "image-surface image-media");
  const image = node("img", "atlas-image");
  image.alt = description || book.title + "插画 " + id;
  deferredImage(surface, image, url, {retryLabel: "重试加载插画 " + id});
  const caption = node("figcaption", "image-caption");
  const captionText = node("p", "caption-text", description);
  const captionId = node("span", "caption-id", id);
  const open = link("打开原图", url, "button secondary original-link");
  open.target = "_blank";
  open.rel = "noopener noreferrer";
  open.setAttribute("aria-label", "打开原图 " + id);
  caption.append(captionText, captionId, open);
  figure.append(surface, caption);
  return figure;
}

function installOriginalDialog() {
  const dialog = node("dialog", "original-dialog");
  if (typeof dialog.showModal !== "function") return;
  const panel = node("div", "original-panel");
  const header = node("div", "original-header");
  const title = node("h2", "original-title");
  title.id = "original-title";
  const close = node("button", "button secondary", "关闭");
  close.type = "button";
  close.autofocus = true;
  const surface = node("div", "original-surface image-media");
  dialog.setAttribute("aria-labelledby", title.id);
  header.append(title, close);
  panel.append(header, surface);
  dialog.append(panel);
  document.body.append(dialog);

  close.addEventListener("click", () => dialog.close());
  dialog.addEventListener("click", event => {
    if (event.target === dialog) dialog.close();
  });
  dialog.addEventListener("close", () => surface.replaceChildren());
  root.addEventListener("click", event => {
    const original = event.target.closest(".original-link");
    if (!original || !isPlainClick(event)) return;
    event.preventDefault();
    const figure = original.closest(".image-figure");
    const preview = node("img", "original-image");
    title.textContent = "原图 · " + figure.querySelector(".caption-id").textContent;
    preview.alt = figure.querySelector(".atlas-image").alt;
    surface.replaceChildren();
    deferredImage(surface, preview, original.href, {retryLabel: "重试加载原图", eager: true});
    dialog.showModal();
  });
}

function pageOutline(chapterRoute, heading, sections) {
  const details = node("details", "page-outline");
  details.open = desktop.matches;
  const summary = node("summary", "directory-label", "本页目录");
  const nav = node("nav", "outline-nav");
  nav.setAttribute("aria-label", "本页目录");
  const list = node("div", "outline-list");
  const title = link(heading.textContent, chapterRoute, "outline-link outline-title");
  const items = [{target: heading, item: title}];
  nav.append(title, list);

  let expandedGroup;
  let readingGroup;
  let readingItem;
  let activeLink;

  function expand(group) {
    if (expandedGroup === group) return;
    if (expandedGroup) {
      expandedGroup.toggle.setAttribute("aria-expanded", "false");
      expandedGroup.captions.hidden = true;
    }
    if (group) {
      group.toggle.setAttribute("aria-expanded", "true");
      group.captions.hidden = false;
    }
    expandedGroup = group;
  }

  function highlight(entry, followScroll) {
    if (!entry) return;
    const current = entry.group && entry.group !== expandedGroup ? entry.group.item : entry.item;
    if (activeLink === current) return;
    if (activeLink) activeLink.removeAttribute("aria-current");
    current.setAttribute("aria-current", "location");
    activeLink = current;
    if (followScroll && current !== title && details.open && desktop.matches) {
      const viewport = list.getBoundingClientRect();
      const row = current.getBoundingClientRect();
      if (row.top < viewport.top) list.scrollTop -= viewport.top - row.top;
      if (row.bottom > viewport.bottom) list.scrollTop += row.bottom - viewport.bottom;
    }
  }

  const showVolumes = sections.length > 1;
  for (const section of sections) {
    let group;
    let container = list;
    if (showVolumes) {
      const row = node("div", "outline-volume-row");
      const item = link(section.label, section.route, "outline-link outline-volume-link");
      const toggle = node("button", "outline-toggle");
      toggle.type = "button";
      toggle.setAttribute("aria-label", section.label + "图注");
      toggle.setAttribute("aria-expanded", "false");
      const captions = node("div", "outline-captions");
      captions.id = "outline-" + section.target.id;
      captions.hidden = true;
      toggle.setAttribute("aria-controls", captions.id);
      group = {item, toggle, captions};
      toggle.addEventListener("click", () => {
        expand(expandedGroup === group ? undefined : group);
        highlight(readingItem, false);
      });
      row.append(item, toggle);
      list.append(row, captions);
      items.push({target: section.target, item, group});
      container = captions;
    }
    for (const entry of section.images) {
      const item = link(entry.label, entry.route, "outline-link outline-caption");
      container.append(item);
      items.push({target: entry.target, item, group});
    }
  }

  details.append(summary, nav);
  nav.addEventListener("click", event => {
    const item = event.target.closest(".outline-link");
    if (!item || !isPlainClick(event)) return;
    event.preventDefault();
    if (!desktop.matches) details.open = false;
    if (window.location.hash !== item.hash) window.history.pushState(null, "", item.hash);
    render();
  });

  refreshOutline = () => {
    const marker = topbar.getBoundingClientRect().bottom + 56;
    // Image and volume anchors are in reading order, including large chapters.
    let start = 0;
    let end = items.length;
    while (start + 1 < end) {
      const middle = Math.floor((start + end) / 2);
      if (items[middle].target.getBoundingClientRect().top <= marker) start = middle;
      else end = middle;
    }
    readingItem = items[start];
    if (readingItem.group !== readingGroup) {
      readingGroup = readingItem.group;
      expand(readingGroup);
    }
    highlight(readingItem, true);
  };
  return details;
}

function reader(book, chapter) {
  document.title = book.title + " | 逐句图册";
  document.body.classList.add("reading");
  root.classList.add("reader-frame");
  homeLink.hidden = false;
  const layout = node("div", "reader " + book.slug);
  const directory = node("details", "directory");
  directory.open = window.matchMedia("(min-width: 840px)").matches;
  const summary = node("summary", "directory-label", "全书目录");
  const list = node("nav", "chapter-list");
  list.setAttribute("aria-label", book.title + "章节目录");
  for (const entry of book.chapters) {
    const item = link("", routeFor(book, entry), "chapter-link");
    item.append(node("span", "chapter-text", entry.title), node("span", "chapter-pages", number.format(entry.pages) + " 张"));
    if (entry === chapter) selectedLink(item);
    list.append(item);
  }
  directory.append(summary,list);
  const currentChapter = list.querySelector("[aria-current]");

  const main = node("article","reading-panel");
  const bookLabel = node("p","reader-book",book.title);
  const heading = node("h1","reader-title",chapter.title);
  const chapterRoute = routeFor(book, chapter);
  heading.id = chapterRoute.slice(1);
  const context = node("p","reading-meta",number.format(chapter.pages) + " 张插画 · " + chapter.sections.length + " 册");
  const gallery = node("div", "chapter-gallery");
  const sections = [];
  const multipleVolumes = chapter.sections.length > 1;
  for (const [index, part] of chapter.sections.entries()) {
    const title = "第 " + part.volume + " 册";
    const route = routeFor(book, chapter, index);
    const volume = node("section", "volume-group");
    volume.id = route.slice(1);
    if (multipleVolumes) volume.append(node("h2", "volume-title", title));
    const outlineSection = {target: volume, route, label: title, images: []};
    for (const entry of part.images) {
      const figure = illustration(book, entry);
      const figureRoute = route + "/" + entry[0];
      figure.id = figureRoute.slice(1);
      outlineSection.images.push({target: figure, route: figureRoute, label: entry[1] || entry[0]});
      volume.append(figure);
    }
    sections.push(outlineSection);
    gallery.append(volume);
  }
  main.append(bookLabel, heading, context, gallery);
  const outline = pageOutline(chapterRoute, heading, sections);
  layout.append(directory, outline, main);
  root.replaceChildren(layout);
  if (directory.open) {
    const row = currentChapter.getBoundingClientRect();
    const viewport = list.getBoundingClientRect();
    list.scrollTop = Math.max(0, row.bottom - viewport.bottom);
  }
  focusHeading(heading,book.slug + "/" + chapter.id);
}

function render() {
  const [slug, id, index, imageId] = window.location.hash.slice(1).split("/");
  const book = catalogue.find(book => book.slug === slug);
  if (!book) {
    if (lastSelection !== "home") {
      resetPendingImages();
      home();
    }
    window.scrollTo(0, 0);
    loadViewportImages();
    return;
  }
  const chapter = book.chapters.find(chapter => chapter.id === id) || book.chapters[0];
  if (lastSelection !== book.slug + "/" + chapter.id) {
    resetPendingImages();
    reader(book, chapter);
  }
  const partId = book.slug + "/" + chapter.id + "/" + index;
  const image = imageId && document.getElementById(partId + "/" + imageId);
  const target = image || document.getElementById(partId);
  if (target) target.scrollIntoView();
  else window.scrollTo(0, 0);
  loadViewportImages(target?.querySelector(".image-surface"));
  refreshOutline();
}

function scheduleOutline() {
  if (outlineFrame) return;
  outlineFrame = window.requestAnimationFrame(() => {
    outlineFrame = 0;
    const candidates = imageObserver ? intersectingImages : pendingImages.keys();
    loadViewportImages(undefined, candidates, "auto");
    refreshOutline();
  });
}

window.addEventListener("hashchange",render);
window.addEventListener("scroll", scheduleOutline, {passive: true});
window.addEventListener("resize", scheduleOutline);
desktop.addEventListener("change", () => {
  const outline = root.querySelector(".page-outline");
  if (outline) outline.open = desktop.matches;
  scheduleOutline();
});
installOriginalDialog();
render();
