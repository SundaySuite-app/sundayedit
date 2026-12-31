import { Bar, Button, Tag } from "@/components/ui";
import { attempt, useApp } from "@/lib/app";
import { useT } from "@/lib/i18n";
import { api } from "@/lib/ipc";

/** How far the download has come, with a way to stop it. */
export function DownloadBar({ children }: { children?: React.ReactNode }) {
  const t = useT();
  const d = useApp((s) => s.download);
  if (!d) return null;
  const part = d.total_bytes ? d.done_bytes / d.total_bytes : 0;
  const name = t(`pack_${d.pack}`);
  return (
    <div className="w-full">
      <Bar value={part} label={name} />
      <div className="mt-3 flex flex-wrap items-center gap-3">
        <Tag icon="work" tone="work">
          {Math.floor(part * 100)} %
        </Tag>
        <span className="flex-[1_1_300px]">
          {t("fetching", { x: name.toLowerCase() })}
        </span>
        <span className="flex gap-3">
          <Button onClick={() => void attempt(api.cancelDownload)}>
            {t("cancel")}
          </Button>
          {children}
        </span>
      </div>
    </div>
  );
}
