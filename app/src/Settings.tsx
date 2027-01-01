import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  changeAutostart,
  changeSettings,
  loadAutostart,
  loadSettings,
  quit,
  sentence,
  type Settings,
} from "./api";
import { Version } from "./About";
import Words from "./Words";

/** What the user can set, in a dialog over the rest of the window. */
export default function SettingsDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const done = useRef<HTMLButtonElement>(null);
  const [settings, setSettings] = useState<Settings>();
  const [autostart, setAutostart] = useState<boolean>();
  const [trouble, setTrouble] = useState<string>();
  const unsaved = useRef<Settings>(null);
  const saving = useRef(Promise.resolve());

  const fail = (error: unknown) => setTrouble(sentence(String(error)));
  useEffect(() => {
    dialog.current!.showModal();
    // Not on Quit, which comes first.
    done.current!.focus();
    loadSettings().then(setSettings, fail);
    loadAutostart().then(setAutostart, fail);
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

  const startWithWindows = async (on: boolean) => {
    setAutostart(on);
    setTrouble(undefined);
    try {
      await changeAutostart(on);
    } catch (error) {
      setAutostart(!on);
      setTrouble(`That couldn't be changed: ${error}.`);
    }
  };

  return (
    <dialog ref={dialog} aria-labelledby="settings" onClose={onClose}>
      <h1 id="settings">Settings</h1>
      {settings && (
        <div>
          <fieldset>
            <legend>Your own words</legend>
            <small>SnipScrub hides these too, from the next screenshot on.</small>
            <Words words={settings.words} onChange={(words) => change({ words })} />
          </fieldset>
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
          <fieldset>
            <legend>When you delete the file of a screenshot</legend>
            <Option
              group="deleted"
              title="Forget the screenshot"
              chosen={!settings.keepDeleted}
              onChoose={() => change({ keepDeleted: false })}
            >
              It goes off the clipboard too, and this window stops showing it.
              Only Windows' clipboard history (Win+V) may still have it.
            </Option>
            <Option
              group="deleted"
              title="Keep it on the clipboard"
              chosen={settings.keepDeleted}
              onChoose={() => change({ keepDeleted: true })}
            >
              You can still paste it, until you copy something else.
            </Option>
          </fieldset>
          <fieldset>
            <legend>When you sign in to Windows</legend>
            <label>
              <input
                type="checkbox"
                checked={autostart ?? false}
                disabled={autostart === undefined}
                onChange={(event) => startWithWindows(event.target.checked)}
              />
              Start SnipScrub
              <small>While it isn't running, nothing is hidden.</small>
            </label>
          </fieldset>
          <Version onError={fail} />
        </div>
      )}
      <footer>
        <button onClick={quit}>Quit SnipScrub</button>
        <p role="alert">{trouble}</p>
        <button ref={done} className="main" onClick={() => dialog.current!.close()}>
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
