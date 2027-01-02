# Contributing to SundayEdit

SundayEdit makes captions on your own machine and asks about the words it is unsure of. It is part of [SundaySuite](https://sundaysuite.app) — a family of
open-source tools for churches and classrooms, built in Norway. It is free, actively
developed, and honestly unfinished. Contributions of every size are welcome, and you
do not need to be a developer to make one.

## The most valuable thing you can do

**Use it for something real and tell us what broke.** The app sends nothing home,
so when something fails we have no idea. A two-line bug report is a genuine contribution — open an issue here, or email
dev@sundaysuite.app if GitHub is not your thing.

## Ways in

- **Test & report** — use it on an ordinary Sunday or an ordinary Monday morning, and
  tell us where it stumbled.
- **Write code** — open an issue to say hello first, then send a pull request.
- **Language** — the interface is in Norwegian (Bokmål) and English only, and all of it
  is in one file, `src/lib/i18n.ts`, side by side. Better wording in either is very
  welcome and friendly territory for a first contribution. More interface languages were
  left out on purpose (see ADR-016 in `docs/DECISIONS.md`).
- **Design** — icons, layouts, the feel of a screen in a dark room.
- **Improve the docs** — the guides on sundaysuite.app are written for volunteers, not
  developers. If one confused you, that is a bug.
- **Tell us what your church or classroom actually needs** — this shapes the roadmap
  more than anything else on this list.

## Before you open a pull request

- For anything larger than a small fix, open an issue first so we do not duplicate work.
- Keep the change focused, and match the style of the code around it.
- Run `npm run check` and `npm run test:e2e`, and say in the PR what you tested by hand.

## Licence and trademarks

This repository is released under the [MIT Licence](LICENSE), and contributions are
accepted under that same licence. The "Sunday" names, the cross-and-gold mark and the
logos are trademarks and are **not** covered by it — see the
[Terms of Use](https://sundaysuite.app/legal/terms). In short: fork the code freely,
but give your fork its own name.

## Where to find us

- The suite: <https://sundaysuite.app>
- How to join in: <https://sundaysuite.app/build>
- Email: <dev@sundaysuite.app> — a real person reads every message, and answers it.
