<p align="center"><img src="assets/calcifer.png" width="120" alt="Calcifer"></p>

<h1 align="center">Calcifer · 캘시퍼</h1>

<p align="center">A calm desktop workspace for people who have never opened a terminal, built on Claude Code and Codex.<br>
Pick a folder, say what you want in plain words, check the plan, and decide whether anything changes.</p>

<p align="center"><b>English</b> · <a href="README.ko.md">한국어</a></p>

<p align="center">
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Moru-mac-apple-silicon.dmg"><b>⬇ Download for Mac (Apple silicon)</b></a> ·
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Moru-mac-intel.dmg"><b>⬇ Download for Mac (Intel)</b></a><br>
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Moru-windows.zip"><b>⬇ Download for Windows</b></a><br>
  <sub>Mac: signed and notarized · Windows: not code-signed yet · <a href="https://github.com/ESeungJun/calcifer/releases">All releases</a></sub>
</p>

<p align="center"><img src="docs/images/hero.png" width="100%" alt="Calcifer: a request to polish the café introduction, and a change plan that lists the check commands it wants to run and waits for approval"></p>

---

AI coding tools can already build a small web page or automate a weekly spreadsheet chore.
The hard part for most people is everything around the request: the terminal, the model names,
not knowing which folder will be touched, and setup steps like "add this MCP server to your config".

Calcifer keeps the familiar layout of AI coding workspaces (conversations on the left, the work in the middle,
the input and model picker at the bottom) and spends its effort on one thing: making each step easy for someone who is not a developer.
The app speaks Korean, because that is who it is for first.

## How it works

1. Install and sign in to Claude Code or Codex CLI once. Calcifer uses the account you already have.
2. Start a new conversation and pick a folder you trust. An empty folder is a good first choice.
3. Ask a question ("Which tool should I use for a café menu page?") or a request ("Make a menu web page in this folder").
4. Calcifer shows the change plan and the folder first. Nothing in your files changes until you press **Start changes**.
5. When it is done, see which files were created or changed, open them, and undo the ones you don't want.

## Features

**One input box** — No modes to choose. Vague requests come back as questions, and technical choices come with one recommendation and a reason.

**Approve before changes** — Questions only read. Writing files, and any connected service that changes or sends things, waits for your approval of the plan.

**Undo what you pick** — After each change you get a summary and the changed files. Revert all of them or only some, and your own edits stay.

**Connect tools by pasting** — Copy the setup a site gives you (JSON, an `npx …` command or an address), paste it, and fill in only the key. Calcifer tries the connection before saving and shows what it can do.

<p align="center"><img src="docs/images/connect.png" width="720" alt="Settings, Tool connections: a box to paste a setup, a Notion connection with three tools, and a Google Drive connection with only the key left to fill in"></p>

**Check skills and agents** — See the skills and agents Claude Code already has, with plain-language notes on what might stop the AI from using them. Describe something you want to make, and Calcifer suggests whether it should be a skill, an agent, a tool connection or an automation script.

<p align="center"><img src="docs/images/skills.png" width="720" alt="Settings, Skills and agents: a box to describe what to make, and two skills and an agent with a note on the one missing a description"></p>

**Gets to know you** — Say "keep explanations short from now on" and Calcifer remembers it for the next requests. See, edit, delete or turn off memories in Settings. They stay on this computer and go only to the AI service you chose.

<p align="center"><img src="docs/images/memory.png" width="720" alt="Settings, Memory: the memory switch and two remembered preferences you can edit or delete"></p>

**Share only the result** — Zip just the files you choose. Conversations and personal settings are left out by default.

## Install

| | |
|---|---|
| Mac | Open the dmg and drag Calcifer into Applications. Apple silicon (M1–M4) or Intel: check  menu → About This Mac. |
| Windows | Unzip and install with `Moru-setup.exe`. It is not signed yet, so if SmartScreen stops it, click **More info → Run anyway**. |

You need Claude Code or Codex CLI installed and signed in. Calcifer does not create AI accounts or install the CLI for you.
Development requests call the AI several times, so they use your plan's quota or cost money.
Back up important files before you start: stopping a run does not undo files that were already changed.

## Built with

The engine is Rust, the window is Tauri 2, and the screens are Svelte 5 + TypeScript. Mac builds are signed and notarized in GitHub Actions. Conversation history from 1.x (Python) opens as is in 2.0.

Built together with Claude Code.

## Development

You need Rust (stable), Node 24 and pnpm.

```sh
pnpm install
pnpm tauri dev          # development window
cargo test --workspace  # engine tests
pnpm test && pnpm check # screen tests and type check
```

Build on each OS separately. Signed releases follow [docs/배포.md](docs/배포.md).
Project docs (Korean): [contributing](AGENTS.md) · [product goals](docs/기획서.md) · [structure](docs/설계서.md) · [handoff notes](docs/HANDOFF.md).

## Branches

`main` is the integration branch. Work happens on short `feat/` `fix/` `docs/` `chore/` branches and is squash-merged through pull requests. Releases are tagged `vX.Y.Z`.
