<div align="center">

<img src="app/src-tauri/icons/128x128@2x.png" width="112" alt="The SnipScrub logo: the corners of a screenshot's selection, and one line of the text in it is blacked out">

# SnipScrub

**Automatic screenshot redaction for Windows**

Finds passwords, API keys and personal data in your screenshots,<br>and covers them before you paste. Everything happens on your PC.

[![Latest release](https://img.shields.io/github/v/release/Mian-M-Jahanzaib/snipscrub?label=release&color=FFC92B)](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest)
[![Checks](https://github.com/Mian-M-Jahanzaib/snipscrub/actions/workflows/checks.yml/badge.svg?branch=main)](https://github.com/Mian-M-Jahanzaib/snipscrub/actions/workflows/checks.yml)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)](docs/guide.md#install-it)
[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)

[<img src="docs/pictures/download.svg" width="312" alt="Download for Windows">](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest/download/SnipScrub-Setup.exe)

[Results](#results) · [How it works](#how-it-works) · [Guide](docs/guide.md) · [Roadmap](#status-and-roadmap) · [Contributing](#contributing)

</div>

![A screenshot is taken of a settings file full of keys. A small notice says "SnipScrub hid 6 things". The picture that's pasted into a chat has solid boxes over all of them.](docs/pictures/demo.gif)

**SnipScrub is a free, open source Windows app that redacts sensitive information in screenshots automatically.** It checks the screenshots you copy for passwords, API keys, tokens, email addresses, card numbers and other private data. What it finds is covered by solid boxes by the time you paste.

## The problem

A screenshot is the quickest way to report a bug, ask for help or show your work. It also shows everything else that was on the screen: the `.env` file in the next tab, the token in the address bar, a customer's email address in the corner. Once it's in a chat, a ticket or a public issue, you can't know who has seen it.

- **Secrets leak where people work together.** GitGuardian counted [28.65 million new secrets](https://blog.gitguardian.com/the-state-of-secrets-sprawl-2026/) in public GitHub commits in 2025. About 28% of the incidents in its report began outside of code, in tools such as Slack, Jira and Confluence. Those are places where screenshots get pasted, too.
- **Blurring isn't safe.** The security firm Bishop Fox made a tool that turns pixelated text back into readable text. Its advice is to use solid bars: "[Never use anything else](https://bishopfox.com/blog/unredacter-tool-never-pixelation)."
- **Checking by hand is easy to forget.** It takes time with every screenshot, and you have to spot the secret yourself.

## The solution

Take a screenshot the way you always do. SnipScrub checks it between the moment you take it and the moment you paste it.

- **Automatic.** It works with <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>, <kbd>PrtScn</kbd> and other tools that copy a screenshot. There's nothing new to learn.
- **Private.** Your screenshots are read on your PC and never uploaded. There's no account and no telemetry. The app has [no code for going online](docs/decisions/0007-no-network-access.md), and a check looks for it with every change.
- **Solid.** The boxes replace the pixels, so there's nothing underneath them. SnipScrub [never blurs](docs/decisions/0005-solid-fill-redaction.md).
- **Yours to control.** A small notice says what was hidden. One click brings the original back, or opens a window where you show, hide and add boxes.
- **Open about its mistakes.** The [results](#results) below include what it missed.

![The window shows the covered screenshot, next to a list of what was hidden: an email address, a password, a link with a password and three keys, each with a checkbox.](docs/pictures/window.png)

### What it looks for

| Kind | Examples |
|---|---|
| Passwords | In settings files, commands, code, tables and messages, and logins inside links |
| Keys and tokens | More than 50 known formats, among them AWS, GitHub, Google, Slack and Stripe. Also private keys, web tokens (JWT) and session cookies |
| Codes | Codes for signing in, and BitLocker recovery keys |
| Personal data (PII) | Email addresses, phone numbers, IP addresses, card numbers, bank account numbers (IBAN), and ID numbers from the US (SSN), Brazil (CPF) and Pakistan (CNIC) |
| Your own words | Names, clients or projects, from a list that stays on your PC |

It doesn't look for faces, street addresses, or names that aren't on your list.

## Results

In a test with 400 generated screenshots that its rules were never adjusted to, SnipScrub covered **3,325 of 3,368 private values: 98.7%**. [How this is measured](eval/CONTEXT.md)

| Tested with | Private values | Covered | Partly covered | Missed |
|---|---|---|---|---|
| 400 generated screenshots | 3,368 | 3,325 (98.7%) | 14 | 29 |
| 30 pictures from the [ScreenLeak](https://github.com/screenpipe/screenleak) benchmark, which also helped to improve the rules | 39 | 39 | 0 | 0 |

- **False alarms:** the 400 screenshots also show 1,411 things that only look private, such as dates and order numbers. It covered one of them.
- **Speed:** half of the 400 were done within 0.39 seconds, and the slowest took 2.2 seconds, on a laptop that was plugged in.
- **Languages:** with Windows in eight different languages, it covered between 94% and 99%.
- **Not in the table:** bank account numbers, ID numbers, recovery keys and sign-in codes came later. In tests of their own, it found between 94% and 100% of them.

> [!IMPORTANT]
> These are test results, not a promise. With your screenshots, it can be more or less, so look at a screenshot before you share it. [When it's more likely to miss something](docs/guide.md#when-it-may-miss-something)

## How it works

![How it works, in six steps: you take a screenshot as you always do. SnipScrub reads the text in it, finds what's private, covers it with solid boxes, and checks by reading it once more. If something still shows, it covers that too. Then the picture is on the clipboard, ready to paste.](docs/pictures/how-it-works.svg)

1. **Read.** The text recognition that's part of Windows reads the picture. A second model, from PaddleOCR, reads code and small text that the first one skips or gets wrong.
2. **Find.** Rules look for the formats of known keys, for numbers that add up the way card numbers do, and for hints around a value, such as `password =` in front of it.
3. **Cover.** Solid boxes replace the pixels, and the result is saved as a new picture.
4. **Check.** SnipScrub reads that picture once more, and covers what still shows.

It's written in Rust, with [Tauri](https://tauri.app) and React for its windows, and [ONNX Runtime](https://onnxruntime.ai) for the second model. The [decision records](docs/decisions/) say why each part is the way it is.

## How it compares

| | SnipScrub | Quick redact in Windows' Snipping Tool | Drawing boxes yourself |
|---|---|---|---|
| Starts | By itself | When you choose it, for each screenshot | When you think of it |
| Looks for | Passwords, keys, codes, personal data and your own words | Email addresses and phone numbers | What you notice |
| Stays on your PC | Yes | Yes | Depends on your tool |
| Needs installing | Yes | No, if you have Windows 11 | Depends on your tool |

Quick redact as [Microsoft describes it](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b), January 2027.

## Get started

1. **[Download SnipScrub](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest/download/SnipScrub-Setup.exe)** (16 MB) and open the file. It needs no account and no administrator.
2. Your browser and Windows may warn you, because SnipScrub is new and not signed yet. The guide shows [what to click](docs/guide.md#install-it), and [how you can check the file](docs/guide.md#questions) first.
3. Take a screenshot, and paste it.

The [guide](docs/guide.md) has the rest: undo, your own words, settings, updates and how to remove it.

## Status and roadmap

SnipScrub is young: 0.1 is its first public version. It does its main job, and there's a lot left to improve.

- **Now:** screenshots from the clipboard and from Windows' Screenshots folder, a window to change the boxes, your own words
- **Next:** the Microsoft Store, with automatic updates, then `winget` and a signed installer
- **Ideas for later:** names and street addresses, and better reading of tiny text and of photos

The [plan](docs/plan.md) has the details.

## Questions

**Does SnipScrub send my screenshots anywhere?**
No. It works without the internet, and it has no code for uploading anything. [What it looks at, and what it saves](PRIVACY.md)

**Does it find every password and key?**
No. In the test above, it missed 29 of 3,368 and covered 14 only partly. So look at a screenshot before you share it, and cover the rest yourself in its window.

**Does it replace my screenshot tool?**
No. Keep the one you like: SnipScrub checks the picture when that tool copies it.

**Is there a version for Mac or Linux?**
Not at the moment. It builds on the text recognition that's part of Windows.

**What does it cost?**
Nothing, at home and at work.

## Contributing

- **It missed something, or covered something harmless?** [Report it with made-up values](docs/report-a-mistake.md), so the next version does better. Never send the real screenshot.
- **You'd like to work on the code?** [CONTRIBUTING.md](CONTRIBUTING.md) says how to build and test it.
- **You found a security problem?** Please [report it privately](SECURITY.md).

If SnipScrub is useful to you, a star helps others to find it.

## License

[Apache 2.0](LICENSE). It comes as it is, without any warranty, and what you share stays your decision. [NOTICE](NOTICE) lists the work of others that's in it. The ScreenLeak benchmark is by its [own makers](https://github.com/screenpipe/screenleak), and its data is licensed CC BY 4.0.

Everything in the pictures above is made up. Windows, BitLocker and the other names belong to their owners, and none of them has anything to do with SnipScrub.

Made by [Mian M. Jahanzaib](https://mian-m-jahanzaib.github.io).
