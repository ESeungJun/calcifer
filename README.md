<p align="center"><img src="assets/calcifer.png" width="120" alt="Calcifer"></p>

<h1 align="center">Calcifer · 캘시퍼</h1>

<p align="center">An AI workspace you use by talking, no coding knowledge needed.<br>
Say what you want in your own words. It explains what it will do and how, then does what you choose.</p>

<p align="center">
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Calcifer-mac-apple-silicon.dmg"><b>⬇ Download for Mac (Apple silicon)</b></a> ·
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Calcifer-mac-intel.dmg"><b>⬇ Download for Mac (Intel)</b></a> ·
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Calcifer-windows.zip"><b>⬇ Download for Windows</b></a><br>
  <sub>Mac: signed and notarized · Windows: not code-signed yet · <a href="https://github.com/ESeungJun/calcifer/releases">All releases</a></sub>
</p>

<p align="center"><b>English</b> · <a href="README.ko.md">한국어</a></p>

<p align="center"><a href="docs/video/demo.mp4"><img src="docs/images/demo.gif" width="100%" alt="Asking to add a winter menu to a website: the change plan and the file to delete come first, you choose by number, the work runs, and then only the changed parts are listed one per line"></a><br>
<sub>▶ <a href="docs/video/demo.mp4">Watch the full-quality video (MP4, 10s)</a></sub></p>

---

AI can already build a small website or take over a weekly spreadsheet chore.
But the moment you try it, you run into words like terminal, model, commit and permission. And when you can't tell what is happening, it is hard to hand over your own files.

Calcifer is made so you don't need to know those words. Write what you want the way you would message a colleague. It explains in plain language what it will do and how, and then does what you choose. Claude Code, Codex and Gemini CLI do the work underneath, so you don't give up what they can do.

## Why Calcifer

**It was made first for people who are not developers.**
If you work in planning, design or marketing, or run a shop, you can start with a conversation instead of a manual.

### 1. Just ask in your own words

Write "Make a menu page for my café" and that's it. There are no commands to memorize and no mode to pick first. If you are not sure how to ask, a rough sentence is fine. The AI offers options, and answering by number settles what you want.

### 2. It tells you what it is doing, in plain language

- **Before it starts**: A plan explains what will be made, changed and deleted. Read it and choose by number.
- **While it works**: You see which step it is on and what it is doing right now.
- **When it is done**: You see the changed text, like `$3.80 → $4.00`, instead of code.

If an answer is hard to follow, switch the tone to "Simple". It explains things as if to a beginner and adds the meaning of technical terms.

### 3. It helps with the setup too

Installing and signing in to an AI happens with buttons in the app. When you connect a service like Notion, the AI tells you which screen to open and what to press, one step at a time. When something goes wrong, it says what happened and what to do next.

### 4. You can hand things over without being an expert

Deleting files, running commands and sending things through connected services are asked first, even if you switch to "Trust". If you don't like a result, undo just that file. Calcifer copies the folder before a change, so you don't need to know git.

**Learn it once, and it stays the same when you change AI.** Asking, checking and undoing work the same way with Claude Code, Codex and Gemini CLI. If one of them runs out of usage, switch to another and carry on with the same conversation.

## How it works

1. Open the app and pick an AI. If it isn't installed or signed in, the app walks you through it.
2. Pick a folder. An empty folder is a good first choice.
3. Type something like "Make a menu page for my café" and press Enter (Shift+Enter for a new line).
4. Read the change plan and choose by number. You can also ask for a different plan.
5. See what changed, open the result, and undo only the files you don't want.

## Features

### Getting started

- **No terminal**: Installing and signing in to the AI happens with buttons in the app. Installers come from the official sources, and anything you already have is used as is.
- **Separate accounts**: Keep a work and a personal account, and choose one in the message box.
- **History on your computer**: There is no Calcifer server. Conversations and memories are stored on this computer, and only your request and the file contents it needs go to the AI service you chose.

### Handing over work

- **One input box**: You don't choose between asking and doing. When a request is vague, the AI offers options and you answer by number.
- **Files and pictures**: Drop in photos, Excel and Word files. Tables and spreadsheets open right in the app.
- **Several jobs at once**: Conversations in different folders run together, and ones in the same folder take turns. You can also line up the next request.
- **Several versions**: Run the same request in separate copies of the folder and keep the one you like.
- **Schedules**: Send a read-only request at set times.

### Making it yours

- **Memory**: Say "keep explanations short from now on" and it will. See, edit or turn off memories in Settings.
- **Folder instructions**: Write down the rules each folder should follow.
- **Skills and agents**: Check the skills you already have, or describe what you want to do and get a suggestion for what to make.
- **Language**: Korean or English.

### Connecting to the outside

- **Tool connections**: The AI guides you step by step through Notion, GitHub and Linear. For other tools, paste the setup the site gives you. For each tool, choose use freely, only after I confirm, or block.

<p align="center"><img src="docs/images/connect.png" width="760" alt="Connected tools in Settings: cards for Notion, GitHub and Linear, and the list of tools already connected"></p>

- **On your phone**: Scan a QR code, then read answers and respond to plans in your phone's browser on the same Wi-Fi. Things like deleting files can only be allowed on the computer. Don't turn it on when you share the Wi-Fi with people you don't know.
- **Telegram**: Hand over work and get answers while you are out. In this mode the AI only reads the folder.

<p align="center"><img src="docs/images/phone.png" width="520" alt="A phone browser showing the conversation list, and a change plan with two buttons: change files only, or leave as is (screens in Korean)"></p>

- **Continue earlier conversations**: Pick up Code conversations from the Claude desktop app as a copy. The original stays as it was.
- **History and pull requests**: When you do need git and GitHub, save, go back and open pull requests with buttons.
- **Share the result**: Zip only the files you choose, or export a conversation as a PDF or web page.

## How it differs from other tools

These are all good tools, and many of them can do the same work. They differ in who they were made for first. Calcifer is made so that someone who doesn't know developer terms can finish the job by reading an explanation and choosing. The table is based on each tool's official documentation as of December 24, 2026.

<table>
<tr><th width="13%"></th><th width="25%">Calcifer</th><th width="22%">Claude desktop (Code tab)</th><th width="20%">ChatGPT desktop (Codex)</th><th width="20%">Orca</th></tr>
<tr><th align="left">AI</th><td>Claude Code, Codex, Gemini CLI</td><td>Claude</td><td>Codex</td><td>About 40 AI CLIs that run in a terminal</td></tr>
<tr><th align="left">Before changes</th><td>Shows the whole plan first by default. Deleting, commands and connected tools need a separate yes</td><td>You pick a permission mode. Manual asks before each edit, Plan proposes a plan first</td><td>By default asks only about things that look risky</td><td>You pick Manual, Auto or Yolo</td></tr>
<tr><th align="left">What changed</th><td>Only the changed text, one line each, with a line view if you want it</td><td>Line diff, with comments on lines</td><td>Opens documents, spreadsheets and images in the app</td><td>Line diff, with notes on lines</td></tr>
<tr><th align="left">Folders without git</th><td>Viewing changes and undoing by file both work</td><td>Can be opened. Branches and worktrees need git</td><td>Can be opened. Worktrees need git</td><td>Can be opened. Built around worktrees</td></tr>
<tr><th align="left">Undo</th><td>File by file, without git, including files changed by commands</td><td>Not described in the Code tab docs. Claude Code in the terminal goes back to an earlier point, only for files changed with its edit tools</td><td>By file or by part of a file. Needs a Git repository</td><td>Pick a point in the conversation and restore the whole workspace (when a snapshot exists)</td></tr>
<tr><th align="left">Phone</th><td>Browser on the same Wi-Fi, Telegram (read only)</td><td>Continue with Remote Control</td><td>Start, review and approve in the app</td><td>Its own app (beta)</td></tr>
</table>

**Claude Cowork** also works on files in a folder without a terminal, and asks before permanently deleting. It uses Claude on a paid Claude plan. With Calcifer you can choose your AI, check a plain-language plan before changes, and undo by file.

**When another tool fits better**

- If you only use Claude and plan to stay with it, use the Claude app.
- If you want to do everything from your phone while you are out, use the Claude or ChatGPT app.
- If you are a developer running agents side by side on several branches, use Orca.
- If you are on Linux, choose Claude desktop (beta), ChatGPT desktop or Orca. Calcifer supports only Mac and Windows.

## Install

| | |
|---|---|
| Mac | Open the dmg and drag Calcifer into Applications. To see whether you have Apple silicon or Intel, open the Apple menu → About This Mac. |
| Windows | Unzip and install with `Calcifer-setup.exe`. It is not signed yet, so if SmartScreen stops it, click **More info → Run anyway**. |

**If you were using Moru 2.0 or 1.x**, please download and install it from the links above this time. The app is now called Calcifer, and your conversations carry over. From the next version on, it updates inside the app.

**Before you start**

- You need an account with the AI service. Usage and cost go to that account, and requests that change files call the AI several times.
- If a folder is over 200 MB or 5,000 files, Calcifer can't copy it and the change can't be undone. It tells you before changing anything. Keep a separate backup of important files.
- Things already sent through a connected service can't be taken back.
- This is a personal project. It is not affiliated with Anthropic, OpenAI or Google.

## Built with

The engine is Rust, the window is Tauri 2, and the screens are Svelte 5 and TypeScript. Mac builds are signed and notarized in GitHub Actions.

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
New here? Start with the [architecture overview](docs/구현도.md). Project docs (Korean): [contributing](AGENTS.md) · [product goals](docs/기획서.md) · [structure](docs/설계서.md) · [handoff notes](docs/HANDOFF.md)

## Branches

`main` is the integration branch. Work happens on short `feat/` `fix/` `docs/` `chore/` branches and is squash-merged through pull requests. Releases are tagged `vX.Y.Z`.
