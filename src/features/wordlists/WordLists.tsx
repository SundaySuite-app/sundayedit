import { useState, type ReactNode } from "react";
import { Button, Count, Dialog, Dot, Field, fieldClass } from "@/components/ui";
import { attempt } from "@/lib/app";
import type { Term } from "@/lib/bindings/Term";
import type { WordList } from "@/lib/bindings/WordList";
import { spelled } from "@/lib/format";
import { useLang, useT } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { refreshWordLists, useWordLists } from "@/lib/queries";

type Asking =
  | { what: "name"; id: string | null; name: string }
  | { what: "delete" }
  | { what: "term"; term: Term };

const blank = (): Term => ({
  id: "",
  term: "",
  aliases: [],
  confirmed: true,
  used: 0,
});

export function WordLists() {
  const t = useT();
  const lang = useLang((s) => s.lang);
  const lists = useWordLists();
  const [id, setId] = useState<string | null>(null);
  const [asking, setAsking] = useState<Asking | null>(null);
  const [search, setSearch] = useState("");
  const list = lists.find((l) => l.id === id) ?? lists[0];

  const run = (f: () => Promise<unknown>) =>
    void attempt(async () => {
      await f();
      await refreshWordLists();
    });
  const suggestions = list?.terms.filter((x) => !x.confirmed) ?? [];
  const confirmed = (list?.terms.filter((x) => x.confirmed) ?? [])
    .filter((x) =>
      [x.term, ...x.aliases].some((s) =>
        s.toLowerCase().includes(search.trim().toLowerCase()),
      ),
    )
    .sort((a, b) => a.term.localeCompare(b.term, "nb"));

  return (
    <main className="mx-auto flex w-full max-w-[1360px] flex-1 flex-col gap-6 p-8">
      <h1 className="text-[32px] leading-tight font-bold">{t("wordLists")}</h1>
      <div className="flex flex-wrap gap-x-16 gap-y-8">
        <nav aria-label={t("wordLists")} className="flex-[0_1_250px]">
          <ul className="flex flex-col gap-1">
            {lists.map((l) => {
              const fresh = l.terms.filter((x) => !x.confirmed).length;
              const on = l === list;
              return (
                <li key={l.id}>
                  <button
                    type="button"
                    aria-current={on || undefined}
                    onClick={() => setId(l.id)}
                    className={`flex min-h-12 w-full items-center justify-between gap-3 rounded-md px-4 text-left text-[17px] ${on ? "bg-raised font-semibold" : "hover:bg-panel"}`}
                  >
                    <span className="wrap-anywhere">{l.name}</span>
                    <span className="text-muted flex items-center gap-2.5">
                      {fresh > 0 && <Count n={fresh} />}
                      {l.terms.length - fresh}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
          <Button
            className="mt-4 w-full"
            onClick={() => setAsking({ what: "name", id: null, name: "" })}
          >
            {t("newList")}
          </Button>
        </nav>
        {list ? (
          <div className="flex min-w-0 flex-[1_1_620px] flex-col gap-9">
            {suggestions.length > 0 && (
              <section>
                <h2 className="text-doubt flex items-center gap-3 text-[22px] font-semibold">
                  <Dot icon="question" tone="doubt" size={28} />
                  {t("newSuggestions", {
                    n:
                      suggestions.length === 1
                        ? 1
                        : spelled(suggestions.length, lang),
                  })}
                </h2>
                <p className="text-muted mt-1.5 mb-5">{t("suggestionsText")}</p>
                <Table>
                  {suggestions.map((x) => (
                    <TermRow key={x.id} term={x}>
                      <Button
                        kind="primary"
                        className="!px-3.5"
                        onClick={() =>
                          run(() =>
                            api.saveTerm(list.id, { ...x, confirmed: true }),
                          )
                        }
                      >
                        {t("confirm")}
                      </Button>
                      <Button
                        className="!px-3.5"
                        onClick={() => setAsking({ what: "term", term: x })}
                      >
                        {t("change")}
                      </Button>
                      <Button
                        className="!px-3.5"
                        onClick={() => run(() => api.deleteTerm(x.id))}
                      >
                        {t("reject")}
                      </Button>
                    </TermRow>
                  ))}
                </Table>
              </section>
            )}
            <section>
              <div className="mb-5 flex flex-wrap items-end justify-between gap-4">
                <h2 className="text-done flex items-center gap-3 text-[22px] font-semibold">
                  <Dot icon="check" tone="done" size={28} />
                  {t("confirmed")}
                </h2>
                <div className="flex flex-wrap items-end gap-3">
                  <div className="w-56">
                    <Field label={t("searchList")} quiet>
                      {(fid) => (
                        <input
                          id={fid}
                          type="search"
                          className={fieldClass}
                          value={search}
                          onChange={(e) => setSearch(e.target.value)}
                        />
                      )}
                    </Field>
                  </div>
                  <Button
                    onClick={() => setAsking({ what: "term", term: blank() })}
                  >
                    {t("addWord")}
                  </Button>
                </div>
              </div>
              {confirmed.length > 0 ? (
                <Table>
                  {confirmed.map((x) => (
                    <TermRow key={x.id} term={x}>
                      <Button
                        className="!px-3.5"
                        aria-label={`${t("change")} ${x.term}`}
                        onClick={() => setAsking({ what: "term", term: x })}
                      >
                        {t("change")}
                      </Button>
                      <Button
                        kind="danger"
                        className="!px-3.5"
                        aria-label={`${t("delete")} ${x.term}`}
                        onClick={() => run(() => api.deleteTerm(x.id))}
                      >
                        {t("delete")}
                      </Button>
                    </TermRow>
                  ))}
                </Table>
              ) : (
                <p className="text-muted">
                  {search ? t("noHits", { x: search }) : t("emptyList")}
                </p>
              )}
            </section>
            <div className="flex flex-wrap gap-3">
              <Button
                onClick={() =>
                  setAsking({ what: "name", id: list.id, name: list.name })
                }
              >
                {t("rename")}
              </Button>
              <Button
                kind="danger"
                onClick={() => setAsking({ what: "delete" })}
              >
                {t("deleteList")}
              </Button>
            </div>
          </div>
        ) : (
          <p className="text-muted max-w-xl flex-[1_1_620px] text-lg">
            {t("noLists")}
          </p>
        )}
      </div>
      {asking?.what === "name" && (
        <Dialog
          title={t(asking.id ? "rename" : "newList")}
          action={t("save")}
          onNo={() => setAsking(null)}
          onYes={() => {
            const name = asking.name.trim();
            if (!name) return;
            setAsking(null);
            run(async () => setId(await api.saveWordList(asking.id, name)));
          }}
        >
          <input
            aria-label={t("listName")}
            className={fieldClass}
            value={asking.name}
            autoFocus
            onChange={(e) => setAsking({ ...asking, name: e.target.value })}
          />
        </Dialog>
      )}
      {asking?.what === "delete" && list && (
        <Dialog
          title={t("deleteListTitle", { x: list.name })}
          action={t("delete")}
          danger
          onNo={() => setAsking(null)}
          onYes={() => {
            setAsking(null);
            run(() => api.deleteWordList(list.id));
          }}
        >
          {t("deleteListText")}
        </Dialog>
      )}
      {asking?.what === "term" && list && (
        <TermDialog
          list={list}
          term={asking.term}
          onNo={() => setAsking(null)}
          onYes={(term) => {
            setAsking(null);
            run(() => api.saveTerm(list.id, term));
          }}
        />
      )}
    </main>
  );
}

const HEAD = "text-muted px-3 pb-2 text-left font-normal";
const CELL = "border-line bg-panel border-t px-3 py-2 align-middle";

function Table({ children }: { children: ReactNode }) {
  const t = useT();
  return (
    <div className="overflow-x-auto">
      <table className="w-full min-w-[620px] border-separate border-spacing-0">
        <thead>
          <tr>
            <th scope="col" className={`w-[26%] ${HEAD}`}>
              {t("written")}
            </th>
            <th scope="col" className={`w-[27%] ${HEAD}`}>
              {t("soundsLike")}
            </th>
            <th scope="col" className={`w-[13%] ${HEAD}`}>
              {t("used")}
            </th>
            <th scope="col" className={HEAD}>
              {t("action")}
            </th>
          </tr>
        </thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  );
}

function TermRow({ term: x, children }: { term: Term; children: ReactNode }) {
  const t = useT();
  return (
    <tr>
      <th
        scope="row"
        className={`${CELL} selectable text-left text-lg font-semibold`}
      >
        <span className="flex items-center gap-3">
          <Dot
            icon={x.confirmed ? "check" : "question"}
            tone={x.confirmed ? "done" : "doubt"}
          />
          {x.term}
        </span>
      </th>
      <td className={`${CELL} text-muted`}>{x.aliases.join(", ")}</td>
      <td className={CELL}>{t("usedN", { n: x.used })}</td>
      <td className={CELL}>
        <div className="flex flex-wrap gap-2">{children}</div>
      </td>
    </tr>
  );
}

function TermDialog({
  list,
  term,
  onYes,
  onNo,
}: {
  list: WordList;
  term: Term;
  onYes: (t: Term) => void;
  onNo: () => void;
}) {
  const t = useT();
  const [written, setWritten] = useState(term.term);
  const [heard, setHeard] = useState(term.aliases.join(", "));
  return (
    <Dialog
      title={term.id ? `${t("change")} «${term.term}»` : t("addWord")}
      action={t("save")}
      onNo={onNo}
      onYes={() => {
        const word = written.trim();
        if (!word) return;
        const aliases = heard
          .split(",")
          .map((s) => s.trim())
          .filter((s) => s && s !== word);
        // Adding a word that is there already changes that one.
        const same = list.terms.find(
          (x) => x.term.toLowerCase() === word.toLowerCase(),
        );
        const base = term.id ? term : (same ?? term);
        onYes({
          ...base,
          term: word,
          aliases: [...new Set([...(term.id ? [] : base.aliases), ...aliases])],
        });
      }}
    >
      <div className="text-ink flex flex-col gap-4">
        <Field label={t("written")}>
          {(id) => (
            <input
              id={id}
              className={fieldClass}
              value={written}
              autoFocus
              onChange={(e) => setWritten(e.target.value)}
            />
          )}
        </Field>
        <Field label={t("soundsLike")} help={t("soundsLikeHelp")}>
          {(id) => (
            <input
              id={id}
              className={fieldClass}
              value={heard}
              onChange={(e) => setHeard(e.target.value)}
            />
          )}
        </Field>
      </div>
    </Dialog>
  );
}
