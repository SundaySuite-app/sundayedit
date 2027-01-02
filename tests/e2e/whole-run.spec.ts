import { expect, test, type Page } from "@playwright/test";
import { calls, emit, useBackend } from "./fixtures/backend";

const button = (page: Page, name: string | RegExp) =>
  page.getByRole("button", { name });
const step = (page: Page, name: string) =>
  page.getByRole("navigation", { name: "Steg" }).getByRole("button", {
    name: new RegExp(`^${name}`),
  });
const called = async (page: Page, cmd: string) =>
  (await calls(page)).filter((c) => c.cmd === cmd);

test("from a new file to a finished video", async ({ page }) => {
  await useBackend(page);
  await page.goto("/");

  // Add
  await button(page, "Legg til opptak").click();
  await button(page, /eller velg filer/).click();
  await expect(page.getByText("ungdomskveld.mov")).toBeVisible();
  await page.getByLabel("Hva handler det om?").fill("Ingrid Solheim taler");
  await button(page, "Start 1 opptak").click();
  await expect(page.getByText("ungdomskveld")).toBeVisible();
  const [added] = await called(page, "add_recordings");
  expect(added.args).toMatchObject({
    settings: { language: "no", topic: "Ingrid Solheim taler" },
  });

  // Answer
  await button(page, "Svar").click();
  await expect(
    page.getByRole("heading", { name: "Hvilket ord sier taleren?" }),
  ).toBeVisible();
  await page.keyboard.press("1");
  await expect(
    page.getByRole("heading", { name: "Hvem er det som snakker?" }),
  ).toBeVisible();
  await page.getByLabel("Eller skriv navnet selv").fill("Tore Bakke");
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("heading", { name: "Hvordan skrives navnet?" }),
  ).toBeVisible();
  await button(page, "Hopp over").click();
  await expect(
    page.getByRole("heading", { name: "Ett spørsmål står igjen" }),
  ).toBeVisible();
  expect((await called(page, "remember_answer")).length).toBe(2);

  // Correct: the answer is in both places, and the skipped one is still yellow
  await button(page, "Les gjennom teksten").click();
  const lines = page.getByRole("listitem");
  await expect(lines.filter({ hasText: "kerygma" })).toHaveCount(2);
  await expect(lines.filter({ hasText: "Tore Bakke" })).toHaveCount(2);
  await button(page, "Grorud").click();
  await button(page, "Grønland").click();
  await expect(lines.filter({ hasText: "Grønland" })).toHaveCount(1);
  await lines.filter({ hasText: "Grønland" }).click();
  await page.getByLabel("Tekst", { exact: true }).fill("Jeg møtte en mann:");
  await expect(lines.filter({ hasText: "Jeg møtte en mann:" })).toBeVisible();

  // Style
  await step(page, "Stil").click();
  await button(page, "Tekst-TV").click();
  await button(page, "oppe i midten").click();
  await expect(
    page.getByAltText("Slik blir bildet i den ferdige videoen"),
  ).toBeVisible();

  // Export
  await button(page, "Gå til eksport").click();
  await button(page, "Eksporter 2 filer").click();
  await expect(page.getByText("2 filer er lagret.")).toBeVisible();
  const [made] = await called(page, "export_files");
  expect(made.args).toMatchObject({
    project: {
      default_style: { id: "look:teletext", align_v: "top", anchor: "tc" },
    },
    request: { formats: ["srt", "mp4"], languages: ["no"] },
  });
});

test("an answer can be undone, and the word it remembered with it", async ({
  page,
}) => {
  await useBackend(page);
  await page.goto("/");
  await button(page, "Svar").click();
  await button(page, /karisma/).click();
  await button(page, "Angre forrige svar").click();
  await expect(
    page.getByRole("heading", { name: "Hvilket ord sier taleren?" }),
  ).toBeVisible();
  await expect(page.getByText("0 besvart")).toBeVisible();
  await expect.poll(() => called(page, "delete_term")).toHaveLength(1);
});

test("nothing changes in the text without an answer", async ({ page }) => {
  await useBackend(page);
  await page.goto("/");
  await button(page, "Svar").click();
  for (let i = 0; i < 3; i++) {
    await expect(page.getByText(`Spørsmål ${i + 1} av 3`)).toBeVisible();
    await button(page, "Hopp over").click();
  }
  await expect(page.getByText("3 spørsmål står igjen")).toBeVisible();
  await button(page, "Opptak").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Opptak");
  const saves = await called(page, "save_project");
  const texts = (saves.at(-1)!.args as { project: Spoken }).project.captions
    .flatMap((c) => c.words)
    .map((w) => w.text)
    .join(" ");
  expect(texts).toContain("Paulus kaller det kerigma, selve");
  expect(texts).toContain("på Grorud som");
});
type Spoken = { captions: { words: { text: string }[] }[] };

test("a sentence that was filled in can be taken out, and put back", async ({
  page,
}) => {
  await useBackend(page);
  await page.goto("/");
  await button(page, "Svar").click();
  await step(page, "Rett").click();
  const line = page.getByRole("listitem").filter({ hasText: "kjenner deg" });
  const sentence = button(page, "Og den personen kjenner deg ved navn.");
  await expect(sentence).toHaveAttribute(
    "title",
    "Satt inn fra den andre lyttingen",
  );

  await sentence.click();
  await expect(
    page.getByText("Den første lyttingen hoppet over dette."),
  ).toBeVisible();
  await button(page, "Ta ut").click();
  await expect(line).toHaveCount(0);

  await page.keyboard.press("ControlOrMeta+z");
  await expect(line).toHaveCount(1);
  await sentence.focus();
  await page.keyboard.press("Enter");
  await button(page, "La stå").click();
  await expect(line).toHaveCount(1);
  await expect(sentence).toHaveCount(0);
});

test("translate, change the text, translate what changed", async ({ page }) => {
  await useBackend(page);
  await page.goto("/");
  await button(page, "Svar").click();
  await button(page, "Oversett").click();
  await page
    .getByRole("main")
    .getByRole("button", { name: "Oversett" })
    .click();
  await expect(page.getByText("Oversatt", { exact: true })).toHaveCount(8);

  await step(page, "Rett").click();
  await page.getByRole("listitem").filter({ hasText: "Takk." }).click();
  await page.getByLabel("Tekst", { exact: true }).fill("Tusen takk.");
  await expect(
    page.getByRole("listitem").filter({ hasText: "Tusen takk." }),
  ).toBeVisible();
  await button(page, "Oversett 1").click();
  await button(page, "Oversett 1 linje").click();
  await expect(page.getByText("Oversatt", { exact: true })).toHaveCount(8);
  expect((await called(page, "translate_project"))[1].args).toMatchObject({
    captionIds: ["c2"],
  });
});

test("the first time, models are downloaded before anything else", async ({
  page,
}) => {
  await useBackend(page, { fresh: true });
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Alt skjer på denne maskinen" }),
  ).toBeVisible();
  await button(page, "English").click();
  await expect(
    page.getByRole("heading", { name: "Everything happens on this computer" }),
  ).toBeVisible();
  await button(page, "Norsk").click();
  await button(page, "Last ned").click();
  await expect(page.getByRole("progressbar")).toHaveAttribute(
    "aria-valuenow",
    "38",
  );
  await button(page, "Kom i gang").click();
  await expect(
    page.getByText("Slipp det første opptaket ditt her"),
  ).toBeVisible();
});

test("where there is no translation program, there is no button for it", async ({
  page,
}) => {
  await useBackend(page, { noTranslation: true });
  await page.goto("/");
  await button(page, "Svar").click();
  await expect(step(page, "Rett")).toBeVisible();
  await expect(button(page, /^Oversett/)).toHaveCount(0);
});

test("a recording sent from another Sunday app goes back to it", async ({
  page,
}) => {
  await useBackend(page);
  await page.goto("/");
  await expect(button(page, "Svar")).toBeVisible();
  await emit(page, "deep-link://import", "sundayedit://import?path=x");
  await expect(page.getByText("preken.mp4")).toBeVisible();
  await expect(page.getByLabel("Hva handler det om?")).toHaveValue(
    "Preken om nåde. kerygma",
  );
  await button(page, "Start 1 opptak").click();
  await expect.poll(() => called(page, "add_recordings")).toHaveLength(1);
  expect((await called(page, "add_recordings"))[0].args).toMatchObject({
    settings: { return_to: "sundayrec" },
  });
});

test("when something is wrong, the app says what to do", async ({ page }) => {
  await useBackend(page, { fail: { save_project: "disk_full" } });
  await page.goto("/");

  await button(page, "Se på").click();
  await button(page, "Bytt til engelsk").click();
  await expect(page.getByText("Står i kø.")).toBeVisible();
  await button(page, "Tilbake til opptak").click();

  await button(page, "Åpne").click();
  await expect(page.getByText("Finner ikke opptaket")).toBeVisible();
  await button(page, "Fortsett uten bilde").click();
  await expect(page.getByRole("heading", { name: "Linje 1" })).toBeVisible();

  await button(page, "Slett").click();
  await expect(
    page.getByText("Endringene ble ikke lagret. Ikke nok plass på disken"),
  ).toBeVisible();
  // Leaving would lose the change, so the project stays open.
  await button(page, "Opptak").click();
  await expect(page.getByRole("heading", { name: "Linje 1" })).toBeVisible();
});

test("a new version is told about at startup, and waits for the work", async ({
  page,
}) => {
  await useBackend(page, {
    update: { version: "1.2.0", body: "Dette er nytt i denne utgaven." },
  });
  await page.goto("/");
  await expect(page.getByText("Versjon 1.2.0 er klar")).toBeVisible();
  await expect(page.getByText("Dette er nytt i denne utgaven.")).toBeVisible();
  const install = button(page, "Installer og start på nytt");
  // One recording is being listened to.
  await expect(install).toBeDisabled();
  await emit(page, "queue", {
    kind: "recording",
    data: {
      ...(await page.evaluate(async () => {
        const w = window as never as {
          __TAURI_INTERNALS__: { invoke: (c: string) => Promise<never[]> };
        };
        const all = await w.__TAURI_INTERNALS__.invoke("recordings");
        return all.find((r: { id: string }) => r.id === "r3")!;
      })),
      state: "paused",
    },
  });
  await expect(install).toBeEnabled();
});

test("a failed check at startup says nothing", async ({ page }) => {
  await useBackend(page, { fail: { "plugin:updater|check": "network" } });
  await page.goto("/");
  await expect(button(page, "Legg til opptak")).toBeVisible();
  await expect(page.getByText("er klar")).toHaveCount(0);
  expect((await called(page, "plugin:updater|check")).length).toBe(1);
});

test("export warns about a text too long for two lines", async ({ page }) => {
  await useBackend(page);
  await page.goto("/");
  await button(page, "Svar").click();
  await step(page, "Rett").click();
  const lines = page.getByRole("listitem");
  await lines.filter({ hasText: "Takk. Jeg vil begynne" }).click();
  await page
    .getByLabel("Tekst", { exact: true })
    .fill("og så videre ".repeat(8));
  await expect(
    lines.filter({ hasText: "og så videre og så videre" }),
  ).toHaveCount(1);
  await step(page, "Eksporter").click();
  await expect(
    page.getByText("1 tekst får mer enn 42 tegn på en linje i SRT og VTT"),
  ).toBeVisible();
});
