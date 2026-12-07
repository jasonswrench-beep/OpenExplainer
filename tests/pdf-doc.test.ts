// The book and a guide as the document the shared PDF writer reads (src/export/pdf-doc.ts). The writer itself (openstage-pdf) is tested in openstage-core; this checks
// that every part of the book reaches it, in order, with what a screen reader needs (headings, alt text, links), and nothing a reader should not see.
// With OE_PDF_SAMPLE set to a folder, it also leaves the two documents and their pictures there, so the real writer can be run on them and the PDF checked.
import test from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { deflateSync } from "node:zlib";
import { addNode, addPicture, createProject, ensurePage, type Picture, type Project } from "../src/project/model.ts";
import { addBlock, makeBlock, type Step } from "../src/project/page.ts";
import { addComment } from "../src/project/comments.ts";
import { newGuide } from "../src/project/guides.ts";
import { guideKey, type FlatPicture } from "../src/export/pictures.ts";
import { bookPdfDoc, guidePdfDoc, type DocBlock, type PdfDocWithPictures } from "../src/export/pdf-doc.ts";

/** A real PNG, one colour, so the sample PDFs carry pictures the writer can read. */
function png(width: number, height: number): Uint8Array {
  const crcTable = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
  const crc = (bytes: Uint8Array) => { let c = 0xffffffff; for (const b of bytes) c = crcTable[(c ^ b) & 0xff] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
  const chunk = (type: string, data: Uint8Array) => {
    const out = new Uint8Array(12 + data.length);
    const view = new DataView(out.buffer);
    view.setUint32(0, data.length);
    out.set(new TextEncoder().encode(type), 4);
    out.set(data, 8);
    view.setUint32(8 + data.length, crc(out.subarray(4, 8 + data.length)));
    return out;
  };
  const header = new Uint8Array(13);
  new DataView(header.buffer).setUint32(0, width);
  new DataView(header.buffer).setUint32(4, height);
  header.set([8, 2, 0, 0, 0], 8);
  const rows = new Uint8Array((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) rows.set([200, 220, 240], y * (width * 3 + 1) + 1 + x * 3);
  const parts = [new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", header), chunk("IDAT", deflateSync(rows)), chunk("IEND", new Uint8Array())];
  const all = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { all.set(p, at); at += p.length; }
  return all;
}

const size = { width: 1920, height: 1080 };
const picture = (id: string, extra: Partial<Picture> = {}): Picture => ({ id, file: `images/${id}.png`, ...size, altText: "", source: { kind: "click", capturedAt: "t", originalName: `${id}.png` }, click: { x: 960, y: 540, button: "left" }, ...extra });
const step = (id: string, words: string, pictureId?: string, result?: string): Step => ({ id, text: [{ text: words }], ...(pictureId ? { pictureId } : {}), ...(result ? { result: [{ text: result }] } : {}) });
const flatPicture = (path: string): FlatPicture => ({ path, bytes: png(64, 36), width: 960, height: 540 });

function setup() {
  const project: Project = createProject("Using Acme Draw");
  project.variables = { PRODUCT: "Acme Draw", VERSION: "2.0", COMPANY: "" };
  project.look.accent = "#1F4E79";
  const chapter = addNode(project.tree, null, "Saving");
  const one = addNode(project.tree, chapter.id, "Save a file");
  const two = addNode(project.tree, chapter.id, "Print");
  one.seeAlso = [two.id, "gone"];
  addPicture(project.tree, one.id, picture("a", { altText: "The File menu is open.", callouts: [{ id: "c1", name: "Save", description: "Saves your work.", target: { x: 100, y: 100, width: 200, height: 80 }, marker: { x: 80, y: 80 } }] }));
  addPicture(project.tree, one.id, picture("missing"));
  const page = ensurePage(one);
  const para = makeBlock("paragraph"); (para as { text: unknown }).text = [{ text: "In " }, { text: "{{PRODUCT}}", mark: "bold" }, { text: " press " }, { text: "Save", mark: "control" }, { text: ", then see " }, { text: "printing", mark: "link", topic: two.id }, { text: "." }];
  const pic = makeBlock("picture", { pictureId: "a" });
  const proc = makeBlock("procedure"); (proc as { steps: Step[] }).steps = [step("s1", "Open the menu.", "a", "The menu opens."), step("s2", "A picture that is missing.", "missing"), step("s3", "Done.")];
  const note = makeBlock("callout", { kind: "caution" }); (note as { text: unknown }).text = [{ text: "Save often." }];
  [para, pic, proc, note].forEach((b) => addBlock(page, b));
  addComment(page, para.id, "SECRET comment words", "2026-10-21T10:00:00.000Z");
  const p2 = makeBlock("procedure"); (p2 as { steps: Step[] }).steps = [step("t1", "Press Print.", "a")];
  addBlock(ensurePage(two), p2);
  const flat = new Map<string, FlatPicture>([["a", flatPicture("images/a.png")]]);
  const guide = newGuide("Saving, the short way", [one.id, two.id]);
  const guideFlat = new Map<string, FlatPicture>([
    [guideKey("s1"), flatPicture("images/step-1.png")],
    [guideKey("s1", true), flatPicture("images/step-1-close-up.png")],
    [guideKey("t1"), flatPicture("images/step-4.png")],
  ]);
  return { project, chapter, one, two, flat, guide, guideFlat };
}

/** Every block, nested ones included, in reading order. */
function all(blocks: DocBlock[]): DocBlock[] {
  return blocks.flatMap((b) => [b, ...(b.kind === "callout" ? all(b.blocks) : b.kind === "list" ? b.items.flatMap(all) : [])]);
}
const words = (b: DocBlock) => ("runs" in b ? b.runs.map((r) => r.text).join("") : "");

function leaveSample(name: string, made: PdfDocWithPictures) {
  const folder = process.env.OE_PDF_SAMPLE;
  if (!folder) return;
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, `${name}.json`), JSON.stringify(made.doc, null, 1));
  for (const [file, bytes] of Object.entries(made.pictures)) writeFileSync(join(folder, file), bytes);
}

test("the book: cover, contents, numbered headings, then the index", () => {
  const { project, chapter, one, two, flat } = setup();
  const made = bookPdfDoc(project, flat);
  leaveSample("book", made);
  const { doc } = made;
  assert.equal(doc.format, "PDF-DOC-1");
  assert.equal(doc.title, "Using Acme Draw");
  assert.equal(doc.lang, "en");
  assert.deepEqual(doc.page, { width: 612, height: 792, margin: 72 }, "letter paper, in points");
  assert.equal(doc.bare_first_page, true, "the cover has no header or page number");
  assert.equal(doc.accent, "#1F4E79", "a readable accent colours the headings");
  assert.equal(doc.header, "Using Acme Draw");
  const kinds = doc.blocks.map((b) => b.kind);
  assert.equal(kinds[0], "title");
  assert.ok(kinds.indexOf("contents") > 0);
  const contents = doc.blocks.find((b) => b.kind === "contents");
  assert.ok(contents && contents.kind === "contents");
  assert.deepEqual(contents.entries.map((e) => [e.target, e.words, e.level]), [[chapter.id, "1 Saving", 1], [one.id, "1.1 Save a file", 2], [two.id, "1.2 Print", 2]]);
  const headings = doc.blocks.filter((b) => b.kind === "heading");
  assert.deepEqual(headings.slice(0, 3).map((h) => [words(h), h.kind === "heading" && h.level, h.kind === "heading" && h.id, h.kind === "heading" && !!h.new_page]),
    [["1 Saving", 1, chapter.id, true], ["1.1 Save a file", 2, one.id, false], ["1.2 Print", 2, two.id, false]]);
});

test("the book: marks, links to topics, pictures with alt text and callouts, steps, See also", () => {
  const { project, two, flat } = setup();
  const { doc, pictures } = bookPdfDoc(project, flat);
  const blocks = all(doc.blocks);
  const para = blocks.find((b) => b.kind === "paragraph" && words(b).startsWith("In Acme Draw"));
  assert.ok(para && para.kind === "paragraph", "variables are filled in");
  assert.deepEqual(para.runs.find((r) => r.text === "Acme Draw"), { text: "Acme Draw", bold: true });
  assert.deepEqual(para.runs.find((r) => r.text === "Save"), { text: "Save", bold: true, code: true }, "a control name is bold and tagged as code");
  assert.deepEqual(para.runs.find((r) => r.text === "printing"), { text: "printing", link: `#${two.id}` }, "a link goes to the topic's heading");
  assert.ok(para.runs.some((r) => r.text === " (1.2)"), "the topic's number follows the linked words");
  const figures = blocks.filter((b) => b.kind === "figure");
  assert.ok(figures.length >= 2);
  for (const f of figures) assert.ok(f.kind === "figure" && (f.alt ?? "").length > 0, "every picture says what it shows");
  const first = figures[0];
  assert.ok(first.kind === "figure");
  assert.equal(first.src, "a.png", "pictures are named by file name only");
  assert.equal(first.width, 468, "no wider than the text: 624 pixels, 6.5 inches");
  assert.equal(first.caption?.[0].text, "A. Save: Saves your work.", "a picture's callouts are its caption");
  assert.deepEqual(Object.keys(pictures), ["a.png"]);
  const steps = blocks.find((b) => b.kind === "list" && b.ordered);
  assert.ok(steps && steps.kind === "list");
  assert.equal(steps.items.length, 3);
  assert.ok(all(steps.items[0]).some((b) => words(b) === "Result: The menu opens."));
  assert.ok(all(steps.items[1]).some((b) => words(b).includes("could not be included")), "a missing picture is said, not left out silently");
  assert.ok(blocks.some((b) => b.kind === "callout" && b.label === "Caution"));
  const seeAlso = doc.blocks.findIndex((b) => words(b) === "See also");
  assert.ok(seeAlso > 0);
  const list = doc.blocks[seeAlso + 1];
  assert.ok(list.kind === "list" && list.items.length === 1, "a topic that is gone is left out");
  assert.ok(!JSON.stringify(doc).includes("SECRET"), "comments are never in the PDF");
});

test("the book: A4 paper, no cover, an accent that is too pale", () => {
  const { project, flat } = setup();
  project.look.pageSize = "a4";
  project.look.cover = false;
  project.look.accent = "#FFFF66";
  project.look.header = "{{PRODUCT}} help";
  project.look.footer = "{{PRODUCT}} {{VERSION}}";
  const { doc } = bookPdfDoc(project, flat);
  assert.deepEqual(doc.page, { width: 595.3, height: 841.9, margin: 72 });
  assert.equal(doc.bare_first_page, false);
  assert.equal(doc.accent, undefined, "an accent that is hard to read on white is not used for text");
  assert.equal(doc.header, "Acme Draw help");
  assert.equal(doc.footer, "Acme Draw 2.0", "the footer words, with variables filled in, at the foot of each page");
  assert.equal(doc.blocks[0].kind, "contents", "no cover, so the contents comes first");
});

test("a guide: its name, a task per page, numbered steps with pictures and close-ups", () => {
  const { project, guide, guideFlat } = setup();
  const made = guidePdfDoc(project, guide, guideFlat);
  leaveSample("guide", made);
  const { doc, pictures } = made;
  assert.equal(doc.title, "Saving, the short way");
  assert.equal(doc.bare_first_page, false);
  assert.equal(doc.blocks[0].kind, "title");
  const tasks = doc.blocks.filter((b) => b.kind === "heading" && b.level === 1);
  assert.deepEqual(tasks.map((t) => [words(t), t.kind === "heading" && !!t.new_page]), [["Save a file", false], ["Print", true]]);
  const steps = doc.blocks.filter((b) => b.kind === "heading" && b.level === 2).map(words);
  assert.deepEqual(steps.slice(0, 2), ["Step 1", "Step 2"]);
  const figures = doc.blocks.filter((b) => b.kind === "figure");
  assert.ok(figures.some((f) => f.kind === "figure" && (f.alt ?? "").startsWith("Close-up of the clicked spot.")));
  assert.deepEqual(Object.keys(pictures).sort(), ["step-1-close-up.png", "step-1.png"], "a step whose picture is in another topic has none");
  assert.ok(doc.blocks.some((b) => b.kind === "callout"));
});
