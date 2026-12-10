/**
 * The eight subjects. Ids and colours are shared with the server.
 * `color` is for fills, icons and large white text only; `ink` is for any text drawn in the
 * subject's hue (>= 4.5:1 on white, on the page and on `tint`). `tint`, `edge` and `shadow` are the
 * light shades the cards are built from.
 * The hex values are the light theme's palette (theme.css mirrors them, theme.test.ts checks it);
 * components paint with `subjectPaint`, whose CSS variables also switch for the dark theme.
 */
export type SubjectId = "ipa" | "mtk" | "bing" | "bind" | "ips" | "inf" | "pp" | "pai";

export type Subject = {
  // A plain string, so lists of ids compare with ids that arrive from the server.
  readonly id: string;
  readonly name: string;
  readonly shortName: string;
  readonly color: string;
  readonly ink: string;
  readonly tint: string;
  readonly edge: string;
  readonly shadow: string;
};

export const SUBJECTS: readonly Subject[] = [
  {
    id: "ipa",
    name: "IPA",
    shortName: "IPA",
    color: "#388ca1",
    ink: "#1f5f6e",
    tint: "#e6f5f7",
    edge: "#bfe3e9",
    shadow: "#9fd3dd",
  },
  {
    id: "mtk",
    name: "Matematika",
    shortName: "Matematika",
    color: "#517fbb",
    ink: "#2f5487",
    tint: "#eaf1fb",
    edge: "#c8d9f1",
    shadow: "#a9c4ea",
  },
  {
    id: "bing",
    name: "Bahasa Inggris",
    shortName: "B. Inggris",
    color: "#574399",
    ink: "#3d2c75",
    tint: "#f0edf9",
    edge: "#d6cdf0",
    shadow: "#c2b5ea",
  },
  {
    id: "bind",
    name: "Bahasa Indonesia",
    shortName: "B. Indonesia",
    color: "#bb5153",
    ink: "#8a3335",
    tint: "#fbeeee",
    edge: "#f0caca",
    shadow: "#e8b2b2",
  },
  {
    id: "ips",
    name: "IPS",
    shortName: "IPS",
    color: "#bb7851",
    ink: "#7f4b2c",
    tint: "#fbf1ea",
    edge: "#efd2be",
    shadow: "#e6bd9f",
  },
  {
    id: "inf",
    name: "Informatika",
    shortName: "Informatika",
    color: "#32836a",
    ink: "#1f5c49",
    tint: "#e8f5f0",
    edge: "#bfe2d4",
    shadow: "#9fd2bf",
  },
  {
    id: "pp",
    name: "Pendidikan Pancasila",
    shortName: "Pancasila",
    color: "#0069a8",
    ink: "#00598a",
    tint: "#e6f2fb",
    edge: "#c4e0f6",
    shadow: "#a2cbee",
  },
  {
    id: "pai",
    name: "Pendidikan Agama Islam",
    shortName: "Agama Islam",
    color: "#2f7d5b",
    ink: "#1e5a40",
    tint: "#e7f4ed",
    edge: "#bde0cd",
    shadow: "#9fd0b6",
  },
];

export type SubjectPaint = {
  readonly color: string;
  readonly ink: string;
  readonly tint: string;
  readonly edge: string;
  readonly shadow: string;
  /** A fill that carries small white text (a label pill). */
  readonly solid: string;
};

/** The subject's shades as theme tokens (`var(--color-subject-<id>-…)`), for inline styles. */
export const subjectPaint = (subject: Pick<Subject, "id">): SubjectPaint => {
  const t = `--color-subject-${paletteIdFor(subject.id)}`;
  return {
    color: `var(${t})`,
    ink: `var(${t}-ink)`,
    tint: `var(${t}-tint)`,
    edge: `var(${t}-edge)`,
    shadow: `var(${t}-shadow)`,
    solid: `var(${t}-solid)`,
  };
};

/** The primary blue in the same shape, for "all subjects" and unknown ids. */
export const PRIMARY_PAINT: SubjectPaint = {
  color: "var(--color-primary)",
  ink: "var(--color-primary-ink)",
  tint: "var(--color-primary-soft)",
  edge: "var(--color-line-sky)",
  shadow: "var(--color-line-sky)",
  solid: "var(--color-primary)",
};

/** The paint for an id: known or dynamic subjects get a deterministic subject shade. */
export const paintFor = (id: string | undefined): SubjectPaint => {
  if (id === undefined || id === "") return PRIMARY_PAINT;
  return subjectPaint({ id });
};

export const subjectById = (id: string): Subject | undefined => SUBJECTS.find((s) => s.id === id);

const KNOWN: ReadonlySet<string> = new Set<SubjectId>([
  "ipa",
  "mtk",
  "bing",
  "bind",
  "ips",
  "inf",
  "pp",
  "pai",
]);

export const isSubjectId = (id: string): id is SubjectId => KNOWN.has(id);

const PALETTE_IDS: readonly SubjectId[] = ["ipa", "mtk", "bing", "bind", "ips", "inf", "pp", "pai"];

/** Maps any subject id (including dynamic SD/SMA/SMK slugs) deterministically onto one of the 8 theme palettes. */
export const paletteIdFor = (id: string): SubjectId => {
  if (isSubjectId(id)) return id;
  let hash = 0;
  for (let i = 0; i < id.length; i++) {
    hash = (hash * 31 + id.charCodeAt(i)) >>> 0;
  }
  return PALETTE_IDS[hash % PALETTE_IDS.length] ?? "ipa";
};

const ACRONYMS = new Set(["ipa", "ips", "ipas", "pai", "ppkn", "pjok", "pkk", "tik"]);

/** Human-readable display name for a curated or dynamic subject id. */
export const subjectDisplayName = (id: string): string => {
  const curated = subjectById(id);
  if (curated !== undefined) return curated.name;
  return id
    .split("-")
    .filter((p) => p !== "")
    .map((p) => (ACRONYMS.has(p) ? p.toUpperCase() : `${(p[0] ?? "").toUpperCase()}${p.slice(1)}`))
    .join(" ");
};

const shortLabel = (name: string): string => {
  const trimmed = name.trim();
  if (trimmed.toLowerCase().startsWith("bahasa ")) return `B. ${trimmed.slice(7)}`;
  if (trimmed.toLowerCase().startsWith("pendidikan ")) return trimmed.slice(11);
  return trimmed;
};

/** Returns the curated Subject when known, or a deterministic themed Subject for SD/SMA/SMK subjects. */
export const subjectOrDynamic = (id: string, name?: string): Subject => {
  const curated = subjectById(id);
  if (curated !== undefined) return curated;
  const palette = subjectById(paletteIdFor(id)) ?? SUBJECTS[0];
  const label = name !== undefined && name.trim() !== "" ? name.trim() : subjectDisplayName(id);
  return {
    id,
    name: label,
    shortName: shortLabel(label),
    color: palette?.color ?? "#388ca1",
    ink: palette?.ink ?? "#1f5f6e",
    tint: palette?.tint ?? "#e6f5f7",
    edge: palette?.edge ?? "#bfe3e9",
    shadow: palette?.shadow ?? "#9fd3dd",
  };
};
