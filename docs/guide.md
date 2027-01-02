# SnipScrub guide

How to install SnipScrub, use it and change its settings. What it is and how much it finds is in the [README](../README.md).

[Install it](#install-it) · [Use it](#use-it) · [When it may miss something](#when-it-may-miss-something) · [Update it](#update-it) · [Remove it](#remove-it) · [Questions](#questions)

## Install it

1. **[Download SnipScrub](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest/download/SnipScrub-Setup.exe)** (16 MB).

   Does your browser say that the file isn't commonly downloaded? You can keep it: in Edge, click the three dots next to it, then **Keep**, **Show more** and **Keep anyway**. In Chrome, click the warning and choose to keep it.
2. **Open the file** you got, `SnipScrub-Setup.exe`. It's in your Downloads folder.
3. **Windows may warn you too**, because SnipScrub is new and not signed yet. Click **More info**, then **Run anyway**. ([Why?](#questions))

   <img src="pictures/install.svg" width="760" alt="Windows' blue warning twice: first with a ring around More info, then with a ring around Run anyway.">

4. **Done.** A window opens and says "SnipScrub is on". Click **Try it with an example** in it to see what it does.

There's nothing to set up, and it needs no account and no administrator. From now on, it starts together with Windows. A switch in its settings turns that off.

## Use it

1. **Take a screenshot** as you always do, for example with <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> or <kbd>PrtScn</kbd>.
2. If SnipScrub finds something private in it, **a small notice** says what it covered.
3. **Paste it.** What it found is covered by solid boxes.

| If you want to | Do this |
|---|---|
| see what it covered, or change it | Click **Review** in the notice, or SnipScrub's icon next to the clock (it may be behind the small arrow there). Then click on a box to show or hide it |
| cover something it missed | Drag over it in that window, then click **Copy** |
| have the original back | Click **Undo** in the notice |
| always hide your name, or a client's | Open the settings (the gear in the window), and add it to **Your own words** |
| decide yourself each time | Choose **Ask me first** in the settings |
| choose what happens to the original files | Choose in the settings: keep both, only the clean one or only the original |

Look at a screenshot before you share it: SnipScrub helps you, but it can't promise to find everything.

## When it may miss something

It's more likely to miss something

- in tiny or very pale text, and in photos of a screen or a card,
- if you paste within half a second after the screenshot,
- in text that isn't in the language of your Windows,
- in files that another tool saves. It only checks Windows' own Screenshots folder, and what a tool copies.

Did it miss something, or cover something harmless? Please [report it](report-a-mistake.md), so the next version does better. **Never send the real screenshot:** that page shows how to do it with made-up values, step by step.

## Update it

Download it again and open the file. The old version closes by itself, and your settings stay.

SnipScrub doesn't update itself, because it never goes online. Its settings have a link to the newest version, and it tells you when yours is a few months old. A version for the Microsoft Store is on its way: Windows keeps that one up to date by itself.

## Remove it

Go to Windows' **Settings > Apps > Installed apps > SnipScrub > Uninstall**.

## Questions

**Why am I warned about it?**
Browsers and Windows warn about programs that are new and not signed. A signature is planned. Until then you can check for yourself: GitHub builds the installer from the code in this project, and each [release](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest) links to that build and names the file's SHA-256.

**Does anything leave my PC?**
No. The app has no code for going online, and GitHub checks that with every change. Two links in its window open your browser, but only if you click them. [What it looks at, and what it saves](../PRIVACY.md)

**Can somebody make the covered text readable again?**
The boxes aren't a layer on top: they replace the pixels, and the picture is saved anew. SnipScrub never blurs, because blurred text can sometimes be read again. In the end, it reads the picture once more to check.

**What happens to the original?**
You can have it back until you take the next screenshot. If Windows saved it as a file, it goes to a folder called `Originals` next to the clean one, unless you choose otherwise. If you delete a screenshot, it goes off the clipboard too.
