import { useEffect, useState } from "react";
import { loadNotice, reply, sentence, things, type NoticeText } from "./api";

/** Says what's private in the last picture, in a small window that goes away by itself. */
export default function Notice() {
  const [notice, setNotice] = useState<NoticeText | null>(null);
  // Whether the mouse is over it: then the user isn't done yet.
  const [isHeld, setIsHeld] = useState(false);

  useEffect(() => void loadNotice().then(setNotice), []);
  useEffect(() => {
    if (!notice || isHeld) return;
    const timer = setTimeout(() => reply("nothing"), notice.seconds * 1000);
    return () => clearTimeout(timer);
  }, [notice, isHeld]);

  if (!notice) return null;
  return (
    <main
      className="notice"
      onPointerEnter={() => setIsHeld(true)}
      onPointerLeave={() => setIsHeld(false)}
    >
      <div role="alert">
        <h1>{title(notice)}</h1>
        <p>{text(notice)}</p>
      </div>
      <button className="main" onClick={() => reply("review")}>
        Review
      </button>
      {!notice.saved && <button onClick={() => reply("undo")}>Undo</button>}
      <button className="icon" aria-label="Close" onClick={() => reply("nothing")}>
        {/* A cross, in the font Windows has for icons */}
        {"\ue711"}
      </button>
    </main>
  );
}

function title({ names, trouble, saved, stays }: NoticeText): string {
  if (stays) return `The saved screenshot still shows ${things(names.length)}`;
  if (saved && trouble) return "Check your saved screenshot yourself";
  if (saved) return `${things(names.length, "private thing")} in a saved screenshot`;
  if (trouble) return "Picture taken off the clipboard";
  return `SnipScrub hid ${things(names.length)}`;
}

function text({ names, trouble, stays }: NoticeText): string {
  if (stays) return `SnipScrub couldn't replace it: ${stays}.`;
  if (trouble) return `SnipScrub couldn't check it. ${sentence(trouble)}`;
  return [...new Set(names)].join(", ");
}
