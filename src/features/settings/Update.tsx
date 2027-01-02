import { useState } from "react";
import { Button, Dot } from "@/components/ui";
import { installUpdate, isBusy, useApp } from "@/lib/app";
import { useT } from "@/lib/i18n";
import type { Update } from "@/lib/updater";

/** The button that installs, and why it waits when it does. */
export function InstallUpdate({ update }: { update: Update }) {
  const t = useT();
  const busy = useApp(isBusy);
  const [installing, setInstalling] = useState(false);
  return (
    <div className="flex flex-col items-start gap-1.5">
      <Button
        kind="primary"
        disabled={busy || installing}
        onClick={() => {
          setInstalling(true);
          void installUpdate(update).finally(() => setInstalling(false));
        }}
      >
        {installing ? t("updateInstalling") : t("updateNow")}
      </Button>
      {busy && <p className="text-muted">{t("updateWaits")}</p>}
    </div>
  );
}

/** What the new version brings, as written for the release. */
export function UpdateNotes({ update }: { update: Update }) {
  if (!update.body) return null;
  return (
    <p className="text-muted selectable max-w-2xl whitespace-pre-line">
      {update.body}
    </p>
  );
}

/** Said once at startup, and out of the way when the user says later. */
export function UpdateNotice() {
  const t = useT();
  const update = useApp((s) => s.update);
  const [later, setLater] = useState(false);
  if (!update || later) return null;
  return (
    <section
      aria-label={t("updateFound", { x: update.version })}
      className="rounded-box border-line bg-panel mx-8 mt-6 flex flex-col items-start gap-3 border p-5"
    >
      <h2 className="flex items-center gap-3 text-lg font-semibold">
        <Dot icon="check" tone="done" size={28} />
        {t("updateFound", { x: update.version })}
      </h2>
      <UpdateNotes update={update} />
      <div className="flex flex-wrap items-start gap-3">
        <InstallUpdate update={update} />
        <Button onClick={() => setLater(true)}>{t("later")}</Button>
      </div>
    </section>
  );
}
