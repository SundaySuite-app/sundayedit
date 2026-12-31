import { useState } from "react";
import { Button, Tag } from "@/components/ui";
import { download, go, isInstalled, saveSettings, useApp } from "@/lib/app";
import type { ModelPack } from "@/lib/bindings/ModelPack";
import { size } from "@/lib/format";
import { useLang, useT } from "@/lib/i18n";
import { useFreeSpace } from "@/lib/queries";
import { DownloadBar } from "./DownloadBar";

const ORDER: ModelPack[] = ["norwegian", "english", "speakers", "translation"];
/** Room to work in, besides the models. */
const SPARE = 1e9;

export function Welcome() {
  const t = useT();
  const lang = useLang((s) => s.lang);
  const packs = useApp((s) => s.packs);
  const busy = useApp((s) => !!s.download);
  const free = useFreeSpace();
  const [chosen, setChosen] = useState<ModelPack[]>(["norwegian", "speakers"]);

  const wanted = ORDER.filter(
    (p) => chosen.includes(p) && !isInstalled(packs, p),
  );
  const total = packs
    .filter((p) => wanted.includes(p.pack))
    .reduce((n, p) => n + p.download_bytes, 0);
  const tight = free !== undefined && free < total + SPARE;
  const canListen = packs.some(
    (p) => p.installed && ["norwegian", "english"].includes(p.pack),
  );
  const listens = wanted.some((p) => p === "norwegian" || p === "english");

  return (
    <main className="mx-auto flex w-full max-w-[1000px] flex-1 flex-col gap-6 px-8 pt-14 pb-8">
      <div className="flex items-center justify-between">
        <div className="text-lg font-bold">SundayEdit</div>
        <div role="group" className="flex gap-1">
          {(["no", "en"] as const).map((l) => (
            <button
              key={l}
              type="button"
              lang={l === "no" ? "nb" : "en"}
              aria-pressed={lang === l}
              onClick={() => void saveSettings({ ui_language: l })}
              className={`min-h-11 px-3 ${lang === l ? "font-semibold shadow-[inset_0_-3px_0_var(--color-ink)]" : "text-muted hover:text-ink"}`}
            >
              {l === "no" ? "Norsk" : "English"}
            </button>
          ))}
        </div>
      </div>
      <div>
        <h1 className="text-[38px] leading-tight font-bold">
          {t("welcomeTitle")}
        </h1>
        <p className="text-muted mt-3.5 max-w-2xl text-xl">
          {t("welcomeText")}
        </p>
      </div>
      <fieldset disabled={busy}>
        <legend className="mb-3 text-lg font-semibold">
          {t("whatWillYouCaption")}
        </legend>
        <ul className="border-line border-b">
          {ORDER.map((pack) => {
            const info = packs.find((p) => p.pack === pack);
            if (!info) return null;
            return (
              <li key={pack} className="border-line border-t">
                <label className="flex items-center gap-4.5 py-3">
                  <input
                    type="checkbox"
                    checked={info.installed || chosen.includes(pack)}
                    disabled={info.installed}
                    onChange={(e) =>
                      setChosen(
                        e.target.checked
                          ? [...chosen, pack]
                          : chosen.filter((p) => p !== pack),
                      )
                    }
                  />
                  <span className="flex-1">
                    <span className="block text-[19px] font-semibold">
                      {t(`pack_${pack}`)}
                    </span>
                    <span className="text-muted">{t(`pack_${pack}_text`)}</span>
                  </span>
                  {info.installed ? (
                    <Tag icon="check" tone="done">
                      {t("installed")}
                    </Tag>
                  ) : (
                    <span className="text-lg font-semibold">
                      {size(info.download_bytes, lang)}
                    </span>
                  )}
                </label>
              </li>
            );
          })}
        </ul>
      </fieldset>
      {busy ? (
        <DownloadBar>
          <Button kind="primary" onClick={() => void go({ name: "new" })}>
            {t("chooseMeanwhile")}
          </Button>
        </DownloadBar>
      ) : (
        <div className="flex flex-wrap items-center gap-4">
          <p className="text-lg">
            {t("total", { x: "" })}
            <strong>{size(total, lang)}</strong>
          </p>
          {free !== undefined && (
            <div className="mr-auto">
              <Tag
                icon={tight ? "bang" : "check"}
                tone={tight ? "error" : "done"}
              >
                {t(tight ? "tooLittle" : "nFree", { x: size(free, lang) })}
              </Tag>
            </div>
          )}
          {wanted.length > 0 && (
            <Button
              kind={canListen ? "plain" : "primary"}
              disabled={tight || !(listens || canListen)}
              onClick={() => void download(wanted)}
            >
              {t("download")}
            </Button>
          )}
          {canListen && (
            <Button
              kind="primary"
              onClick={() => void go({ name: "recordings" })}
            >
              {t("getStarted")}
            </Button>
          )}
        </div>
      )}
    </main>
  );
}
