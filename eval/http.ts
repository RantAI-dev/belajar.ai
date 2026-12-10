import type { StreamFailure } from "./types";

export type FetchOptions = {
  readonly timeoutMs: number;
  /** Epoch millis: a whole-run deadline (smoke) shortens every request to fit it. */
  readonly deadline?: number;
};

export type PostResult =
  | { readonly ok: true; readonly response: Response }
  | { readonly ok: false; readonly failure: StreamFailure };

export function asRecord(value: unknown): Record<string, unknown> | undefined {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : undefined;
}

export function requestSignal(opts: FetchOptions): AbortSignal {
  const remaining =
    opts.deadline === undefined
      ? opts.timeoutMs
      : Math.min(opts.timeoutMs, opts.deadline - Date.now());
  return AbortSignal.timeout(Math.max(1, remaining));
}

export function failureFromError(error: unknown): StreamFailure {
  const name = error instanceof Error ? error.name : "";
  const message = error instanceof Error ? error.message : String(error);
  if (name === "TimeoutError" || name === "AbortError") {
    return { kind: "timeout", message: message.length > 0 ? message : "request timed out" };
  }
  return { kind: "network", message };
}

export function parseErrorBody(raw: string): { readonly message?: string; readonly code?: string } {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return {};
  }
  const body = asRecord(parsed);
  const error = asRecord(body?.error);
  const message = typeof error?.message === "string" ? error.message : undefined;
  const code = typeof error?.code === "string" ? error.code : undefined;
  return {
    ...(message === undefined ? {} : { message }),
    ...(code === undefined ? {} : { code }),
  };
}

function httpFailure(status: number, raw: string): StreamFailure {
  const parsed = parseErrorBody(raw);
  return {
    kind: "http",
    status,
    message: parsed.message ?? `HTTP ${status}`,
    ...(parsed.code === undefined ? {} : { code: parsed.code }),
  };
}

export async function postJson(
  url: string,
  bearer: string,
  body: unknown,
  opts: FetchOptions,
): Promise<PostResult> {
  try {
    const response = await fetch(url, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${bearer}`,
        "content-type": "application/json",
      },
      body: JSON.stringify(body),
      signal: requestSignal(opts),
    });
    if (!response.ok) {
      let raw = "";
      try {
        raw = await response.text();
      } catch {
        // The status is enough when the body is unreadable.
      }
      return { ok: false, failure: httpFailure(response.status, raw) };
    }
    return { ok: true, response };
  } catch (error) {
    return { ok: false, failure: failureFromError(error) };
  }
}

export async function probeImage(
  url: string,
  opts: FetchOptions,
): Promise<{ readonly ok: boolean; readonly detail: string }> {
  try {
    const response = await fetch(url, { signal: requestSignal(opts) });
    const contentType = response.headers.get("content-type") ?? "";
    const bytes = (await response.arrayBuffer()).byteLength;
    return {
      ok: response.ok && contentType.startsWith("image/") && bytes > 500,
      detail: `HTTP ${response.status} ${contentType} (${bytes} B)`,
    };
  } catch (error) {
    const failure = failureFromError(error);
    return { ok: false, detail: `${failure.kind}: ${failure.message}` };
  }
}
