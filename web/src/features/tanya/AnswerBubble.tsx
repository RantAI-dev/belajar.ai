import { useMemo, useState } from "react";
import {
  BookFigure,
  BulbIcon,
  ChatBubble,
  CITE,
  CitationPill,
  cx,
  PagePreview,
  RichText,
  SourceChip,
  SourceDrawer,
} from "../../ui";
import { avatarFor } from "./avatar";
import {
  type CitationSegment,
  type CiteFocus,
  citationSegments,
  keepCitesWithWords,
  markedCite,
  pressCite,
} from "./citations";
import type { BookSource, TanyaMessage } from "./types";

type Answer = Extract<TanyaMessage, { kind: "answer" }>;

export function AnswerBubble({ answer }: { readonly answer: Answer }) {
  const [focus, setFocus] = useState<CiteFocus>({
    sourceId: answer.sources[0]?.id ?? null,
    citeId: null,
  });
  const streaming = answer.status === "streaming";
  const allSources = answer.allSources ?? answer.sources;
  const active = allSources.find((s) => s.id === focus.sourceId);
  const hasText = answer.parts.some((p) => p.text.length > 0);
  // The source whose book is open in the drawer, if any.
  const [reading, setReading] = useState<BookSource | null>(null);
  const segments = useMemo(
    () => citationSegments(answer.parts, allSources, streaming),
    [answer.parts, allSources, streaming],
  );
  const marked = markedCite(segments, focus);
  const runs = useMemo(() => keepCitesWithWords(segments), [segments]);
  // Segments are an ordered split of one answer; position plus content is a stable key.
  const render = (s: CitationSegment, key: string) => {
    if (s.kind === "cite")
      return (
        <CitationPill
          key={key}
          label={s.label}
          ariaLabel={s.ariaLabel}
          pressed={s.sourceId === focus.sourceId}
          onPress={() => {
            const source = allSources.find((x) => x.id === s.sourceId);
            // A pill with a book behind it opens the book; it stays pressed while the drawer is open.
            if (source?.fileUrl !== undefined) {
              setFocus({ sourceId: s.sourceId, citeId: s.id });
              setReading(source);
            } else {
              setFocus((f) => pressCite(segments, f, s));
            }
          }}
        />
      );
    const isMarked = marked !== null && s.sentenceOf.includes(marked);
    const style = isMarked ? { background: CITE.marker } : undefined;
    const className = cx(isMarked && "rounded-[4px] [box-decoration-break:clone]");
    return s.emphasis ? (
      <strong
        key={key}
        className={cx(isMarked ? "text-cite-marker-ink" : "text-primary-ink", className)}
        style={style}
      >
        <RichText text={s.text} streaming={streaming} />
      </strong>
    ) : (
      <span key={key} className={className} style={style}>
        <RichText text={s.text} streaming={streaming} />
      </span>
    );
  };
  // The pictures the answer cites, deduplicated by URL and capped at 2 so bubbles stay readable.
  const figures = (() => {
    const seen = new Set<string>();
    const out: Array<BookSource & { readonly figure: NonNullable<BookSource["figure"]> }> = [];
    for (const s of answer.sources) {
      if (s.figure === undefined || seen.has(s.figure.url)) continue;
      seen.add(s.figure.url);
      out.push({ ...s, figure: s.figure });
      if (out.length >= 2) break;
    }
    return out;
  })();
  const keyOf = (s: CitationSegment, i: number) => `${i}:${s.kind === "text" ? s.text : s.id}`;
  return (
    <ChatBubble from="mascot" avatar={avatarFor(answer)} streaming={streaming}>
      {hasText ? (
        <>
          <p className="m-0 text-[18px] font-semibold leading-[1.65]">
            {runs.map((r, i) =>
              r.kind === "nowrap" ? (
                <span
                  key={r.items.flatMap((s) => (s.kind === "cite" ? [s.id] : [])).join()}
                  className="whitespace-nowrap"
                >
                  {r.items.map((s, j) => render(s, keyOf(s, j)))}
                </span>
              ) : (
                render(r, keyOf(r, i))
              ),
            )}
          </p>
          {!streaming &&
            figures.map((s) => (
              <BookFigure
                key={s.id}
                src={s.figure.url}
                caption={s.figure.caption}
                from={`${s.book}${s.page === undefined ? "" : ` · hal. ${s.page}`}`}
                {...(s.fileUrl !== undefined ? { onOpen: () => setReading(s) } : {})}
              />
            ))}
          {!streaming && answer.example !== undefined && (
            <div className="flex items-center gap-3 rounded-[16px] bg-warm px-3.5 py-3">
              <BulbIcon className="shrink-0" />
              <span className="text-[16px] font-bold text-warm-ink">{answer.example}</span>
            </div>
          )}
          {!streaming && answer.sources.length > 0 && (
            <div className="flex flex-col gap-2">
              <span className="text-[14px] font-extrabold text-ink-muted">
                Aku ambil dari buku ini:
              </span>
              <div className="flex flex-wrap gap-2">
                {answer.sources.map((s) => (
                  <SourceChip
                    key={s.id}
                    label={s.label}
                    pressed={s.id === focus.sourceId}
                    onPressedChange={(on) => setFocus({ sourceId: on ? s.id : null, citeId: null })}
                  />
                ))}
              </div>
              {active !== undefined && (
                <PagePreview
                  title={active.title}
                  {...(active.fileUrl !== undefined ? { onOpen: () => setReading(active) } : {})}
                  {...(active.imageUrl !== undefined ? { imageUrl: active.imageUrl } : {})}
                  {...(active.fileUrl !== undefined && active.filePage !== undefined
                    ? { pdf: { src: active.fileUrl, page: active.filePage } }
                    : {})}
                />
              )}
            </div>
          )}
        </>
      ) : null}
      {reading?.fileUrl !== undefined && (
        <SourceDrawer
          title={reading.book}
          subtitle={[
            reading.section,
            reading.page === undefined ? undefined : `halaman ${reading.page}`,
          ]
            .filter((p) => p !== undefined)
            .join(" · ")}
          src={reading.fileUrl}
          {...(reading.filePage !== undefined ? { page: reading.filePage } : {})}
          {...(reading.bseUrl !== undefined ? { bseUrl: reading.bseUrl } : {})}
          onClose={() => setReading(null)}
        />
      )}
    </ChatBubble>
  );
}
