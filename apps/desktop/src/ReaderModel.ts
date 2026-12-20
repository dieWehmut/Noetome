export type ReaderSource = { run: string; name: string; sha256: string };
export type ReaderProof = {
  id: string;
  role: "supports" | "qualifies";
  start: number;
  end: number;
  before: string;
  quote: string;
  after: string;
};
export type ReaderBlock = {
  id: string;
  name: string;
  kind: null | "duplicate" | "complement" | "condition" | "history";
  parallel: boolean;
  detail: string | null;
  conditions: string[];
  quantity: string | null;
  run: string;
  page: number;
  page_sha256: string;
  original: string;
  proofs: ReaderProof[];
};
export type ReaderGroup = { title: string; blocks: ReaderBlock[] };
export type ReaderTopic = { id: string; title: string; file: string; after: string[]; groups: ReaderGroup[] };
export type ReaderPage = {
  page: number;
  counts: {
    body: number;
    risks: { run: string; name: string; reason: string }[];
    failed: number;
    rejected: number;
    missing_receipts: number;
  };
};
export type ReaderDoc = {
  version: 1;
  job: string;
  revision: number;
  human_review: "pending";
  manifest: string;
  digest: string;
  parallel: number[];
  sources: ReaderSource[];
  topics: ReaderTopic[];
  pages: ReaderPage[];
};

export type ReaderExpected = {
  session: string; job: string; revision: number; digest: string; parallel: number[]; output: string;
};

const sha = /^[a-f0-9]{64}$/;
const atom = /^c-[a-f0-9]{24}$/;
const proof = /^e-[a-f0-9]{24}$/;
const count = (v: number) => Number.isSafeInteger(v) && v >= 0;
const text = (v: unknown) => typeof v === "string" && !!v.trim();
const pathKey = (s: string) => s.replaceAll("/", "\\").replace(/\\+$/, "");

function requireMatch(ok: unknown): asserts ok {
  if (!ok) throw new Error("阅读内容与已选草稿不符，请重新复验。");
}

// This is a display boundary. Only the backend opens files and authenticates
// the projection. The UI never guesses a location from Markdown or a title.
export function readDocument(value: unknown, expected: ReaderExpected): ReaderDoc {
  const { session, output, reader: d, check: c } = value as {
    session: string; output: string; reader: ReaderDoc;
    check: { mode: string; human_review: string; revision: number; isolated: number;
      concepts: number; total: number; covered: number; evidence: number };
  };
  requireMatch(text(session) && session === expected.session && text(output)
    && pathKey(output) === pathKey(expected.output) && d.version === 1
    && d.human_review === "pending" && c.human_review === "pending" && c.mode === "offline_unverified"
    && text(d.job) && d.job === expected.job && count(d.revision)
    && d.revision === c.revision && d.revision === expected.revision
    && sha.test(d.digest) && d.digest === expected.digest && sha.test(d.manifest)
    && Array.isArray(d.parallel) && d.parallel.length === expected.parallel.length
    && d.parallel.every((n, i) => count(n) && n > (d.parallel[i-1] ?? 0) && n === expected.parallel[i]));
  requireMatch(Array.isArray(d.sources) && d.sources.length && Array.isArray(d.pages) && d.pages.length
    && Array.isArray(d.topics) && d.topics.length);
  const runs = new Set<string>(), topics = new Set<string>(), blocks = new Set<string>();
  const remaining = new Map<number, number>();
  for (const s of d.sources) {
    requireMatch(text(s.name) && text(s.run) && !runs.has(s.run) && sha.test(s.sha256));
    runs.add(s.run);
  }

  let isolated = 0;
  for (const { page, counts } of d.pages) {
    requireMatch(count(page) && page > 0 && !remaining.has(page)
      && [counts.body, counts.failed, counts.rejected, counts.missing_receipts].every(count)
      && Array.isArray(counts.risks)
      && counts.risks.every(r => runs.has(r.run) && text(r.name) && text(r.reason)));
    remaining.set(page, counts.body);
    isolated += counts.risks.length;
  }
  let concepts = 0;
  const encoder = new TextEncoder();
  for (const t of d.topics) {
    requireMatch(text(t.title) && text(t.file) && atom.test(t.id) && !topics.has(t.id)
      && Array.isArray(t.after) && t.after.every(id => topics.has(id))
      && Array.isArray(t.groups) && t.groups.length);
    topics.add(t.id);
    concepts += t.groups.length;
    for (const g of t.groups) {
      requireMatch(text(g.title) && Array.isArray(g.blocks) && g.blocks.length);
      for (const [i, b] of g.blocks.entries()) {
        requireMatch(!blocks.has(b.id) && atom.test(b.id) && text(b.name) && text(b.original)
          && runs.has(b.run) && sha.test(b.page_sha256) && (remaining.get(b.page) ?? 0) > 0
          && (i === 0 ? b.kind === null : ["complement","condition","history","duplicate"].includes(b.kind ?? ""))
          && (b.kind === "duplicate" ? b.detail === null : text(b.detail))
          && typeof b.parallel === "boolean" && (!b.parallel || b.kind === "condition" || b.kind === "complement")
          && Array.isArray(b.conditions) && b.conditions.every(text) && (b.quantity === null || text(b.quantity))
          && Array.isArray(b.proofs) && b.proofs.some(e => e.role === "supports"));
        for (const e of b.proofs) {
          requireMatch(proof.test(e.id) && (e.role === "supports" || e.role === "qualifies")
            && typeof e.before === "string" && typeof e.after === "string" && text(e.quote)
            && count(e.start) && count(e.end) && e.end - e.start === encoder.encode(e.quote).length);
          // Both context windows contain at most 96 Unicode scalars. A
          // shorter prefix starts at absolute page offset zero.
          const left = Array.from(e.before).length, bytes = encoder.encode(e.before).length;
          requireMatch(left <= 96 && Array.from(e.after).length <= 96 && bytes <= e.start
            && (left === 96 || bytes === e.start));
        }
        blocks.add(b.id);
        remaining.set(b.page, remaining.get(b.page)! - 1);
      }
    }
    requireMatch(t.groups.some(g => g.blocks[0].id === t.id));
  }
  requireMatch([...remaining.values()].every(n => n === 0) && c.isolated === isolated
    && c.concepts === concepts && count(c.total) && count(c.covered) && c.covered > 0
    && c.covered <= c.total && c.covered <= blocks.size && count(c.evidence) && c.evidence > 0);
  return d;
}
