import { invoke } from "@tauri-apps/api/core";
import type { CompileRun } from "./compileTypes";

export type Paragraph = { heading: string; text: string };
export type Issue = { position?: number; content?: string | null; reason: string; page: number; source: string };
export type Book = {
  token: string;
  pin: string;
  title: string;
  project: string;
  run: CompileRun;
  saved: boolean;
  mode: "offline" | "assisted";
  can_attach: boolean;
  original: boolean;
  paragraphs: Paragraph[];
  issues: Issue[];
  pending: number;
};
export type Citation = {
  role: "supports" | "qualifies" | "refutes";
  phrase: string;
  note: string | null;
  caveat: string | null;
  evidence: {
    evidence_id: string;
    source_id: string;
    quote: string;
    page_number: number;
    source_sha256: string;
    page_sha256: string;
    start_byte: number;
    end_byte: number;
  };
};
export type Topic = { heading: string; start: number; lines: Paragraph[] };

export function contents(lines: Paragraph[]): Topic[] {
  const topics: Topic[] = [];
  lines.forEach((line, index) => {
    const last = topics.at(-1);
    if (last?.heading === line.heading) last.lines.push(line);
    else topics.push({ heading: line.heading, start: index, lines: [line] });
  });
  return topics;
}
export function matches(text: string, query: string): boolean {
  return text.toLowerCase().includes(query.trim().toLowerCase());
}
export function chapter<T>(request: Record<string, unknown>) {
  return invoke<T>("chapter_action", { request });
}
export function validateBook(book: Book): Book {
  if (
    !book?.token ||
    !/^[a-f0-9]{64}$/.test(book.pin) ||
    !book.run?.run_id ||
    !book.project ||
    !book.title ||
    !Array.isArray(book.issues) ||
    !Array.isArray(book.paragraphs) ||
    !book.paragraphs.length ||
    book.paragraphs.some((line) => !line.heading || !line.text)
  ) {
    throw Error("章节数据不完整，无法阅读。");
  }
  return book;
}
export function positionKey(pin: string) {
  return "noetome.chapter." + pin;
}
export function savedPosition(pin: string, length: number) {
  try {
    const value = Number(localStorage.getItem(positionKey(pin)));
    return Number.isSafeInteger(value) && value >= 0 && value < length ? value : 0;
  } catch {
    return 0;
  }
}
