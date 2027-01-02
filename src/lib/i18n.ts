/** Texts in Norwegian and English. `{n}` and the like are filled in by `t`. */
import { create } from "zustand";

export type Lang = "no" | "en";

const texts = {
  // Main menu and steps
  recordings: ["Opptak", "Recordings"],
  wordLists: ["Ordlister", "Word lists"],
  settings: ["Innstillinger", "Settings"],
  mainMenu: ["Hovedmeny", "Main menu"],
  steps: ["Steg", "Steps"],
  ask: ["Spør", "Questions"],
  fix: ["Rett", "Correct"],
  style: ["Stil", "Style"],
  export: ["Eksporter", "Export"],
  translate: ["Oversett", "Translate"],

  // Common
  cancel: ["Avbryt", "Cancel"],
  remove: ["Fjern", "Remove"],
  removeX: ["Fjern {x}", "Remove {x}"],
  delete: ["Slett", "Delete"],
  change: ["Endre", "Change"],
  save: ["Lagre", "Save"],
  close: ["Lukk", "Close"],
  undo: ["Angre", "Undo"],
  redo: ["Gjør om", "Redo"],
  tryAgain: ["Prøv igjen", "Try again"],
  done: ["Ferdig", "Done"],
  download: ["Last ned", "Download"],
  play: ["Spill av", "Play"],
  pause: ["Pause", "Pause"],
  notSaved: [
    "Endringene ble ikke lagret. {e}",
    "Your changes were not saved. {e}",
  ],
  no: ["Bokmål", "Norwegian Bokmål"],
  nn: ["Nynorsk", "Norwegian Nynorsk"],
  en: ["Engelsk", "English"],
  speakerN: ["Taler {n}", "Speaker {n}"],

  // Recordings
  titleNone: ["Opptak", "Recordings"],
  titleOne: [
    "Ett opptak har spørsmål til deg",
    "One recording has questions for you",
  ],
  titleMany: [
    "{n} opptak har spørsmål til deg",
    "{n} recordings have questions for you",
  ],
  addRecordings: ["Legg til opptak", "Add recordings"],
  showRecordings: ["Vis opptak", "Show recordings"],
  filterAll: ["Alle", "All"],
  filterYou: ["Venter på deg", "Waiting for you"],
  filterWork: ["Jobber nå", "Working now"],
  filterQueue: ["I kø", "In the queue"],
  filterDone: ["Ferdig", "Done"],
  nothingHere: ["Ingen opptak her nå.", "No recordings here right now."],
  nQuestions: [
    ["1 spørsmål", "{n} spørsmål"],
    ["1 question", "{n} questions"],
  ],
  answer: ["Svar", "Answer"],
  follow: ["Følg med", "Follow"],
  open: ["Åpne", "Open"],
  look: ["Se på", "Look"],
  goOn: ["Fortsett", "Continue"],
  ready: ["Klar", "Ready"],
  exported: ["Eksportert", "Exported"],
  paused: ["På pause", "Paused"],
  queueNext: ["Neste i køen", "Next in the queue"],
  queueNth: ["Nummer {n} i køen", "Number {n} in the queue"],
  stopped: ["Stoppet", "Stopped"],
  startHint: [
    "Gule streker i lydbølgen viser hvor du kan svare. Du kan slippe filer hvor som helst i vinduet.",
    "Yellow lines in the waveform show where there is a question. You can drop files anywhere in the window.",
  ],
  emptyTitle: [
    "Slipp det første opptaket ditt her",
    "Drop your first recording here",
  ],
  emptyText: [
    "Du får teksten tilbake med spørsmål om det som var vanskelig å høre.",
    "You get the text back, with questions about what was hard to hear.",
  ],
  chooseFiles: ["Velg filer", "Choose files"],
  dropNow: ["Slipp filene her", "Drop the files here"],
  removeTitle: ["Fjerne «{x}»?", "Remove “{x}”?"],
  removeText: [
    "Teksten og svarene dine blir slettet for godt. Selve opptaket på disken blir ikke rørt.",
    "The text and your answers are deleted for good. The recording on your disk is not touched.",
  ],
  importedTitle: [
    "«{x}» er hentet inn som en kopi",
    "“{x}” was brought in as a copy",
  ],
  importedEditing: [
    "Teksten, stilen og ordlista er med. Klipp og tidslinje fra den gamle utgaven følger ikke med. Den gamle fila er ikke endret.",
    "The text, style and word list came along. Clips and timeline from the old version did not. The old file is unchanged.",
  ],

  // New recording
  dropHere: ["Slipp video eller lyd her,", "Drop video or audio here,"],
  orChoose: ["eller velg filer", "or choose files"],
  recordingName: ["Navn på opptaket", "Name of the recording"],
  onlySound: ["bare lyd", "sound only"],
  whichLanguage: ["Hvilket språk snakkes?", "Which language is spoken?"],
  wordList: ["Ordliste", "Word list"],
  wordListHelp: [
    "Ord du har bekreftet, blir rettet av seg selv. Du blir ikke spurt om dem igjen.",
    "Words you have confirmed are corrected for you, and you are not asked about them again.",
  ],
  nWords: [
    ["1 ord", "{n} ord"],
    ["1 word", "{n} words"],
  ],
  noList: ["Ingen", "None"],
  myWords: ["Mine ord", "My words"],
  newListNamed: ["{x} (ny liste)", "{x} (new list)"],
  whatAbout: ["Hva handler det om?", "What is it about?"],
  whatAboutHelp: [
    "Valgfritt. Skriv gjerne navnene på dem som snakker.",
    "Optional. The names of those who speak are a great help.",
  ],
  splitSpeakers: ["Skill mellom dem som snakker", "Tell the speakers apart"],
  sameForAll: [
    "Valgene gjelder alle {n} filene. Du kan endre dem én og én i køen.",
    "These choices go for all {n} files. You can change them one by one in the queue.",
  ],
  startN: [
    ["Start 1 opptak", "Start {n} opptak"],
    ["Start 1 recording", "Start {n} recordings"],
  ],
  changeRecording: ["Endre «{x}»", "Change “{x}”"],
  needPack: [
    "Du mangler det som trengs for {lang}. Last det ned under Innstillinger ({size}).",
    "What is needed for {lang} is missing. Download it in Settings ({size}).",
  ],
  goToSettings: ["Gå til innstillinger", "Go to settings"],

  // Listening
  minutesLeft: [
    "Ferdig om ca. {n} min. Du kan gjøre andre ting imens.",
    "Done in about {n} min. You can do other things meanwhile.",
  ],
  minuteLeft: ["Ferdig om under ett minutt.", "Done in less than a minute."],
  listening: [
    "Du kan gjøre andre ting imens.",
    "You can do other things meanwhile.",
  ],
  isPaused: [
    "På pause. Det som er ferdig, er tatt vare på.",
    "Paused. What is done so far is kept.",
  ],
  isWaiting: ["Står i kø.", "Waiting in the queue."],
  backToRecordings: ["Tilbake til opptak", "Back to recordings"],
  firstListening: ["Første lytting", "First listening"],
  secondListening: ["Andre lytting", "Second listening"],
  waiting: ["Venter", "Waiting"],
  whatHappens: ["Dette skjer", "What happens"],
  stepFirst: ["Lytter første gang", "Listens once"],
  stepFirstText: [
    "Skriver ned alt som blir sagt",
    "Writes down everything said",
  ],
  stepSecond: ["Lytter en gang til", "Listens again"],
  stepSecondText: [
    "En annen modell hører etter. Der de er uenige, kan noe være feil",
    "Another model listens. Where they disagree, something may be wrong",
  ],
  stepSpeakers: ["Skiller stemmene", "Tells the voices apart"],
  stepSpeakersText: [
    "Finner ut hvem som snakker når",
    "Finds out who speaks when",
  ],
  stepQuestions: ["Lager spørsmål til deg", "Makes questions for you"],
  stepQuestionsText: [
    "Like tilfeller blir ett spørsmål",
    "Similar cases become one question",
  ],
  textSoFar: ["Teksten så langt", "The text so far"],
  textComes: ["Teksten kommer her etter hvert.", "The text will show up here."],

  // Things that go wrong
  err_models_missing: ["Modellene mangler", "The models are missing"],
  err_models_missing_text: [
    "Det som trengs for å tekste dette språket, er ikke lastet ned.",
    "What is needed to caption this language has not been downloaded.",
  ],
  err_video_missing: ["Finner ikke opptaket", "Cannot find the recording"],
  err_video_missing_text: [
    "{file} er flyttet eller har fått nytt navn.",
    "{file} was moved or renamed.",
  ],
  err_wrong_language: [
    "Dette høres ikke ut som {lang}",
    "This does not sound like {lang}",
  ],
  err_wrong_language_text: [
    "Bytt språk, ellers blir teksten full av feil.",
    "Switch language, or the text will be full of mistakes.",
  ],
  switchTo: ["Bytt til {lang}", "Switch to {lang}"],
  keepLanguage: ["Behold {lang}", "Keep {lang}"],
  err_disk_full: ["Ikke nok plass på disken", "Not enough disk space"],
  err_disk_full_text: [
    "Rydd litt, og prøv igjen. Det som er ferdig, er tatt vare på.",
    "Free some space and try again. What is done so far is kept.",
  ],
  err_no_speech: ["Fant ingen tale", "No speech found"],
  err_no_speech_text: [
    "Det er ikke lyd i fila, eller ingen snakker i den.",
    "The file has no sound, or nobody speaks in it.",
  ],
  err_network: ["Fikk ikke kontakt med nettet", "Could not reach the internet"],
  err_checksum: [
    "Filen ble skadet under nedlasting. Prøv igjen.",
    "The file was damaged while downloading. Try again.",
  ],
  err_schema_too_new: [
    "Fila er laget med en nyere utgave av SundayEdit",
    "The file was made with a newer version of SundayEdit",
  ],
  err_other: ["Noe gikk galt", "Something went wrong"],
  err_other_text: [
    "Det som er ferdig, er tatt vare på. Prøv igjen.",
    "What is done so far is kept. Try again.",
  ],
  findFile: ["Finn opptaket", "Find the recording"],
  useFound: ["Bruk den vi fant", "Use the one we found"],
  foundAt: ["Vi fant den her: {path}", "We found it here: {path}"],
  goOnWithout: ["Fortsett uten bilde", "Continue without the picture"],
  textIsSafe: ["Teksten din er trygg.", "Your text is safe."],
  noPicture: [
    "Bildet kan ikke spilles av her, bare lyden. Eksporten virker som vanlig.",
    "The picture cannot be played here, only the sound. Export works as usual.",
  ],

  // Questions
  q_word: ["Hvilket ord sier taleren?", "Which word is it?"],
  q_name: ["Hvordan skrives navnet?", "How is the name spelled?"],
  q_number: ["Hvilket tall sier taleren?", "Which number is it?"],
  q_speaker: ["Hvem er det som snakker?", "Who is speaking?"],
  q_unclear: ["Hva sier taleren her?", "What is said here?"],
  q_missing: ["Blir det sagt noe her?", "Is something said here?"],
  q_spelling: ["Hvordan skrives dette?", "How is this spelled?"],
  q_filled: ["Blir dette sagt her?", "Is this said here?"],
  k_word: ["Ord", "Word"],
  k_name: ["Navn", "Name"],
  k_number: ["Tall", "Number"],
  k_speaker: ["Taler", "Speaker"],
  k_unclear: ["Utydelig", "Unclear"],
  k_missing: ["Mangler", "Missing"],
  k_spelling: ["Skrivemåte", "Spelling"],
  k_filled: ["Satt inn", "Filled in"],
  own_word: ["Eller skriv det selv", "Or write it yourself"],
  own_name: ["Eller skriv navnet selv", "Or write the name yourself"],
  own_speaker: ["Skriv navnet", "Write the name"],
  useThis: ["Bruk dette", "Use this"],
  skip: ["Hopp over", "Skip"],
  hearAgain: ["Hør igjen", "Hear again"],
  playing: ["Spiller", "Playing"],
  nextPlace: ["Hør neste sted", "Hear the next place"],
  sourceList: ["ordliste", "word list"],
  sourceTopic: ["fra temaet", "from the topic"],
  sourceHeard: ["hørt", "heard"],
  nothingSaid: ["Ingenting blir sagt", "Nothing is said"],
  unknownVoice: ["Ukjent stemme", "Unknown voice"],
  questionNofM: ["Spørsmål {n} av {m}", "Question {n} of {m}"],
  nAnswered: ["{n} besvart", "{n} answered"],
  nSkipped: ["{n} hoppet over", "{n} skipped"],
  scopePlaces: [
    ["Brukt én gang.", "Brukt {n} ganger. Svaret gjelder alle stedene."],
    ["Used once.", "Used {n} times. Your answer goes for all of them."],
  ],
  scopeLines: [
    ["Stemmen har én linje.", "Stemmen har {n} linjer. Alle får navnet."],
    ["The voice has one line.", "The voice has {n} lines. All get the name."],
  ],
  rememberIn: ["Husk svaret i ordlista {x}", "Remember in the word list {x}"],
  undoAnswer: ["Angre forrige svar", "Undo the last answer"],
  allAnswered: ["Alle spørsmålene er besvart", "All questions are answered"],
  leftOne: ["Ett spørsmål står igjen", "One question is left"],
  leftMany: ["{n} spørsmål står igjen", "{n} questions are left"],
  leftText: [
    "De du hoppet over, er fortsatt gule i teksten.",
    "The ones you skipped are still yellow in the text.",
  ],
  allText: [
    "Les gjerne gjennom teksten før du eksporterer. Noe kan være feil uten at vi oppdaget det.",
    "Read through the text before you export. Some mistakes go unnoticed.",
  ],
  noQuestions: ["Ingen spørsmål denne gangen", "No questions this time"],
  noQuestionsText: [
    "De to lyttingene var enige om det meste. Les likevel gjennom teksten før du deler den.",
    "The two listenings mostly agreed. Still, read through the text before you share it.",
  ],
  readThrough: ["Les gjennom teksten", "Read through the text"],
  showMore: [
    ["Vis 1 spørsmål til", "Vis {n} spørsmål til"],
    ["Show 1 more question", "Show {n} more questions"],
  ],
  goToStyle: ["Gå til stil", "Go to style"],
  notAnswered: ["Ikke besvart", "Not answered"],
  nPlaces: [
    ["1 sted", "{n} steder"],
    ["1 place", "{n} places"],
  ],
  nLines: [
    ["1 linje", "{n} linjer"],
    ["1 line", "{n} lines"],
  ],

  // Correcting
  lineN: ["Linje {n}", "Line {n}"],
  selectedLine: ["Valgt linje", "Selected line"],
  whoSpeaks: ["Hvem snakker", "Who speaks"],
  nobody: ["Ingen valgt", "Nobody chosen"],
  newPerson: ["Ny person …", "New person …"],
  renameX: ["Endre navnet «{x}» …", "Rename “{x}” …"],
  personName: ["Navn på personen", "Name of the person"],
  text: ["Tekst", "Text"],
  charsPerSecond: ["Tegn i sekundet", "Characters a second"],
  easyToRead: ["Lett å lese", "Easy to read"],
  tooFast: ["For raskt å lese", "Too fast to read"],
  splitLine: ["Del i to", "Split in two"],
  mergeNext: ["Slå sammen med neste", "Join with the next"],
  showLines: ["Vis linjer", "Show lines"],
  allLines: ["Alle linjer", "All lines"],
  unsure: ["Usikre", "Unsure"],
  fast: ["For raske", "Too fast"],
  find: ["Finn", "Find"],
  replaceWith: ["Bytt med", "Replace with"],
  replaceAll: ["Bytt alle", "Replace all"],
  start: ["Start", "Start"],
  end: ["Slutt", "End"],
  speaker: ["Taler", "Speaker"],
  cpsShort: ["Tegn i sek.", "Chars/s"],
  noLines: ["Ingen linjer å rette her.", "No lines to correct here."],
  noHits: ["Fant ikke «{x}».", "Could not find “{x}”."],
  goToLineAt: ["Gå til linja klokka {t}", "Go to the line at {t}"],
  startOfLine: ["Start på linja", "Start of the line"],
  endOfLine: ["Slutt på linja", "End of the line"],
  keepAsIs: ["La stå", "Keep it"],
  goesForAll: [
    ["", "Gjelder alle {n} stedene."],
    ["", "Goes for all {n} places."],
  ],
  splitWhere: [
    "Sett markøren i teksten der linja skal deles.",
    "Put the cursor in the text where the line should split.",
  ],
  underlinedMeans: [
    "Ord med gul strek under er litt usikre. Klikk på et gult ord for å se hva det kan være. Stiplet strek betyr at ordene er satt inn: klikk for å ta dem ut.",
    "Words underlined in yellow are slightly unsure. Click a yellow word to see what it could be. A dashed line means the words were filled in: click to take them out.",
  ],
  filledIn: [
    "Satt inn fra den andre lyttingen",
    "Filled in from the second listening",
  ],
  filledWhy: [
    "Den første lyttingen hoppet over dette. Ordene er satt inn fra den andre.",
    "The first listening skipped this. The words were filled in from the second.",
  ],
  takeOut: ["Ta ut", "Take out"],

  // Style
  styleTitle: ["Slik ser tekstingen ut", "How the captions look"],
  look_box: ["Boks", "Box"],
  look_shadow: ["Skygge", "Shadow"],
  look_teletext: ["Tekst-TV", "Teletext"],
  look_large: ["Stor og tydelig", "Large and clear"],
  lookLabel: ["Uttrykk", "Look"],
  size: ["Størrelse", "Size"],
  small: ["Liten", "Small"],
  medium: ["Middels", "Medium"],
  large: ["Stor", "Large"],
  place: ["Plassering i bildet", "Place in the picture"],
  v_top: ["oppe", "top"],
  v_middle: ["midt på", "middle"],
  v_bottom: ["nede", "bottom"],
  h_left: ["til venstre", "left"],
  h_center: ["i midten", "centre"],
  h_right: ["til høyre", "right"],
  highlightWord: ["Uthev ordet som blir sagt", "Highlight the word being said"],
  speakerColors: ["Egen farge på hver taler", "A colour for each speaker"],
  seeCaptionsOf: ["Se tekstingen til", "Show the captions of"],
  goToExport: ["Gå til eksport", "Go to export"],
  saveAsDefault: ["Lagre som fast stil", "Use for new recordings"],
  savedAsDefault: ["Brukes på nye opptak", "Used for new recordings"],
  previewAlt: [
    "Slik blir bildet i den ferdige videoen",
    "How the finished video will look",
  ],

  // Translation
  translationTo: ["Oversettelse til {lang}", "Translation into {lang}"],
  translationText: [
    "Oversatt på maskinen din. Den kan bomme på uttrykk og ordspill, så les gjennom før du deler den.",
    "Translated on your computer. It can miss idioms and wordplay, so read it through before you share it.",
  ],
  translateInto: ["Oversett til", "Translate into"],
  translateNow: ["Oversett", "Translate"],
  translateAgain: ["Oversett på nytt", "Translate again"],
  translateRest: [
    ["Oversett 1 linje", "Oversett {n} linjer"],
    ["Translate 1 line", "Translate {n} lines"],
  ],
  translateAgainText: [
    "Alt du har rettet i oversettelsen, blir borte.",
    "Everything you have corrected in the translation is lost.",
  ],
  translatingN: [
    "Oversetter. {n} av {m} linjer",
    "Translating. {n} of {m} lines",
  ],
  startingModel: ["Gjør klar oversetteren", "Getting the translator ready"],
  translated: ["Oversatt", "Translated"],
  outdated: ["Endret etterpå", "Changed since"],
  missing: ["Mangler", "Missing"],
  status: ["Status", "Status"],
  needTranslator: [
    "Oversettelse er en egen nedlasting på {size}.",
    "Translation is a separate download of {size}.",
  ],
  queueWaits: [
    "Opptakene i køen venter så lenge.",
    "The recordings in the queue wait meanwhile.",
  ],

  // Export
  whatDoYouNeed: ["Hva trenger du?", "What do you need?"],
  f_srt: [
    "Undertekster til YouTube og Facebook",
    "Subtitles for YouTube and Facebook",
  ],
  f_srt_text: [
    "Egen fil du laster opp sammen med videoen",
    "A file you upload together with the video",
  ],
  f_mp4: [
    "Video med teksting i bildet",
    "Video with the captions in the picture",
  ],
  f_mp4_text: [
    "Ferdig å dele. Alle ser tekstingen",
    "Ready to share. Everyone sees the captions",
  ],
  f_vtt: ["Undertekster til nettside", "Subtitles for a website"],
  f_vtt_text: [
    "For videospillere på egen nettside",
    "For video players on your own site",
  ],
  f_ass: ["Undertekster med stil", "Subtitles with style"],
  f_ass_text: ["Tar med farger og plassering", "Keeps colours and placement"],
  f_docx: ["Word-dokument", "Word document"],
  f_docx_text: [
    "Hele teksten med navn på dem som snakker",
    "The whole text with the names of those who speak",
  ],
  f_txt: ["Ren tekst", "Plain text"],
  f_txt_text: ["Bare ordene", "Just the words"],
  wordsUnsure: [
    ["1 sted er fortsatt usikkert", "{n} steder er fortsatt usikre"],
    ["1 place is still unsure", "{n} places are still unsure"],
  ],
  linesFast: [
    ["1 linje går for fort", "{n} linjer går for fort"],
    ["1 line is too fast", "{n} lines are too fast"],
  ],
  linesLong: [
    [
      "1 tekst får mer enn 42 tegn på en linje i SRT og VTT",
      "{n} tekster får mer enn 42 tegn på en linje i SRT og VTT",
    ],
    [
      "1 caption gets more than 42 characters on a line in SRT and VTT",
      "{n} captions get more than 42 characters on a line in SRT and VTT",
    ],
  ],
  lookFirst: ["Se på dem først", "Look at them first"],
  language: ["Språk", "Language"],
  allLanguages: ["Alle, i hver sin fil", "All, one file each"],
  translationHoles: [
    "Oversettelsen til {lang} mangler {n} linjer. De blir stående uten tekst.",
    "The translation into {lang} is missing {n} lines. They will have no text.",
  ],
  fileName: ["Filnavn", "File name"],
  savedIn: ["Lagres i", "Saved in"],
  changeFolder: ["Bytt mappe", "Change folder"],
  videoQuality: ["Videokvalitet", "Video quality"],
  likeOriginal: ["Som originalen", "Like the original"],
  smaller: ["Mindre fil, til deling", "Smaller file, for sharing"],
  originalSafe: [
    "Videoen lages på nytt med tekstingen i bildet. Originalen blir ikke endret.",
    "A new video is made with the captions in the picture. The original is not changed.",
  ],
  exportN: [
    ["Eksporter 1 fil", "Eksporter {n} filer"],
    ["Export 1 file", "Export {n} files"],
  ],
  chooseOne: ["Velg minst én fil", "Choose at least one file"],
  saved: ["Lagret", "Saved"],
  savedN: [
    ["1 fil er lagret.", "{n} filer er lagret."],
    ["1 file is saved.", "{n} files are saved."],
  ],
  showInFolder: ["Vis i mappa", "Show in the folder"],
  exporting: ["Lager {x}", "Making {x}"],
  replaceTitle: ["Erstatte filene?", "Replace the files?"],
  replaceText: [
    "Disse finnes fra før og blir erstattet:",
    "These are already there and will be replaced:",
  ],
  replace: ["Erstatt", "Replace"],
  sendBack: ["Send tilbake til {x}", "Send back to {x}"],

  // Word lists
  newList: ["Ny ordliste", "New word list"],
  listName: ["Navn på lista", "Name of the list"],
  rename: ["Gi nytt navn", "Rename"],
  newSuggestions: [
    ["Ett nytt forslag", "{n} nye forslag"],
    ["One new suggestion", "{n} new suggestions"],
  ],
  suggestionsText: [
    "Dette har du svart i et opptak. Bekreft, så retter SundayEdit det av seg selv neste gang.",
    "You answered this in a recording. Confirm it, and SundayEdit corrects it for you next time.",
  ],
  confirmed: ["Bekreftet", "Confirmed"],
  confirm: ["Bekreft", "Confirm"],
  reject: ["Avvis", "Reject"],
  searchList: ["Søk i lista", "Search the list"],
  addWord: ["Legg til ord", "Add a word"],
  written: ["Skrives slik", "Written like this"],
  soundsLike: ["Høres ofte som", "Often heard as"],
  soundsLikeHelp: ["Skill med komma", "Separate with commas"],
  used: ["Brukt", "Used"],
  usedN: ["{n} opptak", "{n} recordings"],
  action: ["Handling", "Action"],
  emptyList: [
    "Lista er tom. Ord du svarer på, kommer hit når du velger å huske dem.",
    "The list is empty. Words you answer come here when you choose to remember them.",
  ],
  noLists: [
    "En ordliste husker navn og ord som er vanskelige å høre. Lag én for hver sammenheng, for eksempel menigheten eller podkasten.",
    "A word list remembers names and words that are hard to hear. Make one for each setting, such as your church or your podcast.",
  ],
  deleteList: ["Slett lista", "Delete the list"],
  deleteListTitle: ["Slette ordlista «{x}»?", "Delete the word list “{x}”?"],
  deleteListText: [
    "Alle ordene i den blir slettet for godt. Tekster du har laget, blir ikke endret.",
    "All its words are deleted for good. Texts you have made are not changed.",
  ],

  // Models, first time
  welcomeTitle: [
    "Alt skjer på denne maskinen",
    "Everything happens on this computer",
  ],
  welcomeText: [
    "Derfor må du laste ned det som trengs én gang. Etterpå virker SundayEdit uten nett, og opptakene dine blir aldri sendt noe sted.",
    "That is why you download what is needed once. After that SundayEdit works offline, and your recordings are never sent anywhere.",
  ],
  whatWillYouCaption: ["Hva skal du tekste?", "What will you caption?"],
  pack_norwegian: ["Norsk", "Norwegian"],
  pack_norwegian_text: [
    "Bokmål og nynorsk. To modeller som lytter hver for seg",
    "Bokmål and Nynorsk. Two models that listen separately",
  ],
  pack_english: ["Engelsk", "English"],
  pack_english_text: [
    "To modeller som lytter hver for seg",
    "Two models that listen separately",
  ],
  pack_speakers: ["Hvem som snakker", "Who is speaking"],
  pack_speakers_text: [
    "Skiller stemmene fra hverandre",
    "Tells the voices apart",
  ],
  pack_translation: ["Oversettelse", "Translation"],
  pack_translation_text: [
    "Mellom norsk og engelsk. Trenger 16 GB minne. Kan lastes ned senere",
    "Between Norwegian and English. Needs 16 GB of memory. Can wait",
  ],
  total: ["Til sammen {x}", "{x} in total"],
  nFree: ["{x} ledig", "{x} free"],
  tooLittle: [
    "Du har {x} ledig. Det er for lite.",
    "You have {x} free. That is too little.",
  ],
  fetching: [
    "Henter {x}. Avbryter du, fortsetter den der den slapp.",
    "Fetching {x}. If you stop, it goes on from there next time.",
  ],
  chooseMeanwhile: ["Velg opptak imens", "Choose recordings meanwhile"],
  getStarted: ["Kom i gang", "Get started"],

  // Settings
  languagesAndModels: ["Språk og modeller", "Languages and models"],
  onThisComputer: [
    "Dette ligger på maskinen din og bruker {x}.",
    "This is on your computer and takes {x}.",
  ],
  installed: ["Installert", "Installed"],
  deletePackTitle: ["Slette «{x}»?", "Delete “{x}”?"],
  deletePackText: [
    "Du kan laste det ned igjen når du vil. Tekstene dine blir ikke rørt.",
    "You can download it again at any time. Your texts are not touched.",
  ],
  questions: ["Spørsmål", "Questions"],
  firstRound: ["Antall i første runde", "How many in the first round"],
  upTo: ["Opptil {n}", "Up to {n}"],
  all: ["Alle", "All"],
  autoplay: [
    "Spill av lydbiten når et spørsmål vises",
    "Play the clip when a question comes up",
  ],
  theApp: ["Programmet", "The app"],
  menuLanguage: ["Språk i menyene", "Language in the menus"],
  checkUpdate: ["Se etter ny versjon", "Check for updates"],
  newest: ["Nyeste versjon", "Newest version"],
  version: ["Versjon {x}", "Version {x}"],
  updateFound: ["Versjon {x} er klar", "Version {x} is ready"],
  updateFailed: [
    "Fikk ikke sjekket. Er du på nett?",
    "Could not check. Are you online?",
  ],
  updateNow: ["Installer og start på nytt", "Install and restart"],
  updateInstalling: ["Installerer …", "Installing …"],
  updateWaits: [
    "Kan installeres når arbeidet er ferdig.",
    "Can be installed when the work is done.",
  ],
  later: ["Senere", "Later"],
  colorsMean: ["Dette betyr fargene", "What the colours mean"],
  yellow: ["Gult", "Yellow"],
  yellowText: [
    "AI-en er i tvil og trenger deg",
    "The AI is unsure and needs you",
  ],
  green: ["Grønt", "Green"],
  greenText: ["Ferdig eller bekreftet", "Finished or confirmed"],
  blue: ["Blått", "Blue"],
  blueText: ["Maskinen jobber", "The machine is working"],
  red: ["Rødt", "Red"],
  redText: [
    "Noe er feil, går for fort eller blir slettet",
    "Wrong, too fast, or about to be deleted",
  ],
  letterColor: ["Farge med bokstav", "Colour with a letter"],
  letterColorText: [
    "Hver taler har sin egen farge hele veien",
    "Each speaker keeps the same colour throughout",
  ],
  grey: ["Grått", "Grey"],
  greyText: ["Venter på tur", "Waiting its turn"],
  account: ["Sunday-konto", "Sunday account"],
  signedInAs: ["Logget inn som {x}", "Signed in as {x}"],
  notSignedIn: [
    "Ikke logget inn. Du trenger ikke konto for å bruke SundayEdit.",
    "Not signed in. You do not need an account to use SundayEdit.",
  ],
  signOut: ["Logg ut", "Sign out"],
  about: ["Om", "About"],
  aboutText: [
    "SundayEdit bygger på disse modellene:",
    "SundayEdit is built on these models:",
  ],
  by: ["{x} fra {y} ({z})", "{x} from {y} ({z})"],
} as const satisfies Record<
  string,
  | readonly [string, string]
  | readonly [readonly [string, string], readonly [string, string]]
>;

export type Key = keyof typeof texts;
type Values = Record<string, string | number>;

export const useLang = create<{ lang: Lang }>(() => ({ lang: "no" }));

export function setLang(lang: Lang) {
  useLang.setState({ lang });
  document.documentElement.lang = lang === "no" ? "nb" : "en";
}

/** The text for `key`. Texts with a singular and a plural choose by `n`. */
export function translate(lang: Lang, key: Key, values: Values = {}): string {
  const entry = texts[key][lang === "no" ? 0 : 1];
  const text =
    typeof entry === "string" ? entry : entry[values.n === 1 ? 0 : 1];
  return text.replace(/\{(\w+)\}/g, (all, name: string) =>
    name in values ? String(values[name]) : all,
  );
}

export type T = (key: Key, values?: Values) => string;

export function useT(): T {
  const lang = useLang((s) => s.lang);
  return (key, values) => translate(lang, key, values);
}

export const t: T = (key, values) =>
  translate(useLang.getState().lang, key, values);

export const allKeys = Object.keys(texts) as Key[];
