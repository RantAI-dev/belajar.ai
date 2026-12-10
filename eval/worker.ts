#!/usr/bin/env bun
// The eval worker: claims runs queued from the admin pages, executes them with `run.ts` (serially,
// one at a time) and reports the result to the server. Run it as a long-lived service:
//
//   BELAJAR_EVAL_WORKER_TOKEN=... bun eval/worker.ts --server http://127.0.0.1:8080 \
//     --env-file ~/.config/belajar-pilot/pilot-upstream.env [--commit-file ~/belajar-pilot-run/COMMIT]
//
// The token comes only from the environment, so it never shows in a process list.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { defaultRunDir } from "./run-store";
import {
  type ClaimedRun,
  commitFrom,
  type FinishBody,
  finishBody,
  parseClaim,
  runnerArgs,
} from "./worker-core";

const POLL_MS = 5000;
const REPORT_ATTEMPTS = 5;

type Options = {
  readonly server: string;
  readonly envFile: string;
  readonly token: string;
  /** A file holding the deployed commit, read before each run; for a copy that is no checkout. */
  readonly commitFile?: string;
};

function parseOptions(argv: readonly string[]): Options | string {
  let server: string | undefined;
  let envFile: string | undefined;
  let commitFile: string | undefined;
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i];
    const value = argv[i + 1];
    if (flag === "--server" && value !== undefined) {
      server = value.replace(/\/+$/, "");
      i += 1;
    } else if (flag === "--env-file" && value !== undefined) {
      envFile = value;
      i += 1;
    } else if (flag === "--commit-file" && value !== undefined) {
      commitFile = value;
      i += 1;
    } else {
      return `unknown or incomplete argument: ${flag ?? ""}`;
    }
  }
  const token = process.env.BELAJAR_EVAL_WORKER_TOKEN ?? "";
  if (server === undefined) return "--server <url of belajar-server> is required";
  if (envFile === undefined) return "--env-file <engine env file> is required";
  if (token.length === 0) return "BELAJAR_EVAL_WORKER_TOKEN is not set";
  return { server, envFile, token, ...(commitFile === undefined ? {} : { commitFile }) };
}

function headers(opts: Options): Record<string, string> {
  return { authorization: `Bearer ${opts.token}`, "content-type": "application/json" };
}

async function claim(opts: Options): Promise<ClaimedRun | undefined> {
  const res = await fetch(`${opts.server}/v1/eval/worker/claim`, {
    method: "POST",
    headers: headers(opts),
  });
  if (res.status === 204) return undefined;
  if (!res.ok) throw new Error(`claim answered ${res.status}`);
  const run = parseClaim(await res.json());
  if (run === undefined) throw new Error("claim answered a body this worker does not understand");
  return run;
}

function readText(path: string): string | undefined {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return undefined;
  }
}

function readJson(path: string): unknown {
  try {
    return JSON.parse(readFileSync(path, "utf8"));
  } catch {
    return undefined;
  }
}

async function execute(opts: Options, run: ClaimedRun): Promise<FinishBody> {
  const outDir = defaultRunDir(join(import.meta.dir, "runs"), `${run.kind}-ui`, new Date());
  const commit = opts.commitFile === undefined ? "" : commitFrom(readText(opts.commitFile) ?? "");
  // The token stays out of the runner's environment: it only needs the engine's env file.
  const { BELAJAR_EVAL_WORKER_TOKEN: _token, ...env } = process.env;
  let exitCode: number | null;
  try {
    // The bun running this worker, not a `bun` on PATH: a service manager's PATH may lack it.
    const proc = Bun.spawn(
      [process.execPath, join(import.meta.dir, "run.ts"), ...runnerArgs(run.kind, opts.envFile, outDir)],
      { stdout: "inherit", stderr: "inherit", env: { ...env, EVAL_GIT_COMMIT: commit } },
    );
    exitCode = await proc.exited;
  } catch (error) {
    console.error(`[worker] runner did not start: ${String(error)}`);
    return finishBody(undefined, undefined, null, "runner_spawn_failed");
  }
  return finishBody(readJson(join(outDir, "manifest.json")), readJson(join(outDir, "report.json")), exitCode);
}

async function report(opts: Options, run: ClaimedRun, body: FinishBody): Promise<void> {
  for (let attempt = 1; attempt <= REPORT_ATTEMPTS; attempt += 1) {
    try {
      const res = await fetch(`${opts.server}/v1/eval/worker/runs/${run.id}`, {
        method: "PUT",
        headers: headers(opts),
        body: JSON.stringify(body),
      });
      // 409: the server already gave up on this run; nothing left to deliver.
      if (res.ok || res.status === 409) {
        console.log(`[worker] run ${run.id} reported (${res.status})`);
        return;
      }
      console.error(`[worker] report answered ${res.status} (attempt ${attempt})`);
      if (res.status >= 400 && res.status < 500) return;
    } catch (error) {
      console.error(`[worker] report failed (attempt ${attempt}): ${String(error)}`);
    }
    await Bun.sleep(POLL_MS * attempt);
  }
}

async function main(): Promise<number> {
  const opts = parseOptions(process.argv.slice(2));
  if (typeof opts === "string") {
    console.error(opts);
    return 2;
  }
  console.log(`[worker] polling ${opts.server} every ${POLL_MS / 1000}s`);
  for (;;) {
    let run: ClaimedRun | undefined;
    try {
      run = await claim(opts);
    } catch (error) {
      console.error(`[worker] ${String(error)}`);
    }
    if (run === undefined) {
      await Bun.sleep(POLL_MS);
      continue;
    }
    console.log(`[worker] running ${run.kind} run ${run.id}`);
    await report(opts, run, await execute(opts, run));
  }
}

if (import.meta.main) {
  process.exit(await main());
}
