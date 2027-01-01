# Privacy

SnipScrub doesn't collect anything, and sends nothing anywhere. The app never goes online, there's no account, and nobody but you sees what it does. Two links in its window open a page on GitHub in your browser, but only when you click them, and nothing about you is added to them. Only its installer may download something: Microsoft's WebView2, on a Windows 10 PC that doesn't have it yet.

What it looks at, on your PC:

- **Pictures you copy**, and new ones in Windows' Screenshots folder. It looks for passwords, keys and personal info in them, and hides what it finds. It keeps the last one in memory, so you can undo that, until you copy the next one, delete its file or quit.

What it saves, on your PC:

- **Screenshots**: a clean one takes the place of the one Windows saved, and that goes to a folder of its own or to the Recycle Bin. The settings say which, or that files stay as they are.
- **What you save** in its window, in your Pictures folder.
- **Your settings**, with the words of your own that it should hide, in a file in your user folder. They're there until you delete them. The uninstaller offers that.

If Windows syncs your clipboard history to other PCs, or a program uploads your Screenshots folder, that's not up to SnipScrub. It says so when it finds that an original may be there.

If you [report a mistake](docs/report-a-mistake.md), everybody can read what you write there. So please only use made-up values.

Questions: open an [issue](https://github.com/Mian-M-Jahanzaib/snipscrub/issues). Please don't put personal data in it.
