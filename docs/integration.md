# Hand-off from other Sunday apps

Another Sunday app can send a recording here to be captioned, and get the captions back. Nobody needs another app to use SundayEdit.

## In

```text
sundayedit://import
  ?path=<absolute path to the recording, required>
  &language=<no, nn or en>
  &context=<free text about the recording>
  &glossary=<terms, separated by commas>
  &returnTo=<the sender's own scheme, e.g. sundayrec>
```

Values are percent-encoded, and `+` counts as a space. `lang` and `return_to` work too. Unknown keys are ignored.

The app opens _Add recordings_ with the file, language and text filled in. Nothing starts until the user presses the button. `context` and `glossary` both end up in _What is it about?_: names there are listened for, but they are not confirmed words, so nothing is corrected by itself.

## Back

When a recording that came with `returnTo` is exported as SRT or VTT, the app opens

```text
<returnTo>://captions?path=<captions file>&recording=<the original recording>
```

Only schemes that begin with `sunday` are opened, so a link cannot make SundayEdit start other programs. The file is saved whether or not anyone answers.

## In the code

`services/deeplink.rs` (reading and writing links, pure), `commands/deeplink.rs`, and `fromLink` in `src/lib/app.ts`.

Links reach the app only when it is installed, not in development. The round trip has not been tried with a released SundayRec.
