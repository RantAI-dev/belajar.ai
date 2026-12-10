import { type ReactNode, useEffect, useRef, useState } from "react";
import { renderScale } from "./bookView";
import { openPdf } from "./pdf";

export type PdfThumbProps = {
  /** The whole book, as a PDF. */
  readonly src: string;
  /** The 1-based page to draw. */
  readonly page: number;
  /** The thumbnail's width, in CSS pixels. */
  readonly width: number;
  readonly alt: string;
  /** The sketch shown in its place: still loading (`true`), or the book could not be read. */
  readonly fallback: (loading: boolean) => ReactNode;
};

/**
 * One page of a PDF, drawn small. The book is fetched with the browser's cache, so the drawer
 * that opens it next reads the same copy; the document is closed once the page is drawn.
 */
export function PdfThumb({ src, page, width, alt, fallback }: PdfThumbProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [state, setState] = useState<"loading" | "drawn" | "failed">("loading");
  useEffect(() => {
    const abort = new AbortController();
    let close = () => {};
    setState("loading");
    const draw = async () => {
      const res = await fetch(src, { signal: abort.signal, credentials: "same-origin" });
      if (!res.ok) throw new Error("unreadable");
      const doc = await openPdf(await res.arrayBuffer());
      close = () => void doc.loadingTask.destroy();
      if (abort.signal.aborted) return;
      if (page < 1 || page > doc.numPages) throw new Error("no such page");
      const pdfPage = await doc.getPage(page);
      const el = canvas.current;
      if (abort.signal.aborted || el === null) return;
      const base = pdfPage.getViewport({ scale: 1 });
      const scale = renderScale(width, base.width, base.height / base.width, devicePixelRatio);
      const viewport = pdfPage.getViewport({ scale });
      el.width = Math.floor(viewport.width);
      el.height = Math.floor(viewport.height);
      await pdfPage.render({ canvas: el, viewport }).promise;
      if (!abort.signal.aborted) setState("drawn");
    };
    // A book that cannot be read keeps the sketch: the drawer says what went wrong.
    draw()
      .catch(() => {
        if (!abort.signal.aborted) setState("failed");
      })
      .finally(() => close());
    return () => {
      abort.abort();
      close();
    };
  }, [src, page, width]);
  return (
    <span className="relative block" style={{ width }}>
      {state !== "drawn" && fallback(state === "loading")}
      <canvas
        ref={canvas}
        role="img"
        aria-label={alt}
        hidden={state !== "drawn"}
        className="block w-full rounded-[10px] border-2 border-line bg-(--color-paper)"
      />
    </span>
  );
}
