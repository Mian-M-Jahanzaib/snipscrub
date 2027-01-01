<div align="center">

<img src="app/src-tauri/icons/128x128@2x.png" width="112" alt="The logo: the corners of a screenshot's selection, and one line of the text in it is blacked out">

# SnipScrub

**Looks for passwords, keys and personal info in your screenshots, and blacks out what it finds before you paste.**

For Windows 10 and 11. Free, open source, and it works without the internet.

[<img src="docs/pictures/download.svg" width="312" alt="Download for Windows">](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest/download/SnipScrub-Setup.exe)

</div>

![A screenshot is taken of a settings file full of keys. A small notice says "SnipScrub hid 6 things". The picture that's pasted into a chat has solid boxes over all of them.](docs/pictures/demo.gif)

## Install it

1. **[Download SnipScrub](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest/download/SnipScrub-Setup.exe)** (16 MB).

   Does your browser say that the file isn't commonly downloaded? You can keep it: in Edge, click the three dots next to it, then **Keep**, **Show more** and **Keep anyway**. In Chrome, click the warning and choose to keep it.
2. **Open the file** you got, `SnipScrub-Setup.exe`. It's in your Downloads folder.
3. **Windows may warn you too**, because SnipScrub is new and not signed yet. Click **More info**, then **Run anyway**. ([Why?](#questions))

   <img src="docs/pictures/install.svg" width="760" alt="Windows' blue warning twice: first with a ring around More info, then with a ring around Run anyway.">

4. **Done.** A window opens and says "SnipScrub is on". Click **Try it with an example** in it to see what it does.

There's nothing to set up, and it needs no account and no administrator. From now on, it starts together with Windows.

## Use it

1. **Take a screenshot** as you always do, for example with <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> or <kbd>PrtScn</kbd>.
2. If SnipScrub finds something private in it, **a small notice** says what it covered.
3. **Paste it.** What it found is covered by solid boxes.

![The window shows the covered screenshot, next to a list of what was hidden: an email address, a password, a link with a password and three keys, each with a checkbox.](docs/pictures/window.png)

| If you want to | Do this |
|---|---|
| see what it covered, or change it | Click **Review** in the notice, or SnipScrub's icon next to the clock (it may be behind the small arrow there). Then click on a box to show or hide it |
| cover something it missed | Drag over it in that window, then click **Copy** |
| have the original back | Click **Undo** in the notice |
| always hide your name, or a client's | Open the settings (the gear in the window), and add it to **Your own words** |
| decide yourself each time | Choose **Ask me first** in the settings |
| choose what happens to the original files | Choose in the settings: keep both, only the clean one or only the original |
| remove it | Go to Windows' Settings > Apps > Installed apps > SnipScrub > Uninstall |

## What it looks for

- **Passwords** in settings files, commands, code, tables and messages, and links with a login in them
- **Keys and tokens** of websites and programs, in more than 50 known formats, among them AWS, GitHub, Google, Slack and Stripe
- **Private keys**, web tokens (JWT), session cookies and BitLocker recovery keys
- **Codes for signing in**, such as `482913 is your verification code`
- **Personal info:** email addresses, phone numbers, IP addresses, card and bank account numbers (IBAN), and ID numbers from Pakistan, the US and Brazil
- **Your own words**

It doesn't look for names, street addresses and faces yet. Names on your own list are covered.

## How much it finds

**Most things, but not everything. So always look at a screenshot before you share it.**

| Tested with | Private things in them | Covered | Partly covered | Missed |
|---|---|---|---|---|
| 400 made-up screenshots that it wasn't adjusted to | 3,368 | 3,325 (98.7%) | 14 | 29 |
| 30 from the [ScreenLeak](https://github.com/screenpipe/screenleak) benchmark | 39 | 39 | 0 | 0 |

With your screenshots, it can be more or less. The 400 also have 1,411 things that only look private, such as dates and order numbers, and it covered one of those. Bank account numbers, ID numbers, recovery keys and codes came later and aren't in the table: in tests of their own, it found between 94% and 100% of them. [How this is measured](eval/CONTEXT.md)

It's more likely to miss something

- in tiny or very pale text, and in photos of a screen or a card,
- if you paste within half a second after the screenshot,
- in text that isn't in the language of your Windows. In eight languages, it covered between 94% and 99%.

It only checks files in Windows' own Screenshots folder. What another tool copies is checked too, but not the file it saves somewhere else.

## If it makes a mistake

Did it miss something, or cover something harmless? Please report it, so the next version does better. **Never send the real screenshot:** [this page](docs/report-a-mistake.md) shows how to do it with made-up values, step by step.

## Questions

**Why am I warned about it?**
Browsers and Windows warn about programs that are new and not signed. A signature is planned. Until then you can check for yourself: GitHub builds the installer from the code on this page, and each release links to that build.

**Does it update itself?**
The one you download here doesn't, because it never goes online. Its settings have a link to the newest version, and it tells you when yours is a few months old. Install the new one over the old one, and your settings stay. A version for the Microsoft Store is on its way: Windows keeps that one up to date by itself.

**Does anything leave my PC?**
No. The app has no code for going online, and GitHub checks that with every change. Two links in its window open your browser, but only if you click them. [What it looks at, and what it saves](PRIVACY.md)

**Can somebody make the covered text readable again?**
The boxes aren't a layer on top: they replace the pixels, and the picture is saved anew. SnipScrub never blurs, because blurred text can sometimes be read again. In the end, it reads the picture once more to check.

**What happens to the original?**
You can have it back until you take the next screenshot. If Windows saved it as a file, it goes to a folder called `Originals` next to the clean one, unless you choose otherwise. If you delete a screenshot, it goes off the clipboard too.

## No guarantee

SnipScrub helps you, but it can't promise to find everything, and what you share stays your decision. It comes as it is, without any warranty, as the [license](LICENSE) says.

## For developers

It's made with Rust and [Tauri](https://tauri.app). [CONTRIBUTING.md](CONTRIBUTING.md) says how to build it and how to help, the [plan](docs/plan.md) what's next, and the [decisions](docs/decisions/) why things are the way they are. Please report security problems [privately](SECURITY.md).

Apache 2.0: see [LICENSE](LICENSE) and [NOTICE](NOTICE). The ScreenLeak benchmark is by its [own makers](https://github.com/screenpipe/screenleak), and its data is licensed CC BY 4.0. Everything in the pictures above is made up. Windows and BitLocker are trademarks of Microsoft, and the other names belong to their owners, too. None of them has anything to do with SnipScrub.

Made by [Mian M. Jahanzaib](https://mian-m-jahanzaib.github.io).
