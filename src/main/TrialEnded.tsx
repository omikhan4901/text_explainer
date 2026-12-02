import { useState } from "react";
import { Button } from "../components/ui/Button";
import { strings } from "../i18n";
import { api } from "../lib/ipc";
import { Mark } from "./App";
import { useData } from "./data";

const t = strings.store;

/** The Store version after its free week, until it's bought: the one way forward. */
export function TrialEnded() {
  const { refresh } = useData();
  const [checking, setChecking] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const check = async () => {
    setChecking(true);
    setStatus(null);
    try {
      const license = await api.checkLicense();
      if (license.kind === "trial_ended") setStatus(t.notYet);
      else await refresh();
    } catch (e) {
      setStatus(String(e));
    } finally {
      setChecking(false);
    }
  };
  return (
    <main className="flex min-h-dvh items-center justify-center bg-bg px-10">
      <div className="max-w-[44ch] text-center">
        <div className="flex justify-center">
          <Mark size={40} />
        </div>
        <h1 className="mt-6 text-[22px] font-semibold tracking-[-0.02em]">{t.endedTitle}</h1>
        <p className="mt-2 text-[13px] leading-relaxed text-muted">{t.endedBody}</p>
        <div className="mt-7 flex flex-col items-center gap-2">
          <Button variant="primary" onClick={() => void api.openUrl(t.url)}>
            {t.buy}
          </Button>
          <Button variant="ghost" disabled={checking} onClick={() => void check()}>
            {checking ? t.checking : t.bought}
          </Button>
        </div>
        <p role="status" className="mt-4 min-h-5 text-[13px] text-muted">
          {status}
        </p>
      </div>
    </main>
  );
}
