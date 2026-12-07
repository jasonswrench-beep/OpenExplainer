// A book or a guide as the document the shared PDF writer reads (PDF-DOC-1, in openstage-core: specs/pdf/PDF-DOC-1.md; the writer is the crate
// openstage-pdf, reached through src-tauri/src/pdf.rs). It says what each part is, in reading order, the same parts as the Word export (docx.ts,
// guide-docx.ts): the cover, the contents (the writer puts in the page numbers), each topic's heading, its blocks, its See also, and the index.
// The writer lays out the pages and tags everything, so the PDF is the same on Windows and on a Mac. Nothing here needs a screen.
import { buildBookIndex } from "../project/book-index.ts";
import { entries, entryWords } from "../project/callouts.ts";
import { guideTasks, type Guide, type GuideStep } from "../project/guides.ts";
import { wordsSayNumber } from "../project/links.ts";
import { accentCheck, pageSizeById } from "../project/look.ts";
import { numbering, type Picture, type Project, type TreeNode } from "../project/model.ts";
import { calloutLabel, type Block } from "../project/page.ts";
import { exportLabel } from "../project/picture-check.ts";
import { plainText, type Run } from "../project/text.ts";
import type { HighlightKind } from "../project/highlight.ts";
import { forPaper, PRINT_TEXT_WIDTH, shownPart } from "../project/views.ts";
import { altTextFor, fillVariables } from "../render/html.ts";
import { calloutInView } from "../render/overlay.ts";
import { guideKey, type FlatPicture } from "./pictures.ts";

/** A run of PDF-DOC-1. */
export interface DocRun { text: string; bold?: boolean; italic?: boolean; code?: boolean; link?: string }

/** A block of PDF-DOC-1. */
export type DocBlock =
  | { kind: "title"; runs: DocRun[] }
  | { kind: "heading"; level: number; runs: DocRun[]; id?: string; new_page?: boolean }
  | { kind: "paragraph"; runs: DocRun[]; id?: string }
  | { kind: "list"; ordered: boolean; start?: number; items: DocBlock[][] }
  | { kind: "figure"; src: string; alt?: string; decorative?: boolean; width?: number; caption?: DocRun[] }
  | { kind: "table"; header_rows?: number; rows: DocRun[][][]; caption?: DocRun[] }
  | { kind: "callout"; label: string; blocks: DocBlock[] }
  | { kind: "code"; text: string }
  | { kind: "contents"; title: string; entries: { target: string; words: string; level: number }[] }
  | { kind: "page-break" };

/** A whole PDF-DOC-1 document. */
export interface PdfDoc {
  format: "PDF-DOC-1";
  title: string;
  lang: string;
  author?: string;
  creator?: string;
  page: { width: number; height: number; margin: number };
  header?: string;
  footer?: string;
  page_numbers: boolean;
  bare_first_page: boolean;
  accent?: string;
  blocks: DocBlock[];
}

/** A document and the pictures it names, by file name, to be put beside it. */
export interface PdfDocWithPictures { doc: PdfDoc; pictures: Record<string, Uint8Array> }

/** Points per pixel: pictures are measured at 96 pixels to the inch, as in the Word file. */
const POINTS = 0.75;
/** A close-up under a guide's picture is 55 percent of the text width, as in the preview and the Word file. */
const CLOSE_UP_PIXELS = Math.round(PRINT_TEXT_WIDTH * 0.55);
const INDEX_ID = "@index";

interface Ctx {
  project: Project;
  flat: Map<string, FlatPicture>;
  pictures: Record<string, Uint8Array>;
  /** The number of each topic (4.2), for links between topics. A guide has none, so linked words there are plain words. */
  numbers?: Map<string, string>;
  place: HighlightKind;
}

/** A project's text with its marks, as runs: control names are bold and tagged as code; a link to a topic goes to its heading. */
function runs(ctx: Ctx, text: Run[]): DocRun[] {
  const v = ctx.project.variables;
  return text.flatMap((r): DocRun[] => {
    const words = fillVariables(r.text, v);
    if (r.mark === "bold") return [{ text: words, bold: true }];
    if (r.mark === "italic") return [{ text: words, italic: true }];
    if (r.mark === "control") return [{ text: words, bold: true, code: true }];
    if (r.mark === "link" && r.topic && ctx.numbers?.has(r.topic)) {
      const number = ctx.numbers.get(r.topic)!;
      return [{ text: words, link: `#${r.topic}` }, ...(wordsSayNumber(words, number) ? [] : [{ text: ` (${number})` }])];
    }
    return [{ text: words }];
  });
}

const plain = (text: string): DocRun[] => [{ text }];

/** Puts a flat picture beside the document and gives the figure for it, no wider than `maxPixels`. */
function figure(ctx: Ctx, made: FlatPicture, alt: string, maxPixels: number, caption?: DocRun[]): DocBlock {
  const src = made.path.split("/").pop()!;
  ctx.pictures[src] = made.bytes;
  const width = Math.round(Math.min(made.width, maxPixels) * POINTS * 100) / 100;
  return { kind: "figure", src, alt, width, ...(caption && caption.length ? { caption } : {}) };
}

/** The callout entries of a picture that are in the part shown, one line each, as a caption. */
function captionRuns(ctx: Ctx, picture: Picture): DocRun[] {
  const shown = shownPart(picture, ctx.project.zoom, ctx.place);
  const lines = entries(picture)
    .map((entry, i) => ({ entry, i }))
    .filter(({ i }) => calloutInView(picture, i, shown))
    .map(({ entry }) => fillVariables(entryWords(entry), ctx.project.variables));
  return lines.length ? [{ text: lines.join("\n") }] : [];
}

function pictureBlocks(ctx: Ctx, original: Picture): DocBlock[] {
  // On paper a picture may be zoomed in on its click (the flat picture was made that way), so its callouts are the ones in that part.
  const picture = forPaper(original, ctx.project.zoom, ctx.project.paper);
  const made = ctx.flat.get(picture.id);
  if (!made) return [{ kind: "paragraph", runs: [{ text: `(The picture "${exportLabel(picture)}" could not be included.)`, italic: true }] }];
  return [figure(ctx, made, altTextFor(picture), PRINT_TEXT_WIDTH, captionRuns(ctx, picture))];
}

function blockDoc(ctx: Ctx, node: TreeNode, block: Block, level: number): DocBlock[] {
  const v = ctx.project.variables;
  switch (block.type) {
    case "snippet": return []; // an output sees snippets already written out (expandOutput)
    case "paragraph": return [{ kind: "paragraph", runs: runs(ctx, block.text) }];
    case "heading": return block.text.trim() ? [{ kind: "heading", level: Math.min(6, level + 1), runs: plain(fillVariables(block.text, v)) }] : [];
    case "picture": {
      const picture = node.pictures.find((p) => p.id === block.pictureId);
      return picture ? pictureBlocks(ctx, picture) : [];
    }
    case "callout": return [{ kind: "callout", label: calloutLabel(block.kind), blocks: [{ kind: "paragraph", runs: runs(ctx, block.text) }] }];
    case "procedure":
      return [{
        kind: "list",
        ordered: true,
        items: block.steps.map((step) => {
          const picture = step.pictureId ? node.pictures.find((p) => p.id === step.pictureId) : undefined;
          const item: DocBlock[] = [{ kind: "paragraph", runs: runs(ctx, step.text) }];
          if (picture) item.push(...pictureBlocks(ctx, picture));
          if (step.result && step.result.length) item.push({ kind: "paragraph", runs: [{ text: "Result: ", bold: true }, ...runs(ctx, step.result)] });
          return item;
        }),
      }];
  }
}

function topicDoc(ctx: Ctx, node: TreeNode, depth: number): DocBlock[] {
  const v = ctx.project.variables;
  const level = depth + 1;
  const number = ctx.numbers?.get(node.id) ?? "";
  const out: DocBlock[] = [{ kind: "heading", level: Math.min(6, level), runs: plain(`${number ? `${number} ` : ""}${fillVariables(node.title, v)}`), id: node.id, new_page: level === 1 }];
  if (depth === 0 && node.children.length > 0) {
    // A chapter named Appendix is an appendix, as in the print layout and the e-book.
    const appendix = /^appendix\b/i.test(fillVariables(node.title, v).trim());
    out.push({ kind: "paragraph", runs: [{ text: `In This ${appendix ? "Appendix" : "Chapter"}`, bold: true }] });
    out.push({ kind: "list", ordered: false, items: node.children.map((c) => [{ kind: "paragraph", runs: plain(fillVariables(c.title, v)) }]) });
  }
  for (const block of node.page?.blocks ?? []) out.push(...blockDoc(ctx, node, block, level));
  // See also: each topic as a bullet with a link to its heading.
  const titles = new Map<string, string>();
  const collect = (nodes: TreeNode[]) => nodes.forEach((n) => { titles.set(n.id, n.title); collect(n.children); });
  collect(ctx.project.tree);
  const seeAlso = (node.seeAlso ?? []).filter((id) => titles.has(id) && ctx.numbers?.has(id));
  if (seeAlso.length) {
    out.push({ kind: "paragraph", runs: [{ text: "See also", bold: true }] });
    out.push({ kind: "list", ordered: false, items: seeAlso.map((id) => [{ kind: "paragraph", runs: runs(ctx, [{ text: titles.get(id)!, mark: "link", topic: id }]) }]) });
  }
  for (const child of node.children) out.push(...topicDoc(ctx, child, depth + 1));
  return out;
}

function contentsEntries(ctx: Ctx, nodes: TreeNode[], depth: number): { target: string; words: string; level: number }[] {
  return nodes.flatMap((n) => [
    { target: n.id, words: `${ctx.numbers?.get(n.id) ?? ""} ${fillVariables(n.title, ctx.project.variables)}`.trim(), level: Math.min(3, depth + 1) },
    ...contentsEntries(ctx, n.children, depth + 1),
  ]);
}

/** The page, its header, the accent and the language, for a book or a guide. */
function frame(project: Project, title: string, header: string, bareFirstPage: boolean): Omit<PdfDoc, "blocks"> {
  const size = pageSizeById(project.look.pageSize);
  // The accent colours headings only when it is readable on white; otherwise headings stay near-black (the look's check says so already).
  const accent = project.look.accent && accentCheck(project.look.accent)?.ok ? project.look.accent : undefined;
  return {
    format: "PDF-DOC-1",
    title,
    lang: project.language || "en",
    creator: "OpenStage Capture",
    page: { width: size.wordWidth / 20, height: size.wordHeight / 20, margin: 72 },
    header,
    ...(project.look.footer ? { footer: fillVariables(project.look.footer, project.variables) } : {}),
    page_numbers: true,
    bare_first_page: bareFirstPage,
    ...(accent ? { accent } : {}),
  };
}

/** The whole book as a PDF-DOC-1 document: the cover, the contents, the chapters and the index. */
export function bookPdfDoc(project: Project, flat: Map<string, FlatPicture>): PdfDocWithPictures {
  const numbers = numbering(project.tree);
  const ctx: Ctx = { project, flat, pictures: {}, numbers, place: "book" };
  const v = project.variables;
  const title = fillVariables(project.name, v);
  const blocks: DocBlock[] = [];
  if (project.look.cover) {
    const logo = flat.get("@logo");
    if (logo && project.look.logo) blocks.push(figure(ctx, logo, project.look.logo.alt, 384));
    blocks.push({ kind: "title", runs: plain(title) });
    for (const d of ["PRODUCT", "VERSION", "COMPANY"].map((k) => project.variables[k]?.trim()).filter(Boolean)) blocks.push({ kind: "paragraph", runs: plain(d!) });
  }
  const bookIndex = buildBookIndex(project, numbers);
  if (project.tree.length > 0) {
    if (blocks.length) blocks.push({ kind: "page-break" });
    const list = contentsEntries(ctx, project.tree, 0);
    if (bookIndex.terms > 0) list.push({ target: INDEX_ID, words: "Index", level: 1 });
    blocks.push({ kind: "contents", title: "Contents", entries: list });
  }
  for (const chapter of project.tree) blocks.push(...topicDoc(ctx, chapter, 0));
  if (bookIndex.terms > 0) {
    blocks.push({ kind: "heading", level: 1, runs: plain("Index"), id: INDEX_ID, new_page: true });
    for (const group of bookIndex.groups) {
      blocks.push({ kind: "heading", level: 2, runs: plain(group.heading) });
      for (const entry of group.entries) {
        const places: DocRun[] = entry.topics.flatMap((t, i) => [...(i ? [{ text: ", " }] : []), { text: t.number, link: `#${t.id}` }]);
        blocks.push({ kind: "paragraph", runs: [{ text: `${fillVariables(entry.text, v)}, ` }, ...places] });
      }
    }
  }
  const header = project.look.header ? fillVariables(project.look.header, v) : title;
  return { doc: { ...frame(project, title, header, project.look.cover), blocks }, pictures: ctx.pictures };
}

function stepDoc(ctx: Ctx, item: GuideStep): DocBlock[] {
  const v = ctx.project.variables;
  const { step, picture } = item;
  const out: DocBlock[] = [{ kind: "heading", level: 2, runs: plain(`Step ${item.number}`) }];
  const text: DocBlock = { kind: "paragraph", runs: runs(ctx, step.text) };
  const result: DocBlock[] = step.result && step.result.length ? [{ kind: "paragraph", runs: [{ text: "Result: ", bold: true }, ...runs(ctx, step.result)] }] : [];
  if (picture) {
    const whole = ctx.flat.get(guideKey(step.id));
    if (!whole) out.push({ kind: "paragraph", runs: [{ text: `(The picture "${exportLabel(picture)}" could not be included.)`, italic: true }] });
    else {
      const alt = altTextFor(picture, fillVariables(plainText(step.text), v));
      out.push(figure(ctx, whole, alt, PRINT_TEXT_WIDTH, captionRuns(ctx, picture)));
      const close = ctx.flat.get(guideKey(step.id, true));
      if (close) out.push(figure(ctx, close, `Close-up of the clicked spot. ${alt}`, CLOSE_UP_PIXELS));
    }
  }
  // The Word file can put the pictures beside the words (the left layout); the PDF puts them above, in the same order.
  return [...out, text, ...result];
}

/** One guide as a PDF-DOC-1 document: its name, then each task (a new page for each after the first) with its steps. */
export function guidePdfDoc(project: Project, guide: Guide, flat: Map<string, FlatPicture>): PdfDocWithPictures {
  const ctx: Ctx = { project, flat, pictures: {}, place: "guide" };
  const v = project.variables;
  const title = fillVariables(guide.name, v);
  const tasks = guideTasks(project, guide);
  const blocks: DocBlock[] = [{ kind: "title", runs: plain(title) }];
  if (tasks.length === 0) blocks.push({ kind: "paragraph", runs: [{ text: "This guide has no tasks yet.", italic: true }] });
  tasks.forEach((task, index) => {
    blocks.push({ kind: "heading", level: 1, runs: plain(fillVariables(task.node.title, v)), new_page: index > 0 });
    for (const item of task.items) {
      if (item.type === "step") blocks.push(...stepDoc(ctx, item));
      else blocks.push({ kind: "callout", label: calloutLabel(item.kind), blocks: [{ kind: "paragraph", runs: runs(ctx, item.text) }] });
    }
    if (task.items.length === 0) blocks.push({ kind: "paragraph", runs: [{ text: "(This topic has no numbered steps, so nothing of it is in the guide.)", italic: true }] });
  });
  return { doc: { ...frame(project, title, title, false), blocks }, pictures: ctx.pictures };
}
