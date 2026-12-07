// Makes the PDF of a book or a guide, on Windows and on a Mac: turns it into the document the suite's PDF writer reads (src/export/pdf-doc.ts), puts its pictures in a work folder,
// and has the shell write the PDF there (src/export/pdf-job.ts, src-tauri/src/pdf.rs). The writer lays out the pages itself, so the contents list gets its page numbers in one
// go. This returns the PDF's bytes; saving them where the author chose is the caller's.
import type { Guide } from "../project/guides.ts";
import type { Project } from "../project/model.ts";
import { bookPdfDoc, guidePdfDoc, type PdfDocWithPictures } from "./pdf-doc.ts";
import { withPdfWorkspace } from "./pdf-job.ts";
import type { FlatPicture } from "./pictures.ts";

export interface PdfResult {
  bytes: Uint8Array;
  /** Did the contents get page numbers? Always, with the PDF writer; kept so the caller's note about a contents without numbers still has a place. */
  numbered: boolean;
  /** How many pages the PDF has. */
  pages: number;
  /** Anything the author should know, such as a character the built-in fonts cannot show. */
  notes: string[];
}

async function write(made: PdfDocWithPictures, file: string): Promise<PdfResult> {
  return withPdfWorkspace(async (workspace) => {
    for (const [name, bytes] of Object.entries(made.pictures)) await workspace.write(name, bytes);
    const written = await workspace.writePdf(JSON.stringify(made.doc), file);
    return { bytes: await workspace.read(file), numbered: true, pages: written.pages, notes: written.notes };
  });
}

/** The book as a PDF: tagged for PDF/UA-1, with a bookmark for each heading, a running header, page numbers, and a contents list with page numbers. */
export function makeBookPdf(project: Project, flat: Map<string, FlatPicture>): Promise<PdfResult> {
  return write(bookPdfDoc(project, flat), "book.pdf");
}

/** One guide as a PDF: tagged for PDF/UA-1, with a bookmark for each heading, a running header and page numbers. */
export function makeGuidePdf(project: Project, guide: Guide, flat: Map<string, FlatPicture>): Promise<PdfResult> {
  return write(guidePdfDoc(project, guide, flat), "guide.pdf");
}
