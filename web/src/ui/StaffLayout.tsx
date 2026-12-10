import type { ReactNode } from "react";
import { cx } from "./cx";
import { ArrowLeftIcon } from "./icons";
import { LogoMark } from "./Logo";
import { AppLink } from "./link";

export type StaffLayoutProps<K extends string> = {
  /** The area's name in the bar: "Admin", "Guru". */
  readonly title: string;
  readonly current: K;
  /** Only the tabs this account may open. */
  readonly tabs: readonly {
    readonly key: K;
    readonly label: string;
    readonly href: string;
  }[];
  readonly accountName: string;
  readonly roleLabel: string;
  readonly appHref: string;
  readonly children: ReactNode;
};

/** A staff area's frame: its own bar, so nobody mistakes it for the learning app, and a way back. */
export function StaffLayout<K extends string>({
  title,
  current,
  tabs,
  accountName,
  roleLabel,
  appHref,
  children,
}: StaffLayoutProps<K>) {
  return (
    <div className="flex min-h-screen flex-col bg-page text-ink">
      <a
        href="#isi-staf"
        className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-30 focus:rounded-chip focus:bg-surface focus:px-4 focus:py-3 focus:font-extrabold"
      >
        Langsung ke isi
      </a>
      <header className="border-b-2 border-line bg-surface print:hidden">
        <div className="mx-auto flex w-full max-w-[1240px] flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3 sm:px-7">
          <div className="flex items-center gap-2.5">
            <LogoMark size={36} />
            <span className="font-display text-[22px] font-semibold">{title}</span>
          </div>
          <nav
            aria-label={`Halaman ${title.toLowerCase()}`}
            className="order-3 -mx-4 flex w-[calc(100%+2rem)] gap-1 overflow-x-auto px-4 [scrollbar-width:none] sm:order-none sm:mx-0 sm:w-auto sm:overflow-visible sm:px-0"
          >
            {tabs.map((t) => (
              <AppLink
                key={t.key}
                href={t.href}
                aria-current={t.key === current ? "page" : undefined}
                className={cx(
                  "inline-flex min-h-11 shrink-0 items-center rounded-chip px-3.5 text-[16px] font-extrabold whitespace-nowrap sm:px-4",
                  t.key === current
                    ? "bg-primary-soft text-primary-ink"
                    : "text-ink-muted hover:bg-surface-alt hover:text-ink",
                )}
              >
                {t.label}
              </AppLink>
            ))}
          </nav>
          <div className="ml-auto flex items-center gap-3">
            <span className="hidden text-right text-[14px] leading-tight font-bold text-ink-muted md:block">
              <span className="block text-[15px] text-ink">{accountName}</span>
              {roleLabel}
            </span>
            <AppLink
              href={appHref}
              className="inline-flex min-h-11 items-center gap-1.5 rounded-chip border-2 border-line-strong px-3.5 text-[15px] font-extrabold text-primary-ink hover:bg-primary-soft"
            >
              <ArrowLeftIcon size={18} />
              Kembali ke aplikasi
            </AppLink>
          </div>
        </div>
      </header>
      <main
        id="isi-staf"
        className="mx-auto flex w-full max-w-[1240px] flex-1 flex-col gap-5 px-4 pt-6 pb-14 sm:px-7"
      >
        {children}
      </main>
    </div>
  );
}
