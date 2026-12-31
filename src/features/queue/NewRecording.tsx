import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Icon } from "@/components/icons";
import {
  Button,
  Check,
  Choice,
  Dot,
  Field,
  fieldClass,
  Tag,
} from "@/components/ui";
import {
  attempt,
  go,
  isInstalled,
  packFor,
  upsert,
  useApp,
  type View,
} from "@/lib/app";
import type { NewFile } from "@/lib/bindings/NewFile";
import type { RecordingSettings } from "@/lib/bindings/RecordingSettings";
import type { WordList } from "@/lib/bindings/WordList";
import { chooseFiles } from "@/lib/files";
import { fileName, length, size } from "@/lib/format";
import { useLang, useT } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { client, refreshWordLists } from "@/lib/queries";

type NewView = View & { name: "new" };

/** The choice «My words (new list)», for those who have no list yet. */
const MAKE_LIST = "make";
const NO_FILES: NewFile[] = [];

export function NewRecording({ view }: { view: NewView }) {
  // Both are needed before the form can start with the right choices.
  const ready = useQuery({
    queryKey: ["newRecording", view.edit?.id],
    queryFn: async () => ({
      last: await api.lastChoice(),
      lists: await client.fetchQuery({
        queryKey: ["wordLists"],
        queryFn: api.wordLists,
      }),
    }),
    gcTime: 0,
    staleTime: 0,
  }).data;
  if (!ready) return null;
  return <Form view={view} last={ready.last} lists={ready.lists} />;
}

function Form({
  view,
  last,
  lists,
}: {
  view: NewView;
  last: RecordingSettings | null;
  lists: WordList[];
}) {
  const t = useT();
  const lang = useLang((s) => s.lang);
  const packs = useApp((s) => s.packs);
  const { edit, start } = view;
  const files = view.files ?? NO_FILES;
  const first = edit ?? last;

  const [name, setName] = useState(edit?.name ?? "");
  const [language, setLanguage] = useState(() => {
    if (first) return start?.language ?? first.language;
    return (
      start?.language ??
      (isInstalled(packs, "norwegian") || !isInstalled(packs, "english")
        ? "no"
        : "en")
    );
  });
  const [listId, setListId] = useState(() => {
    if (!lists.length) return edit ? "" : MAKE_LIST;
    if (first) return lists.find((l) => l.id === first.word_list_id)?.id ?? "";
    return lists[0].id;
  });
  const [topic, setTopic] = useState(edit?.topic ?? start?.topic ?? "");
  const [split, setSplit] = useState(first?.split_speakers ?? true);
  const [busy, setBusy] = useState(false);

  const setFiles = (f: NewFile[]) =>
    useApp.setState({ view: { ...view, files: f } });
  const needed = packs.find((p) => p.pack === packFor(language));
  const missing = needed && !needed.installed ? needed : undefined;

  const done = async () => {
    setBusy(true);
    await attempt(async () => {
      let list: string | null = listId || null;
      if (listId === MAKE_LIST) {
        list = await api.saveWordList(null, t("myWords"));
        void refreshWordLists();
      }
      const settings: RecordingSettings = {
        language,
        word_list_id: list,
        topic: topic.trim(),
        split_speakers: split,
        return_to: edit?.return_to ?? start?.return_to ?? null,
      };
      if (edit) upsert(await api.changeRecording(edit.id, name, settings));
      else (await api.addRecordings(files, settings)).forEach(upsert);
      await go({ name: "recordings" });
    });
    setBusy(false);
  };

  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-6 p-8">
      <h1 className="text-[32px] leading-tight font-bold">
        {edit ? t("changeRecording", { x: edit.name }) : t("addRecordings")}
      </h1>
      <div className="flex flex-wrap gap-x-16 gap-y-8">
        <section className="min-w-0 flex-[1_1_400px]">
          {edit ? (
            <Field label={t("recordingName")}>
              {(id) => (
                <input
                  id={id}
                  className={fieldClass}
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                />
              )}
            </Field>
          ) : (
            <>
              <button
                type="button"
                onClick={() => void chooseFiles()}
                className="border-muted bg-panel hover:bg-raised min-h-[190px] w-full rounded-md border-2 border-dashed text-xl leading-snug font-semibold"
              >
                {t("dropHere")}
                <br />
                {t("orChoose")}
              </button>
              <ul className="mt-5">
                {files.map((f) => (
                  <li
                    key={f.path}
                    className="border-line bg-panel flex items-center gap-4 border-b px-3 py-2.5"
                  >
                    <Dot
                      icon={f.has_video ? "video" : "wave"}
                      tone="muted"
                      size={32}
                    />
                    <div className="min-w-0 flex-1">
                      <div className="font-semibold wrap-anywhere">
                        {fileName(f.path)}
                      </div>
                      <div className="text-muted">
                        {length(f.duration_ms, lang)}
                        {!f.has_video && `, ${t("onlySound")}`}
                      </div>
                    </div>
                    <Tag icon="check" tone="done">
                      {t("ready")}
                    </Tag>
                    <Button
                      className="w-11 !px-0"
                      aria-label={t("removeX", { x: fileName(f.path) })}
                      onClick={() => setFiles(files.filter((x) => x !== f))}
                    >
                      <Icon name="cross" />
                    </Button>
                  </li>
                ))}
              </ul>
            </>
          )}
        </section>
        <section className="flex min-w-0 flex-[1_1_460px] flex-col gap-6">
          <Choice
            label={t("whichLanguage")}
            options={(["no", "nn", "en"] as const).map((l) => ({
              value: l as string,
              label: t(l),
            }))}
            value={language}
            onChange={setLanguage}
          />
          {missing && (
            <div className="rounded-box border-doubt bg-doubt/10 flex flex-wrap items-center gap-4 border px-4 py-3">
              <Dot icon="question" tone="doubt" size={28} />
              <p className="flex-[1_1_240px]">
                {t("needPack", {
                  lang: t(language as "no").toLowerCase(),
                  size: size(missing.download_bytes, lang),
                })}
              </p>
              <Button onClick={() => void go({ name: "settings" })}>
                {t("goToSettings")}
              </Button>
            </div>
          )}
          <Field label={t("wordList")} help={t("wordListHelp")}>
            {(id) => (
              <select
                id={id}
                className={fieldClass}
                value={listId}
                onChange={(e) => setListId(e.target.value)}
              >
                {lists.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}, {t("nWords", { n: l.terms.length })}
                  </option>
                ))}
                {!lists.length && (
                  <option value={MAKE_LIST}>
                    {t("newListNamed", { x: t("myWords") })}
                  </option>
                )}
                <option value="">{t("noList")}</option>
              </select>
            )}
          </Field>
          <Field label={t("whatAbout")} help={t("whatAboutHelp")}>
            {(id) => (
              <textarea
                id={id}
                rows={3}
                className={`${fieldClass} block resize-y`}
                value={topic}
                onChange={(e) => setTopic(e.target.value)}
              />
            )}
          </Field>
          <Check checked={split} onChange={setSplit}>
            {t("splitSpeakers")}
          </Check>
        </section>
      </div>
      <div className="border-line flex flex-wrap items-center justify-between gap-4 border-t pt-6">
        <p className="text-muted">
          {files.length > 1 && t("sameForAll", { n: files.length })}
        </p>
        <div className="flex gap-3">
          <Button onClick={() => void go({ name: "recordings" })}>
            {t("cancel")}
          </Button>
          <Button
            kind="primary"
            disabled={
              busy || !!missing || (edit ? !name.trim() : !files.length)
            }
            onClick={() => void done()}
          >
            {edit
              ? t("save")
              : files.length
                ? t("startN", { n: files.length })
                : t("chooseFiles")}
          </Button>
        </div>
      </div>
    </main>
  );
}
