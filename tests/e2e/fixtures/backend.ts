/**
 * The engine, played by a few lines of JavaScript, for running the whole UI in a plain browser.
 *
 * It answers every command the UI calls, with one project in memory. The rules for the text live
 * in Rust and are tested there; here they are just real enough that each press of a button
 * changes what the next screen shows. An unknown command fails the test.
 */
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Page } from "@playwright/test";

export interface Setup {
  /** Nothing downloaded and nothing added: how the app looks the first time. */
  fresh?: boolean;
  /** Intel Macs have no translation program. */
  noTranslation?: boolean;
  /** Commands that fail, with the code they fail with. */
  fail?: Record<string, string>;
  language?: "no" | "en";
  /** A newer version is out. */
  update?: { version: string; body: string };
}

const clip = readFileSync(fileURLToPath(new URL("clip.webm", import.meta.url)));

export async function useBackend(page: Page, setup: Setup = {}) {
  await page.route("**/clip.webm", (route) => {
    const range = /bytes=(\d+)-(\d*)/.exec(
      route.request().headers().range ?? "",
    );
    const from = range ? Number(range[1]) : 0;
    const to = range?.[2] ? Number(range[2]) : clip.length - 1;
    return route.fulfill({
      status: range ? 206 : 200,
      contentType: "video/webm",
      headers: {
        "accept-ranges": "bytes",
        "content-range": `bytes ${from}-${to}/${clip.length}`,
      },
      body: clip.subarray(from, to + 1),
    });
  });
  await page.addInitScript(backend, setup);
}

/** The commands the UI has called, oldest first. */
export const calls = (page: Page): Promise<{ cmd: string; args: never }[]> =>
  page.evaluate(() => (window as never as { calls: never[] }).calls);

/** Send an event from the engine. */
export const emit = (page: Page, event: string, payload: unknown) =>
  page.evaluate(
    ([e, p]) =>
      (window as never as { emit: (e: unknown, p: unknown) => void }).emit(
        e,
        p,
      ),
    [event, payload],
  );

/* Runs in the page, so it can use nothing from outside itself. */
function backend(setup: Setup) {
  type Obj = Record<string, any>; // eslint-disable-line @typescript-eslint/no-explicit-any

  // ── The project ──
  const lines: [number, number, string, string, Obj?][] = [
    [0.5, 3, "s1", "Da gir jeg ordet til Ingrid."],
    [3.5, 7, "s2", "Takk. Jeg vil begynne med et ord"],
    [
      7.5,
      11,
      "s2",
      "Paulus kaller det kerigma, selve budskapet.",
      { 3: "q1:0" },
    ],
    [11.5, 15, "s2", "Det er ikke en teori om frelsen, men en person."],
    [
      15.5,
      18,
      "s2",
      "Og den personen kjenner deg ved navn.",
      Object.fromEntries([0, 1, 2, 3, 4, 5, 6].map((k) => [k, "q5:0"])),
    ],
    [
      18.5,
      20,
      "s2",
      "Jeg møtte en gang en mann på Grorud som sa til meg:",
      { 7: "q3:0" },
    ],
    [20.5, 24, "s2", "«Jeg trodde det var for seint.»", { 4: "q4:0" }],
    [24.5, 28, "s1", "Dette er kerigma i praksis.", { 2: "q1:1" }],
  ];
  const captions = lines.map(([a, b, who, text, places], i) => {
    const words = text.split(" ");
    const step = ((b - a) * 1000) / words.length;
    return {
      id: `c${i + 1}`,
      start_ms: a * 1000,
      end_ms: b * 1000,
      words: words.map((w, k) => ({
        text: w,
        start_ms: Math.round(a * 1000 + k * step),
        end_ms: Math.round(a * 1000 + (k + 1) * step),
        confidence: 90,
        edited: false,
        locked: false,
        ...(places?.[k] && { place_id: places[k] }),
      })),
      speaker_id: who,
      style_id: null,
      notes: null,
      ai_generated: true,
      last_edited_at: 0,
    };
  });
  const question = (id: string, kind: string, text: string, o: Obj) => ({
    id,
    kind,
    text,
    place_ids: [`${id}:0`],
    speaker_id: null,
    options: [],
    score: 0.9,
    asked: true,
    status: { state: "open" },
    ...o,
  });
  const heard = (text: string) => ({ text, source: "heard" });
  const listed = (text: string) => ({ text, source: "word_list" });
  const look = (id: string, o: Obj = {}) => ({
    id: `look:${id}`,
    name: id,
    font_family: "Arial",
    font_size_px: 52,
    font_weight: 700,
    italic: false,
    color_fg: "#FFFFFF",
    outline_color: "#000000",
    outline_width_px: 0,
    shadow_color: "#000000",
    shadow_offset_x: 0,
    shadow_offset_y: 0,
    shadow_blur: 0,
    background_color: "#000000BF",
    background_padding_px: 14,
    background_radius_px: 0,
    align_h: "center",
    align_v: "bottom",
    anchor: "bc",
    max_width_pct: 80,
    line_spacing: 1.1,
    letter_spacing: 0,
    animation: null,
    ...o,
  });
  const looks = [
    look("box"),
    look("shadow", { background_color: null, outline_width_px: 2 }),
    look("teletext", { color_fg: "#FFFF66", background_color: "#000000" }),
    look("large", { background_color: null, font_size_px: 76 }),
  ];
  let project: Obj = {
    id: "r1",
    name: "Gudstjeneste 13. desember",
    video_path: "/Filmer/Gudstjenester/clip.webm",
    video_content_hash: "x",
    video_duration_ms: 60_000,
    video_width: 1920,
    video_height: 1080,
    video_fps: 25,
    audio_wav_path: null,
    language: "no",
    default_style: looks[0],
    context_description: null,
    captions,
    speakers: [
      { id: "s1", display_name: "Taler 1", color_hex: "#7FDDE8" },
      { id: "s2", display_name: "Ingrid Solheim", color_hex: "#CDB4FF" },
    ],
    export_config: { highlight_word: false, speaker_colors: true },
    questions: [
      question("q1", "word", "kerigma,", {
        place_ids: ["q1:0", "q1:1"],
        options: [listed("kerygma"), heard("karisma"), heard("kerigma")],
      }),
      question("q2", "speaker", "Taler 1", {
        place_ids: [],
        speaker_id: "s1",
        options: [listed("Tore Bakke")],
      }),
      question("q3", "name", "Grorud", {
        options: [heard("Grønland"), heard("Grorud")],
      }),
      question("q4", "word", "for", { asked: false, options: [heard("for")] }),
      question("q5", "filled", "Og den personen kjenner deg ved navn", {
        asked: false,
        score: 0.3,
        options: [heard(""), heard("Og den personen kjenner deg ved navn")],
      }),
    ],
    translations: [],
    word_list_id: "w1",
    created_at: 1,
    updated_at: 1,
  };

  const recording = (id: string, name: string, o: Obj = {}): Obj => ({
    id,
    name,
    source_path: `/Filmer/Gudstjenester/${name}.mp4`,
    has_video: true,
    duration_ms: 60_000 * 34,
    state: "waiting",
    step: "prepare",
    progress: 0,
    open_questions: 0,
    exported: [],
    error: null,
    error_detail: null,
    created_at: 1,
    language: "no",
    word_list_id: "w1",
    topic: "",
    split_speakers: true,
    return_to: null,
    ...o,
  });
  let recordings: Obj[] = setup.fresh
    ? []
    : [
        recording("r1", project.name, {
          state: "ready",
          duration_ms: 60_000,
          open_questions: 3,
          created_at: 5,
        }),
        recording("r2", "Podkast, episode 8", {
          state: "failed",
          error: "wrong_language",
          created_at: 4,
        }),
        recording("r3", "Intervju med Ingrid", {
          state: "working",
          step: "second",
          progress: 0.62,
          created_at: 6,
        }),
        recording("r4", "Bibeltime torsdag", { created_at: 7 }),
        recording("r5", "Welcome talk", { language: "en", created_at: 8 }),
        recording("r6", "Gudstjeneste 6. desember", {
          state: "ready",
          exported: ["srt", "mp4"],
        }),
      ];
  const find = (id: string) => recordings.find((r) => r.id === id)!;
  const update = (id: string, o: Obj) => {
    recordings = recordings.map((r) => (r.id === id ? { ...r, ...o } : r));
    emit("queue", { kind: "recording", data: find(id) });
    return find(id);
  };

  // ── Word lists, models, settings ──
  const term = (id: string, t: string, aliases: string[], o: Obj = {}) => ({
    id,
    term: t,
    aliases,
    confirmed: true,
    used: 3,
    ...o,
  });
  let lists: Obj[] = setup.fresh
    ? []
    : [
        {
          id: "w1",
          name: "Menigheten",
          terms: [
            term("t1", "Ingrid Solheim", ["Ingrid Solhjem"]),
            term("t2", "Romerbrevet", ["romer brevet"]),
            term("t3", "ten sing", ["tensing"], { confirmed: false, used: 1 }),
          ],
        },
        { id: "w2", name: "Podkasten", terms: [] },
      ];
  const pack = (p: string, gb: number, name: string, installed: boolean) => ({
    pack: p,
    download_bytes: gb * 1e9,
    installed: installed && !setup.fresh,
    credits: [{ name, maker: "Noen", license: "MIT" }],
  });
  const packs = [
    pack("norwegian", 1.8, "NB-Whisper", true),
    pack("english", 1.3, "Whisper", true),
    pack("speakers", 0.04, "Pyannote", true),
    pack("translation", 5, "Gemma", true),
  ].filter((p) => p.pack !== "translation" || !setup.noTranslation);
  let settings = {
    first_round: 15,
    autoplay: false,
    ui_language: setup.language ?? "no",
  };

  // ── Changing the text ──
  const text = (c: Obj) => c.words.map((w: Obj) => w.text).join(" ");
  const words = (typed: string, a: number, b: number) => {
    const all = typed.split(/\s+/).filter(Boolean);
    const step = (b - a) / all.length;
    return all.map((w, i) => ({
      text: w,
      start_ms: Math.round(a + i * step),
      end_ms: Math.round(a + (i + 1) * step),
      confidence: 100,
      edited: true,
      locked: false,
    }));
  };
  const edit = (p: Obj, id: string, f: (c: Obj) => Obj) => ({
    ...p,
    captions: p.captions.map((c: Obj) => (c.id === id ? f(c) : c)),
  });
  const setStatus = (p: Obj, id: string, status: Obj) => ({
    ...p,
    questions: p.questions.map((q: Obj) =>
      q.id === id ? { ...q, status } : q,
    ),
  });
  const nameSpeaker = (p: Obj, id: string, name: string) => ({
    ...p,
    speakers: p.speakers.map((s: Obj) =>
      s.id === id ? { ...s, display_name: name } : s,
    ),
  });

  const commands: Record<string, (a: Obj) => unknown> = {
    recordings: () => recordings,
    accepted_extensions: () => ["mp4", "mov", "wav"],
    inspect_files: ({ paths }) =>
      paths.map((path: string) => ({
        path,
        name: path
          .split("/")
          .pop()!
          .replace(/\.\w+$/, ""),
        duration_ms: 60_000 * 9,
        has_video: !path.endsWith(".wav"),
      })),
    add_recordings: ({ files, settings: s }) => {
      const fresh = files.map((f: Obj, i: number) =>
        recording(`n${recordings.length + i}`, f.name, {
          ...s,
          source_path: f.path,
          created_at: 20 + i,
        }),
      );
      recordings = [...recordings, ...fresh];
      return fresh;
    },
    change_recording: ({ id, name, settings: s }) => update(id, { name, ...s }),
    last_choice: () => null,
    pause_recording: ({ id }) => update(id, { state: "paused" }),
    resume_recording: ({ id, language }) =>
      update(id, {
        state: "waiting",
        error: null,
        ...(language && { language }),
      }),
    relink_recording: ({ id }) => update(id, { state: "waiting", error: null }),
    remove_recording: ({ id }) => {
      recordings = recordings.filter((r) => r.id !== id);
    },
    loudness: () => {
      let x = 7;
      return Uint8Array.from({ length: 1200 * 34 }, (_, i) => {
        x = (x * 16807) % 2147483647;
        return 40 + ((x % 160) * (1 + Math.sin(i / 9))) / 2;
      }).buffer;
    },
    doubt_marks: () => [200_000, 900_000, 1_500_000].map((n) => n / 34),
    sound_file: () => "/clip.webm",
    open_project: ({ id }) => ({
      project: { ...project, id, name: find(id).name },
      video_missing: id === "r6",
      found_at: null,
    }),
    save_project: ({ project: p }) => {
      if (p.id === "r1") project = p;
      const open = p.questions.filter(
        (q: Obj) => q.asked && q.status.state === "open",
      ).length;
      return { ...find(p.id), open_questions: open };
    },
    relink_project: ({ project: p, path }) => ({ ...p, video_path: path }),
    import_project: ({ path }) => {
      const r = recording("i1", path.split("/").pop()!.split(".")[0], {
        state: "ready",
      });
      recordings = [...recordings, r];
      return { recording: r, had_editing: true };
    },
    answer_question: ({ project: p, id, answer }) => {
      const q = p.questions.find((x: Obj) => x.id === id);
      let next = setStatus(p, id, { state: "answered", answer });
      if (q.speaker_id) next = nameSpeaker(next, q.speaker_id, answer);
      const here = (w: Obj) => q.place_ids.includes(w.place_id);
      const captions = next.captions.map((c: Obj) => ({
        ...c,
        words: c.words
          // An empty answer takes the words out.
          .filter((w: Obj) => answer || !here(w))
          .map((w: Obj) =>
            here(w)
              ? {
                  ...w,
                  // Kept as it stands, or swapped for the answer.
                  text:
                    answer === q.text
                      ? w.text
                      : answer + (/[,.:]$/.exec(w.text)?.[0] ?? ""),
                  place_id: undefined,
                }
              : w,
          ),
      }));
      return {
        ...next,
        captions: captions.filter((c: Obj) => c.words.length),
      };
    },
    skip_question: ({ project: p, id }) =>
      setStatus(p, id, { state: "skipped" }),
    set_caption_text: ({ project: p, captionId, text: typed }) =>
      edit(p, captionId, (c) => ({
        ...c,
        words: words(typed, c.start_ms, c.end_ms),
      })),
    split_caption: ({ project: p, captionId, wordIndex }) => ({
      ...p,
      captions: p.captions.flatMap((c: Obj) => {
        if (c.id !== captionId) return [c];
        const at = c.words[wordIndex].start_ms;
        return [
          { ...c, end_ms: at, words: c.words.slice(0, wordIndex) },
          {
            ...c,
            id: `${c.id}b`,
            start_ms: at,
            words: c.words.slice(wordIndex),
          },
        ];
      }),
    }),
    merge_captions: ({ project: p, captionIds: [a, b] }) => {
      const second = p.captions.find((c: Obj) => c.id === b);
      const one = edit(p, a, (c) => ({
        ...c,
        end_ms: second.end_ms,
        words: [...c.words, ...second.words],
      })) as Obj;
      return { ...one, captions: one.captions.filter((c: Obj) => c.id !== b) };
    },
    delete_caption: ({ project: p, captionId }) => ({
      ...p,
      captions: p.captions.filter((c: Obj) => c.id !== captionId),
    }),
    resize_caption: ({ project: p, captionId, startMs, endMs }) =>
      edit(p, captionId, (c) => ({ ...c, start_ms: startMs, end_ms: endMs })),
    set_speaker: ({ project: p, captionId, name }) => {
      const s = p.speakers.find((x: Obj) => x.display_name === name);
      const id = s?.id ?? "s3";
      return {
        ...edit(p, captionId, (c) => ({ ...c, speaker_id: name ? id : null })),
        speakers:
          s || !name
            ? p.speakers
            : [...p.speakers, { id, display_name: name, color_hex: "#FF9FCB" }],
      };
    },
    rename_speaker: ({ project: p, speakerId, name }) =>
      nameSpeaker(p, speakerId, name),
    find_text: ({ project: p, options }) =>
      p.captions
        .filter((c: Obj) =>
          text(c).toLowerCase().includes(options.query.toLowerCase()),
        )
        .map((c: Obj) => ({ caption_id: c.id })),
    replace_text: ({ project: p, options, replacement }) => ({
      ...p,
      captions: p.captions.map((c: Obj) =>
        text(c).includes(options.query)
          ? {
              ...c,
              words: words(
                text(c).split(options.query).join(replacement),
                c.start_ms,
                c.end_ms,
              ),
            }
          : c,
      ),
    }),
    looks: () => looks,
    save_default_style: () => null,
    preview_frame: async ({ project: p }) => {
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [960, 540];
      const g = canvas.getContext("2d")!;
      g.fillStyle = "#3A4E52";
      g.fillRect(0, 0, 960, 540);
      const s = p.default_style;
      g.textAlign = "center";
      g.font = `700 ${s.font_size_px / 2}px Arial`;
      const y = { top: 60, middle: 270, bottom: 490 }[s.align_v as "top"];
      if (p.captions[0]) {
        if (s.background_color) {
          g.fillStyle = "#000000BF";
          g.fillRect(150, y - 32, 660, 46);
        }
        g.fillStyle = s.color_fg;
        g.fillText(text(p.captions[0]), 480, y);
      }
      const blob = await new Promise<Blob>((done) =>
        canvas.toBlob((b) => done(b!), "image/jpeg"),
      );
      return blob.arrayBuffer();
    },
    files_in_the_way: () => [],
    export_files: ({ project: p, request }) => {
      update(p.id, { exported: request.formats });
      return request.formats.map((format: string) => ({
        format,
        language: "no",
        path: `${request.folder}/${request.name}.${format}`,
      }));
    },
    cancel_export: () => null,
    translate_project: ({ project: p, language, captionIds }) => {
      const chosen = p.captions.filter(
        (c: Obj) => !captionIds || captionIds.includes(c.id),
      );
      emit("translated", {
        project_id: p.id,
        language,
        lines: chosen.map((c: Obj) => ({
          caption_id: c.id,
          source: text(c),
          text: `[${language}] ${text(c)}`,
        })),
      });
    },
    cancel_translation: () => null,
    word_lists: () => lists,
    save_word_list: ({ id, name }) => {
      if (id) lists = lists.map((l) => (l.id === id ? { ...l, name } : l));
      else lists = [...lists, { id: `w${lists.length + 1}`, name, terms: [] }];
      return id ?? `w${lists.length}`;
    },
    delete_word_list: ({ id }) => {
      lists = lists.filter((l) => l.id !== id);
    },
    save_term: ({ listId, term: x }) => {
      const saved = { ...x, id: x.id || `t${Math.random()}` };
      lists = lists.map((l) =>
        l.id === listId
          ? {
              ...l,
              terms: [...l.terms.filter((y: Obj) => y.id !== x.id), saved],
            }
          : l,
      );
      return saved;
    },
    delete_term: ({ id }) => {
      lists = lists.map((l) => ({
        ...l,
        terms: l.terms.filter((x: Obj) => x.id !== id),
      }));
    },
    remember_answer: ({ listId, answer, heard: h }) =>
      commands.save_term({
        listId,
        term: term("", answer, h ? [h] : [], { confirmed: false, used: 1 }),
      }),
    model_packs: () => packs.map((p) => ({ ...p })),
    free_space: () => 450e9,
    download_pack: async ({ pack: name }) => {
      const p = packs.find((x) => x.pack === name)!;
      emit("pack", {
        pack: name,
        done_bytes: p.download_bytes * 0.38,
        total_bytes: p.download_bytes,
      });
      await new Promise((done) => setTimeout(done, 400));
      p.installed = true;
    },
    cancel_download: () => null,
    delete_pack: ({ pack: name }) => {
      packs.find((x) => x.pack === name)!.installed = false;
    },
    settings: () => settings,
    save_settings: ({ settings: s }) => {
      settings = s;
    },
    sunday_account_status: () => ({ signed_in: false, email: null }),
    deeplink_parse_import: () => ({
      path: "/opptak/preken.mp4",
      media_kind: "video",
      language: "no",
      context: "Preken om nåde.",
      glossary: ["kerygma"],
      service_id: null,
      church_id: null,
      return_to: "sundayrec",
    }),
    send_back: () => null,
    "plugin:app|version": () => "1.0.0",
    "plugin:dialog|open": ({ options }) =>
      options.directory ? "/Filmer/Ny mappe" : ["/opptak/ungdomskveld.mov"],
    "plugin:opener|reveal_item_in_dir": () => null,
    "plugin:updater|check": () =>
      setup.update
        ? { rid: 1, currentVersion: "1.0.0", rawJson: {}, ...setup.update }
        : null,
  };

  // ── What Tauri puts in the window ──
  const handlers = new Map<number, (x: unknown) => void>();
  const listeners = new Map<string, number[]>();
  let last = 0;
  function emit(event: string, payload: unknown) {
    for (const id of listeners.get(event) ?? [])
      handlers.get(id)?.({ event, id, payload });
  }
  const log: Obj[] = [];
  Object.assign(window, {
    calls: log,
    emit,
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
    __TAURI_INTERNALS__: {
      metadata: {
        currentWindow: { label: "main" },
        currentWebview: { label: "main", windowLabel: "main" },
      },
      transformCallback(f: (x: unknown) => void) {
        handlers.set(++last, f);
        return last;
      },
      unregisterCallback: (id: number) => handlers.delete(id),
      convertFileSrc: () => "/clip.webm",
      async invoke(cmd: string, args: Obj = {}) {
        if (cmd === "plugin:event|listen") {
          const ids = listeners.get(args.event) ?? [];
          listeners.set(args.event, [...ids, args.handler]);
          return args.handler;
        }
        if (cmd.startsWith("plugin:event|")) return null;
        log.push({ cmd, args });
        const code = setup.fail?.[cmd];
        if (code) throw { code, message: `${cmd} failed` };
        const f = commands[cmd];
        if (!f) throw { code: "internal", message: `no such command: ${cmd}` };
        // As over the real bridge: what comes out is a copy.
        const out = await f(structuredClone(args));
        return out instanceof ArrayBuffer ? out : structuredClone(out ?? null);
      },
    },
  });
}
