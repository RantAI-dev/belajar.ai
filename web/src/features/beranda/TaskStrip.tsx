import { AppLink, ArrowRightIcon, cx, SubjectIcon } from "../../ui";
import type { TaskItem } from "./tasks";

/** Practice a teacher assigned and the student has not finished; hidden when there is none. */
export function TaskStrip({ tasks }: { readonly tasks: readonly TaskItem[] }) {
  if (tasks.length === 0) return null;
  return (
    <section aria-labelledby="tugas-title" className="flex flex-col gap-3">
      <h2 id="tugas-title" className="m-0 font-display text-[22px] font-semibold">
        Tugas dari guru
      </h2>
      <ul className="m-0 flex list-none flex-col overflow-hidden rounded-card border-2 border-line bg-surface p-0">
        {tasks.map((t) => (
          <li key={t.id} className="border-b-2 border-line last:border-b-0">
            <AppLink
              href={t.href}
              className="flex items-center gap-4 px-4 py-3.5 text-ink hover:bg-surface-alt focus-visible:outline-3 focus-visible:outline-offset-[-3px] focus-visible:outline-primary sm:px-5"
            >
              <SubjectIcon subjectId={t.subjectId} size={30} framed />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="text-[17px] font-extrabold">{t.title}</span>
                <span className="text-[14px] font-bold text-ink-muted">
                  {t.detail}
                  {t.due !== null && (
                    <>
                      {" · "}
                      <span className={cx(t.overdue && "text-oops-ink")}>{t.due}</span>
                    </>
                  )}
                </span>
              </span>
              <span className="inline-flex shrink-0 items-center gap-1.5 text-[16px] font-extrabold text-primary-ink">
                {t.started ? "Lanjutkan" : "Kerjakan"}
                <ArrowRightIcon size={18} />
              </span>
            </AppLink>
          </li>
        ))}
      </ul>
    </section>
  );
}
