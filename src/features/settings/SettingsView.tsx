import { useQuery } from "@tanstack/react-query";
import { getVersion } from "@tauri-apps/api/app";
import { useState, type ReactNode } from "react";
import {
  Button,
  Check,
  Dialog,
  Dot,
  Field,
  fieldClass,
  Mark,
  Tag,
} from "@/components/ui";
import { INK, type Tone } from "@/components/tone";
import type { IconName } from "@/components/icons";
import { attempt, download, loadPacks, saveSettings, useApp } from "@/lib/app";
import type { ModelPackInfo } from "@/lib/bindings/ModelPackInfo";
import { size } from "@/lib/format";
import { useLang, useT, type Key } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { client } from "@/lib/queries";
import { findUpdate } from "@/lib/updater";
import { DownloadBar } from "../models/DownloadBar";
import { InstallUpdate, UpdateNotes } from "./Update";

const COLORS: { icon: IconName; tone: Tone; name: Key; text: Key }[] = [
  { icon: "question", tone: "doubt", name: "yellow", text: "yellowText" },
  { icon: "check", tone: "done", name: "green", text: "greenText" },
  { icon: "work", tone: "work", name: "blue", text: "blueText" },
  { icon: "bang", tone: "error", name: "red", text: "redText" },
  { icon: "clock", tone: "muted", name: "grey", text: "greyText" },
];

export function SettingsView() {
  const t = useT();
  const settings = useApp((s) => s.settings);
  return (
    <main className="mx-auto flex w-full max-w-[1080px] flex-1 flex-col gap-9 p-8">
      <h1 className="text-[32px] leading-tight font-bold">{t("settings")}</h1>
      <Packs />
      <Section title={t("questions")}>
        <div className="flex flex-wrap items-end gap-x-12 gap-y-5">
          <div className="flex-[1_1_300px]">
            <Field label={t("firstRound")}>
              {(id) => (
                <select
                  id={id}
                  className={fieldClass}
                  value={settings.first_round}
                  onChange={(e) =>
                    void saveSettings({ first_round: Number(e.target.value) })
                  }
                >
                  <option value={15}>{t("upTo", { n: 15 })}</option>
                  <option value={30}>{t("upTo", { n: 30 })}</option>
                  <option value={0}>{t("all")}</option>
                </select>
              )}
            </Field>
          </div>
          <div className="flex-[1_1_300px]">
            <Check
              checked={settings.autoplay}
              onChange={(autoplay) => void saveSettings({ autoplay })}
            >
              {t("autoplay")}
            </Check>
          </div>
        </div>
      </Section>
      <Section title={t("theApp")}>
        <div className="flex flex-wrap items-end gap-x-12 gap-y-5">
          <div className="flex-[1_1_300px]">
            <Field label={t("menuLanguage")}>
              {(id) => (
                <select
                  id={id}
                  className={fieldClass}
                  value={settings.ui_language}
                  onChange={(e) =>
                    void saveSettings({ ui_language: e.target.value })
                  }
                >
                  <option value="no">Norsk</option>
                  <option value="en">English</option>
                </select>
              )}
            </Field>
          </div>
          <UpdateRow />
        </div>
        <Account />
      </Section>
      <Section title={t("colorsMean")}>
        <ul className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,400px),1fr))] gap-x-10 gap-y-3">
          {COLORS.map((c) => (
            <li key={c.tone} className="flex items-center gap-3.5">
              <Dot icon={c.icon} tone={c.tone} size={34} />
              <span>
                <strong className={INK[c.tone]}>{t(c.name)}</strong>
                <span className="block">{t(c.text)}</span>
              </span>
            </li>
          ))}
          <li className="flex items-center gap-3.5">
            <Mark color="#CDB4FF" size={34}>
              I
            </Mark>
            <span>
              <strong style={{ color: "#CDB4FF" }}>{t("letterColor")}</strong>
              <span className="block">{t("letterColorText")}</span>
            </span>
          </li>
        </ul>
      </Section>
      <About />
    </main>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h2 className="mb-4 text-[22px] font-semibold">{title}</h2>
      {children}
    </section>
  );
}

function Packs() {
  const t = useT();
  const lang = useLang((s) => s.lang);
  const packs = useApp((s) => s.packs);
  const busy = useApp((s) => s.download);
  const [deleting, setDeleting] = useState<ModelPackInfo | null>(null);
  const used = packs
    .filter((p) => p.installed)
    .reduce((n, p) => n + p.download_bytes, 0);
  return (
    <section>
      <h2 className="text-[22px] font-semibold">{t("languagesAndModels")}</h2>
      <p className="text-muted mt-1 mb-4.5">
        {t("onThisComputer", { x: size(used, lang) })}
      </p>
      <ul className="border-line border-b">
        {packs.map((p) => (
          <li
            key={p.pack}
            className="border-line flex flex-wrap items-center gap-x-6 gap-y-2 border-t py-3.5"
          >
            <div className="flex-[1_1_320px]">
              <div className="text-lg font-semibold">{t(`pack_${p.pack}`)}</div>
              <div className="text-muted">{t(`pack_${p.pack}_text`)}</div>
            </div>
            {p.installed && (
              <Tag icon="check" tone="done">
                {t("installed")}
              </Tag>
            )}
            <span className="w-20 text-right">
              {size(p.download_bytes, lang)}
            </span>
            {p.installed ? (
              <Button
                kind="danger"
                className="w-28"
                onClick={() => setDeleting(p)}
              >
                {t("delete")}
              </Button>
            ) : (
              <Button
                className="w-28"
                disabled={!!busy}
                onClick={() => void download([p.pack])}
              >
                {t("download")}
              </Button>
            )}
          </li>
        ))}
      </ul>
      {busy && (
        <div className="mt-4">
          <DownloadBar />
        </div>
      )}
      {deleting && (
        <Dialog
          title={t("deletePackTitle", { x: t(`pack_${deleting.pack}`) })}
          action={t("delete")}
          danger
          onNo={() => setDeleting(null)}
          onYes={() => {
            setDeleting(null);
            void attempt(async () => {
              await api.deletePack(deleting.pack);
              await loadPacks();
            });
          }}
        >
          {t("deletePackText")}
        </Dialog>
      )}
    </section>
  );
}

function UpdateRow() {
  const t = useT();
  const update = useApp((s) => s.update);
  const [state, setState] = useState<"idle" | "checking" | "newest" | "failed">(
    "idle",
  );
  const version = useQuery({ queryKey: ["version"], queryFn: getVersion }).data;
  const check = async () => {
    setState("checking");
    try {
      const found = await findUpdate();
      useApp.setState({ update: found });
      setState(found ? "idle" : "newest");
    } catch {
      setState("failed");
    }
  };
  return (
    <div className="flex flex-[1_1_300px] flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <span role="status">
          {update ? (
            t("updateFound", { x: update.version })
          ) : state === "newest" ? (
            <Tag icon="check" tone="done">
              {t("newest")}
            </Tag>
          ) : state === "failed" ? (
            t("updateFailed")
          ) : (
            version && t("version", { x: version })
          )}
        </span>
        {update ? (
          <InstallUpdate update={update} />
        ) : (
          <Button disabled={state === "checking"} onClick={() => void check()}>
            {t("checkUpdate")}
          </Button>
        )}
      </div>
      {update && <UpdateNotes update={update} />}
    </div>
  );
}

function Account() {
  const t = useT();
  const status = useQuery({ queryKey: ["account"], queryFn: api.account }).data;
  if (!status) return null;
  return (
    <div className="mt-6 flex flex-wrap items-center justify-between gap-4">
      <div>
        <div className="font-semibold">{t("account")}</div>
        <div className="text-muted">
          {status.signed_in
            ? t("signedInAs", { x: status.email ?? "…" })
            : t("notSignedIn")}
        </div>
      </div>
      {status.signed_in && (
        <Button
          onClick={() =>
            void attempt(async () => {
              await api.signOut();
              await client.invalidateQueries({ queryKey: ["account"] });
            })
          }
        >
          {t("signOut")}
        </Button>
      )}
    </div>
  );
}

function About() {
  const t = useT();
  const packs = useApp((s) => s.packs);
  return (
    <Section title={t("about")}>
      <p className="text-muted mb-2">{t("aboutText")}</p>
      <ul className="selectable">
        {packs
          .flatMap((p) => p.credits)
          .map((c) => (
            <li key={c.name}>
              {t("by", { x: c.name, y: c.maker, z: c.license })}
            </li>
          ))}
      </ul>
    </Section>
  );
}
