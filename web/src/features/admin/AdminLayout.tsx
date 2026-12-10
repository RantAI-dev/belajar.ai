import type { ReactNode } from "react";
import { AppLink, ArrowLeftIcon, cx, LogoMark } from "../../ui";

export type AdminTab = "pengguna" | "qa" | "audit" | "akses";

export type AdminLayoutProps = {
  readonly current: AdminTab;
  /** Only the tabs this account may open; Audit and Akses are for superadmins. */
  readonly tabs: readonly {
    readonly key: AdminTab;
    readonly label: string;
    readonly href: string;
  }[];
  readonly accountName: string;
  readonly roleLabel: string;
  readonly appHref: string;
  readonly children: ReactNode;
};

/** The admin pages' frame: its own bar, so nobody mistakes it for the learning app, and a way back. */
export function AdminLayout({
  current,
  tabs,
  accountName,
  roleLabel,
  appHref,
  children,
}: AdminLayoutProps) {
  return (
    <div className="flex min-h-screen flex-col bg-page text-ink">
      <a
        href="#isi-admin"
        className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-30 focus:rounded-chip focus:bg-surface focus:px-4 focus:py-3 focus:font-extrabold"
      >
        Langsung ke isi
      </a>
      <header className="border-b-2 border-line bg-surface print:hidden">
        <div className="mx-auto flex w-full max-w-[1240px] flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3 sm:px-7">
          <div className="flex items-center gap-2.5">
            <LogoMark size={36} />
            <span className="font-display text-[22px] font-semibold">Admin</span>
          </div>
          <nav
            aria-label="Halaman admin"
            className="order-3 flex w-full gap-1 sm:order-none sm:w-auto"
          >
            {tabs.map((t) => (
              <AppLink
                key={t.key}
                href={t.href}
                aria-current={t.key === current ? "page" : undefined}
                className={cx(
                  "inline-flex min-h-11 items-center rounded-chip px-4 text-[16px] font-extrabold",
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
        id="isi-admin"
        className="mx-auto flex w-full max-w-[1240px] flex-1 flex-col gap-5 px-4 pt-6 pb-14 sm:px-7"
      >
        {children}
      </main>
    </div>
  );
}
