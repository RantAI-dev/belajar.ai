#!/usr/bin/env bun
import { compareExitCode, diffRuns, renderDiff } from "./compare-core";
import { readRunEvents } from "./run-store";

const USAGE = "usage: bun eval/compare.ts <runDirA> <runDirB>";

function main(argv: readonly string[]): number {
  if (argv.length !== 2) {
    console.error(USAGE);
    return 2;
  }
  const a = argv[0];
  const b = argv[1];
  if (a === undefined || b === undefined) {
    console.error(USAGE);
    return 2;
  }
  let eventsA;
  let eventsB;
  try {
    eventsA = readRunEvents(a);
    eventsB = readRunEvents(b);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error(`compare: could not read events.jsonl: ${message}`);
    return 2;
  }
  const diff = diffRuns(eventsA, eventsB);
  console.log(renderDiff(diff, a, b));
  return compareExitCode(diff);
}

if (import.meta.main) {
  process.exit(main(process.argv.slice(2)));
}
