import { useEffect, useState } from "react";
import { loadNotice, reply, sentence, things, type NoticeText } from "./api";

/** Says what was just hidden, in a small window that goes away by itself. */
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
  const { names, trouble } = notice;
  return (
    <main
      className="notice"
      onPointerEnter={() => setIsHeld(true)}
      onPointerLeave={() => setIsHeld(false)}
    >
      <div role="alert">
        <h1>
          {trouble
            ? "Picture taken off the clipboard"
            : `SnipScrub hid ${things(names.length)}`}
        </h1>
        <p>
          {trouble
            ? `SnipScrub couldn't check it. ${sentence(trouble)}`
            : [...new Set(names)].join(", ")}
        </p>
      </div>
      <button className="main" onClick={() => reply("review")}>
        Review
      </button>
      <button onClick={() => reply("undo")}>Undo</button>
      <button className="icon" aria-label="Close" onClick={() => reply("nothing")}>
        {/* A cross, in the font Windows has for icons */}
        {"\ue711"}
      </button>
    </main>
  );
}
