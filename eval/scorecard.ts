import type { CaseReport, CaseStatus } from "./types";

export function percentile(values: readonly number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length));
  return sorted[idx] ?? 0;
}

export function statusLabel(status: CaseStatus): string {
  return status === "pass" ? "PASS" : status === "infra" ? "INFRA" : "FAIL";
}

export function renderMarkdown(reports: readonly CaseReport[]): string {
  const total = reports.length;
  const passed = reports.filter((r) => r.status === "pass").length;
  const infra = reports.filter((r) => r.status === "infra").length;
  const times = reports.map((r) => r.elapsedMs);
  const lines: string[] = [
    "# belajar.ai AI Eval Scorecard",
    "",
    `- **Overall:** ${passed}/${total} (${total === 0 ? 0 : Math.round((passed / total) * 100)}%)`,
    `- **Infra failures:** ${infra}`,
    `- **Latency:** p50 = ${(percentile(times, 50) / 1000).toFixed(1)}s, p95 = ${(percentile(times, 95) / 1000).toFixed(1)}s`,
    "",
    "## By Capability",
    "",
    "| Capability | Passed | Infra | Rate | Median Time |",
    "|---|---:|---:|---:|---:|",
  ];
  for (const cap of ["ask", "learn", "practice"] as const) {
    const sub = reports.filter((r) => r.capability === cap);
    if (sub.length === 0) continue;
    const okN = sub.filter((r) => r.status === "pass").length;
    const infraN = sub.filter((r) => r.status === "infra").length;
    const p50 = (
      percentile(
        sub.map((r) => r.elapsedMs),
        50,
      ) / 1000
    ).toFixed(1);
    lines.push(
      `| ${cap} | ${okN}/${sub.length} | ${infraN} | ${Math.round((okN / sub.length) * 100)}% | ${p50}s |`,
    );
  }
  lines.push(
    "",
    "## Case Results",
    "",
    "| ID | Cap | Cat | Gr | Status | Time | Failed Checks / Reason |",
    "|---|---|---|---:|---|---:|---|",
  );
  for (const r of reports) {
    const failed = r.checks
      .filter((x) => !x.passed)
      .map((x) => `${x.name}: ${x.detail}`)
      .join("; ");
    lines.push(
      `| ${r.id} | ${r.capability} | ${r.category} | ${r.grade} | ${statusLabel(r.status)} | ${(r.elapsedMs / 1000).toFixed(1)}s | ${failed || r.reason || "-"} |`,
    );
  }
  return `${lines.join("\n")}\n`;
}
