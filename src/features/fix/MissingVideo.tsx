import { Button, Panel } from "@/components/ui";
import { attempt, relink, useApp } from "@/lib/app";
import type { Project } from "@/lib/bindings/Project";
import { chooseVideo } from "@/lib/files";
import { fileName } from "@/lib/format";
import { useT } from "@/lib/i18n";

export function MissingVideo({
  project,
  onGoOn,
}: {
  project: Project;
  onGoOn: () => void;
}) {
  const t = useT();
  const found = useApp((s) => s.foundAt);
  return (
    <main className="mx-auto w-full max-w-3xl flex-1 px-8 py-16">
      <Panel
        icon="bang"
        tone="error"
        title={t("err_video_missing")}
        text={
          <>
            <p>
              {t("err_video_missing_text", {
                file: fileName(project.video_path),
              })}{" "}
              {t("textIsSafe")}
            </p>
            {found && (
              <p className="mt-3 wrap-anywhere">
                {t("foundAt", { path: found })}
              </p>
            )}
          </>
        }
      >
        {found && (
          <Button
            kind="primary"
            onClick={() => void attempt(() => relink(found))}
          >
            {t("useFound")}
          </Button>
        )}
        <Button
          kind={found ? "plain" : "primary"}
          onClick={() =>
            void attempt(async () => {
              const path = await chooseVideo();
              if (path) await relink(path);
            })
          }
        >
          {t("findFile")}
        </Button>
        <Button onClick={onGoOn}>{t("goOnWithout")}</Button>
      </Panel>
    </main>
  );
}
