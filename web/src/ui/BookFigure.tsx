import { useState } from "react";

export type BookFigureProps = {
  /** The picture: a diagram or photo cut from the book. */
  readonly src: string;
  /** What it shows, in the book's words when it has a caption. */
  readonly caption: string;
  /** Where it comes from, e.g. "IPA Kelas VII · hal. 145". */
  readonly from: string;
  /** Opens the book at the figure's page. Without it the picture is only shown. */
  readonly onOpen?: () => void;
};

/** A picture from the student's book, shown inside an answer with its caption and its page. */
export function BookFigure({ src, caption, from, onOpen }: BookFigureProps) {
  const [failed, setFailed] = useState(false);
  // A figure that cannot be fetched is left out: its passage is still cited in the text.
  if (failed) return null;
  const picture = (
    <img
      src={src}
      alt={caption === "" ? `Gambar dari ${from}` : caption}
      loading="lazy"
      onError={() => setFailed(true)}
      className="mx-auto block max-h-[320px] w-auto max-w-full rounded-[10px] bg-(--color-paper) object-contain"
    />
  );
  return (
    <figure className="m-0 flex flex-col gap-2 self-start rounded-[16px] border-2 border-line bg-page p-3 max-w-full sm:max-w-[460px]">
      {onOpen === undefined ? (
        picture
      ) : (
        <button
          type="button"
          onClick={onOpen}
          aria-label={`Buka halaman buku: ${from}`}
          className="pressable cursor-zoom-in rounded-[10px] border-0 bg-transparent p-0"
        >
          {picture}
        </button>
      )}
      <figcaption className="flex flex-col gap-0.5">
        {caption !== "" && <span className="text-[15px] font-bold leading-snug">{caption}</span>}
        <span className="text-[13px] font-semibold text-ink-muted">Dari {from}</span>
      </figcaption>
    </figure>
  );
}
