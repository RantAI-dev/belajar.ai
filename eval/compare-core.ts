import type { CaseStatus, RunEvent } from "./types";

export type StatusCounts = {
  readonly total: number;
  readonly pass: number;
  readonly fail: number;
  readonly infra: number;
};

export type Flip = {
  readonly id: string;
  readonly from: CaseStatus;
  readonly to: CaseStatus;
};

export type RunDiff = {
  readonly countsA: StatusCounts;
  readonly countsB: StatusCounts;
  readonly flips: readonly Flip[];
  readonly onlyA: readonly string[];
  readonly onlyB: readonly string[];
  /** A case that passed in A and no longer passes in B. */
  readonly regressions: readonly Flip[];
};

/** Last event per id wins, so a rerun inside one events file behaves like the newest outcome. */
function statusIndex(events: readonly RunEvent[]): Map<string, CaseStatus> {
  const index = new Map<string, CaseStatus>();
  for (const event of events) index.set(event.id, event.status);
  return index;
}

function countOf(index: Map<string, CaseStatus>): StatusCounts {
  let pass = 0;
  let fail = 0;
  let infra = 0;
  for (const status of index.values()) {
    if (status === "pass") pass += 1;
    else if (status === "fail") fail += 1;
    else infra += 1;
  }
  return { total: index.size, pass, fail, infra };
}

export function diffRuns(a: readonly RunEvent[], b: readonly RunEvent[]): RunDiff {
  const mapA = statusIndex(a);
  const mapB = statusIndex(b);
  const ids = [...new Set([...mapA.keys(), ...mapB.keys()])].sort();

  const flips: Flip[] = [];
  const onlyA: string[] = [];
  const onlyB: string[] = [];
  for (const id of ids) {
    const from = mapA.get(id);
    const to = mapB.get(id);
    if (from !== undefined && to !== undefined) {
      if (from !== to) flips.push({ id, from, to });
    } else if (from !== undefined) {
      onlyA.push(id);
    } else {
      onlyB.push(id);
    }
  }

  return {
    countsA: countOf(mapA),
    countsB: countOf(mapB),
    flips,
    onlyA,
    onlyB,
    regressions: flips.filter(
      (flip) => flip.from === "pass" && (flip.to === "fail" || flip.to === "infra"),
    ),
  };
}

export function compareExitCode(diff: RunDiff): 0 | 1 {
  return diff.regressions.length === 0 ? 0 : 1;
}

function countsRow(label: string, a: StatusCounts, b: StatusCounts): string {
  return `| ${label} | ${a.total} | ${b.total} |`;
}

export function renderDiff(diff: RunDiff, labelA: string, labelB: string): string {
  const lines: string[] = [
    "# Eval run compare",
    "",
    `- **A:** \`${labelA}\``,
    `- **B:** \`${labelB}\``,
    `- **Regressions (pass -> fail/infra):** ${diff.regressions.length}`,
    "",
    "| Metric | A | B |",
    "|---|---:|---:|",
    countsRow("Cases", diff.countsA, diff.countsB),
    `| Pass | ${diff.countsA.pass} | ${diff.countsB.pass} |`,
    `| Fail | ${diff.countsA.fail} | ${diff.countsB.fail} |`,
    `| Infra | ${diff.countsA.infra} | ${diff.countsB.infra} |`,
    `| Only in run | ${diff.onlyA.length} | ${diff.onlyB.length} |`,
    "",
    "## Flips",
    "",
  ];
  if (diff.flips.length === 0) {
    lines.push("No status changes between the two runs.");
  } else {
    lines.push("| Case | A | B |", "|---|---|---|");
    for (const flip of diff.flips) {
      lines.push(`| ${flip.id} | ${flip.from} | ${flip.to} |`);
    }
  }
  if (diff.onlyA.length > 0) {
    lines.push("", "## Only in A", "", ...diff.onlyA.map((id) => `- ${id}`));
  }
  if (diff.onlyB.length > 0) {
    lines.push("", "## Only in B", "", ...diff.onlyB.map((id) => `- ${id}`));
  }
  return `${lines.join("\n")}\n`;
}
