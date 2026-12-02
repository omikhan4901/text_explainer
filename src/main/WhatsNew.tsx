import { Dialog } from "radix-ui";
import { Button } from "../components/ui/Button";
import { strings } from "../i18n";
import type { Entry } from "./whats-new";

const t = strings.whatsNew;

/** What changed, newest first. Shown once after an update that has news (`App.tsx`), and
 * again from the About page. */
export function WhatsNew({ entries, open, onClose }: { entries: readonly Entry[]; open: boolean; onClose: () => void }) {
  return (
    <Dialog.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-50 bg-overlay" />
        <Dialog.Content
          aria-describedby={undefined}
          className="fixed top-1/2 left-1/2 z-50 flex max-h-[min(560px,calc(100dvh-48px))] w-[calc(100vw-48px)] max-w-md -translate-x-1/2 -translate-y-1/2 flex-col rounded-xl bg-surface text-text shadow-[var(--shadow-card)] focus:outline-none"
        >
          <Dialog.Title className="px-6 pt-6 text-[15px] font-semibold">{t.title}</Dialog.Title>
          <div className="mt-4 min-h-0 flex-1 space-y-5 overflow-y-auto px-6">
            {entries.map((entry) => (
              <section key={entry.id}>
                <h3 className="text-[12px] text-muted">{t.date(entry.id)}</h3>
                <ul className="mt-2 space-y-2">
                  {entry.items.map((item) => (
                    <li key={item} className="flex gap-2.5 text-[13px] leading-relaxed">
                      <span className="mt-[0.6em] size-1 shrink-0 rounded-full bg-border-strong" aria-hidden />
                      {item}
                    </li>
                  ))}
                </ul>
              </section>
            ))}
          </div>
          <div className="flex justify-end px-6 pt-5 pb-6">
            <Dialog.Close asChild>
              <Button variant="primary" size="sm">
                {t.close}
              </Button>
            </Dialog.Close>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
