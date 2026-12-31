import { useEffect, useRef, useState, type ReactNode } from "react";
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
            <Option
              group="mode"
              title="Hide it right away"
              chosen={!settings.askFirst}
              onChoose={() => change({ askFirst: false })}
            >
              A clean one takes its place on the clipboard.
            </Option>
            <Option
              group="mode"
              title="Ask me first"
              chosen={settings.askFirst}
              onChoose={() => change({ askFirst: true })}
            >
              This window opens and shows what would be hidden. Until you choose
              Copy, the screenshot stays on the clipboard as it is.
            </Option>
          </fieldset>
          <fieldset>
            <legend>When Windows saves that screenshot as a file too</legend>
            <Option
              group="keep"
              title="Keep both"
              chosen={settings.keep === "both"}
              onChoose={() => change({ keep: "both" })}
            >
              The clean one is in the Screenshots folder. The original goes to a
              folder of its own in there, called Originals.
            </Option>
            <Option
              group="keep"
              title="Keep only the clean one"
              chosen={settings.keep === "clean"}
              onChoose={() => change({ keep: "clean" })}
            >
              The original goes to the Recycle Bin.
            </Option>
            <Option
              group="keep"
              title="Keep only the original"
              chosen={settings.keep === "original"}
              onChoose={() => change({ keep: "original" })}
            >
              The file stays as Windows saved it.
            </Option>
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

interface OptionProps {
  /** Only one of those with the same group can be chosen. */
  group: string;
  title: string;
  chosen: boolean;
  onChoose: () => void;
  /** What it means. */
  children: ReactNode;
}

function Option({ group, title, chosen, onChoose, children }: OptionProps) {
  return (
    <label>
      <input type="radio" name={group} checked={chosen} onChange={onChoose} />
      {title}
      <small>{children}</small>
    </label>
  );
}
