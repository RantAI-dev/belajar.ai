import type { CaseStatus } from "./types";

export type ExitCode = 0 | 1 | 2;

/**
 * 0 only when every case passed; 1 when any case failed, errored or was an outage;
 * 2 for bad arguments or configuration (including a selection that matched no case).
 */
export function runExitCode(statuses: readonly CaseStatus[], configError = false): ExitCode {
  if (configError) return 2;
  if (statuses.length === 0) return 2;
  return statuses.every((status) => status === "pass") ? 0 : 1;
}
