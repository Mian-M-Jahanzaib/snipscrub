import { useCallback, useEffect, useRef, useState } from "react";
import {
  copyExample,
  lastPicture,
  loadAutostart,
  onNews,
  sentence,
  type LastPicture,
} from "./api";
import Review from "./Review";
import SettingsDialog from "./Settings";

type Shown = LastPicture | { kind: "failed"; why: string };

/** Shows the last picture, and keeps up with new ones. */
export default function App() {
  const [shown, setShown] = useState<Shown>();
  // Whether there's a newer picture, while the user still works on this one.
  const [newer, setNewer] = useState(false);
  const [inSettings, setInSettings] = useState(false);
  const [autostart, setAutostart] = useState(false);
  // What's true right now, for news that comes at any time.
  const now = useRef({ number: 0, changed: false });
  const loading = useRef(Promise.resolve());

  const load = useCallback(() => {
    // One after the other, so the last picture is shown last.
    loading.current = loading.current.then(async () => {
      const next = await lastPicture().catch(
        (error): Shown => ({ kind: "failed", why: String(error) }),
      );
      setNewer(false);
      // A picture stays until there's another, also if text was copied since.
      if (next.kind === "none" && now.current.number > 0) return;
      now.current = { number: next.kind === "checked" ? next.number : 0, changed: false };
      setShown(next);
    });
  }, []);

  useEffect(() => {
    const listening = onNews(({ number, place }) => {
      if (place === "nowhere") {
        if (number === now.current.number) now.current = { number: 0, changed: false };
        load();
      } else if (number === now.current.number) {
        // It's the newest again, or there will be news about the next one too.
        setNewer(false);
        setShown((shown) => (shown?.kind === "checked" ? { ...shown, place } : shown));
      } else if (now.current.changed) setNewer(true);
      else load();
    });
    // Not before it listens, or news could fall in between.
    void listening.then(load);
    return () => void listening.then((stop) => stop());
  }, [load]);

  useEffect(() => {
    if (shown?.kind !== "unchecked") return;
    // There won't be news if something else is copied before the check is over.
    const timer = setTimeout(load, 1000);
    return () => clearTimeout(timer);
  }, [shown, load]);

  useEffect(() => {
    // The settings can change it. If Windows doesn't say, neither does this page.
    if (!inSettings) loadAutostart().then(setAutostart, () => {});
  }, [inSettings]);

  const setChanged = useCallback((changed: boolean) => {
    now.current.changed = changed;
  }, []);

  const tryExample = () => {
    copyExample()
      .then(load)
      .catch((error) => setShown({ kind: "failed", why: String(error) }));
  };
  const openSettings = () => setInSettings(true);
  const page = () => {
    switch (shown?.kind) {
      case undefined:
        return null;
      case "checked":
        return (
          <Review
            key={shown.number}
            picture={shown}
            newer={newer}
            onNewer={load}
            onChanged={setChanged}
            onSettings={openSettings}
          />
        );
      case "unchecked":
        return (
          <Message
            title="Checking the picture…"
            autostart={autostart}
            onSettings={openSettings}
          />
        );
      case "failed":
        return (
          <Message
            title="Can't show the last picture"
            text={sentence(shown.why)}
            autostart={autostart}
            onSettings={openSettings}
          />
        );
      case "none":
        return (
          <Message
            title="SnipScrub is on"
            text="Take a screenshot as you always do. SnipScrub looks for passwords, keys and personal info in it and covers what it finds, before you paste it. A note in the corner tells you. It can miss something, so have a look before you share."
            autostart={autostart}
            onExample={tryExample}
            onSettings={openSettings}
          />
        );
    }
  };
  return (
    <>
      {page()}
      {inSettings && <SettingsDialog onClose={() => setInSettings(false)} />}
    </>
  );
}

interface MessageProps {
  title: string;
  text?: string;
  autostart: boolean;
  onExample?: () => void;
  onSettings: () => void;
}

function Message({ title, text, autostart, onExample, onSettings }: MessageProps) {
  return (
    <main className="message">
      <h1>{title}</h1>
      {text && <p>{text}</p>}
      <p className="hint">
        {`You can close this window: SnipScrub keeps running${autostart ? ", and starts with Windows" : ""}. `}
        Its icon is next to the clock, or behind the small arrow there.
      </p>
      <p className="buttons">
        {onExample && (
          <button
            className="main"
            title="Copies a screenshot of a made-up e-mail"
            onClick={onExample}
          >
            Try it with an example
          </button>
        )}
        <button onClick={onSettings}>Settings</button>
      </p>
    </main>
  );
}
