import { useEffect, useRef, useState } from "react";
import { changeSettings, loadSettings, sentence, type Settings } from "./api";

/** What the user can set, in a dialog over the rest of the window. */
export default function SettingsDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [settings, setSettings] = useState<Settings>();
  const [trouble, setTrouble] = useState<string>();
  const unsaved = useRef<Settings>(null);
  const saving = useRef(Promise.resolve());

  useEffect(() => {
    dialog.current!.showModal();
    loadSettings().then(setSettings, (error) => setTrouble(sentence(String(error))));
  }, []);

  const change = (part: Partial<Settings>) => {
    const next = { ...settings!, ...part };
    setSettings(next);
    unsaved.current = next;
    // At once, but one after the other. What's typed meanwhile goes together.
    saving.current = saving.current.then(async () => {
      const latest = unsaved.current;
      if (!latest) return;
      unsaved.current = null;
      try {
        await changeSettings(latest);
        setTrouble(undefined);
      } catch (error) {
        setTrouble(`That couldn't be saved: ${error}.`);
      }
    });
  };

  return (
    <dialog ref={dialog} aria-labelledby="settings" onClose={onClose}>
      <h1 id="settings">Settings</h1>
      {settings && (
        <>
          <fieldset>
            <legend>When a screenshot has something private in it</legend>
            <label>
              <input
                type="radio"
                name="mode"
                checked={!settings.askFirst}
                onChange={() => change({ askFirst: false })}
              />
              Hide it right away
              <small>A clean one takes its place on the clipboard.</small>
            </label>
            <label>
              <input
                type="radio"
                name="mode"
                checked={settings.askFirst}
                onChange={() => change({ askFirst: true })}
              />
              Ask me first
              <small>
                This window opens and shows what would be hidden. Until you choose
                Copy, the screenshot stays on the clipboard as it is.
              </small>
            </label>
          </fieldset>
          <label className="words">
            Your own words
            <small>
              Names, clients, projects: from the next screenshot on, SnipScrub
              hides these too. One per line.
            </small>
            <textarea
              rows={6}
              spellCheck={false}
              value={settings.words.join("\n")}
              onChange={({ target: { value } }) =>
                change({ words: value === "" ? [] : value.split("\n") })
              }
            />
          </label>
        </>
      )}
      <footer>
        <p role="alert">{trouble}</p>
        <button className="main" onClick={() => dialog.current!.close()}>
          Done
        </button>
      </footer>
    </dialog>
  );
}
