import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import {
  copyPicture,
  replaceOriginal,
  savePicture,
  sentence,
  showSaved,
  things,
  type Area,
  type Choice,
  type Picture,
  type Place,
} from "./api";
import { Careful } from "./About";
import Elsewhere from "./Elsewhere";
import { changed, type Mark } from "./geometry";
import Sheet from "./Sheet";

interface Props {
  picture: Picture;
  newer: boolean;
  onNewer: () => void;
  /** Whether there's something the user hasn't copied or saved yet. */
  onChanged: (changed: boolean) => void;
  onSettings: () => void;
}

/** What the last button did. */
interface Note {
  text: string;
  saved?: boolean;
}

interface Choices {
  now: Choice;
  before: Choice[];
}

/** Goes on to another choice, or back to the one before. */
function choose({ now, before }: Choices, next: Choice | "undo"): Choices {
  if (next !== "undo") return { now: next, before: [...before, now] };
  const last = before.at(-1);
  return last ? { now: last, before: before.slice(0, -1) } : { now, before };
}

const OWN = "Your box";

/** A picture with what's hidden in it, for the user to change. */
export default function Review(props: Props) {
  const { picture, newer, onNewer, onChanged, onSettings } = props;
  const { found, number } = picture;
  const [{ now: choice }, setChoice] = useReducer(choose, {
    now: picture.hidden,
    before: [],
  });
  const [used, setUsed] = useState(choice);
  // A mark's id, or the name of all marks of a kind
  const [active, setActive] = useState<string | null>(null);
  const [note, setNote] = useState<Note>();
  const [busy, setBusy] = useState(false);

  const marks = useMemo<Mark[]>(() => {
    const detected = found.map(({ name, boxes }, place) => {
      const hidden = choice.found.includes(place);
      return { id: `found ${place}`, name, boxes, hidden };
    });
    const own = choice.own.map((box, place) => {
      return { id: `own ${place}`, name: OWN, boxes: [box], hidden: true };
    });
    return [...detected, ...own];
  }, [found, choice]);
  const kinds = useMemo(
    () => [...Map.groupBy(found.keys(), (place) => found[place].name)],
    [found],
  );
  const count = choice.found.length + choice.own.length;

  const isChanged = changed(used, choice, found).length > 0;
  useEffect(() => onChanged(isChanged), [isChanged, onChanged]);

  const change = (next: Choice | "undo") => {
    setNote(undefined);
    setChoice(next);
  };
  const setFound = (places: number[], hide: boolean) => {
    const rest = choice.found.filter((place) => !places.includes(place));
    change({ ...choice, found: hide ? [...rest, ...places] : rest });
  };
  const flip = (mark: Mark) => {
    const [list, place] = mark.id.split(" ");
    if (list === "found") setFound([Number(place)], !mark.hidden);
    else change({ ...choice, own: choice.own.filter((box) => box !== mark.boxes[0]) });
  };
  const draw = (box: Area) => change({ ...choice, own: [...choice.own, box] });

  const fail = useCallback((error: unknown) => {
    setNote({ text: `That didn't work: ${error}.` });
  }, []);
  const use = async (button: () => Promise<Note>) => {
    if (busy) return;
    setBusy(true);
    try {
      setNote(await button());
      setUsed(choice);
    } catch (error) {
      fail(error);
    }
    setBusy(false);
  };
  const copy = () =>
    use(async () => {
      await copyPicture(number, choice);
      return { text: count > 0 ? "Copied. Paste it anywhere." : "Copied with nothing hidden." };
    });
  const save = () =>
    use(async () => {
      const { name, folder } = await savePicture(number, choice);
      return { text: `Saved as ${name} in ${folder}.`, saved: true };
    });
  const replace = () =>
    use(async () => {
      await replaceOriginal(number, choice);
      return { text: "Replaced." };
    });

  // The newest of these, without listening anew each time.
  const keys = useRef<Record<string, () => void>>({});
  keys.current = { c: copy, s: () => count > 0 && save(), z: () => change("undo") };
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const key = event.ctrlKey && !event.altKey && keys.current[event.key.toLowerCase()];
      // In a dialog, they're for the text that's typed there.
      if (!key || document.querySelector("dialog")) return;
      event.preventDefault();
      key();
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, []);

  const activeKind = marks.find((mark) => mark.id === active)?.name ?? active;
  const pointOut = (kind: string) => ({
    className: kind === activeKind ? "active" : undefined,
    onPointerEnter: () => setActive(kind),
    onPointerLeave: () => setActive(null),
    onFocus: () => setActive(kind),
    onBlur: () => setActive(null),
  });
  return (
    <main className="review">
      <Sheet
        picture={picture}
        choice={choice}
        marks={marks}
        active={active}
        onActive={setActive}
        onFlip={flip}
        onDraw={draw}
        onError={fail}
      />
      <aside>
        {newer && (
          <button className="newer" onClick={onNewer}>
            There's a newer picture. Show it
          </button>
        )}
        <header>
          <h1>{title(count, picture)}</h1>
          <p>{hint(count, picture)}</p>
        </header>
        <ul>
          {kinds.length > 1 && (
            <li className="all">
              <Check
                name="Everything found"
                places={[...found.keys()]}
                hidden={choice.found}
                onChange={setFound}
              />
            </li>
          )}
          {kinds.map(([name, places]) => (
            <li key={name} {...pointOut(name)}>
              <Check name={name} places={places} hidden={choice.found} onChange={setFound} />
            </li>
          ))}
          {choice.own.length > 0 && (
            <li {...pointOut(OWN)}>
              <span>
                {choice.own.length === 1 ? OWN : "Your boxes"}
                <Count of={choice.own.length} />
              </span>
              <button
                aria-label="Remove what you drew"
                onClick={() => change({ ...choice, own: [] })}
              >
                ✕
              </button>
            </li>
          )}
        </ul>
        <Careful onError={fail} />
        {count > 0 && <Elsewhere number={number} onReplace={replace} onError={fail} />}
        <footer>
          <p role="status">
            {note?.text}{" "}
            {note?.saved && (
              <button className="link" onClick={() => showSaved().catch(fail)}>
                Show it
              </button>
            )}
          </p>
          <div>
            <button className="main" title="Ctrl+C" disabled={busy} onClick={copy}>
              Copy
            </button>
            <button title="Ctrl+S" disabled={busy || count === 0} onClick={save}>
              Save
            </button>
            <button className="icon" title="Settings" aria-label="Settings" onClick={onSettings}>
              {/* A gear, in the font Windows has for icons */}
              {"\ue713"}
            </button>
          </div>
        </footer>
      </aside>
    </main>
  );
}

/** Whether the original is still where the user would take it from. */
const isThere = (place: Place) => place === "clipboard" || place === "file";

function title(hidden: number, { found, trouble, place }: Picture): string {
  if (hidden > 0 && isThere(place)) return `Hide ${things(hidden)}?`;
  if (hidden > 0) return `${things(hidden)} ${hidden === 1 ? "is" : "are"} hidden`;
  if (trouble) return "Couldn't check this picture";
  return found.length > 0 ? "Nothing is hidden" : "Nothing private found";
}

function hint(hidden: number, { found, trouble, place }: Picture): string {
  if (hidden > 0 && isThere(place)) {
    const those = hidden === 1 ? "it" : "them";
    return place === "clipboard"
      ? `The one on the clipboard still shows ${those}. Copy puts this one there instead.`
      : `The saved screenshot still shows ${those}. Copy or save this one to share it.`;
  }
  if (hidden > 0) return "Click on a box to show or hide it. Drag over the picture to hide more.";
  if (trouble) {
    const where = {
      clipboard: "It's still on the clipboard as it was.",
      memory: "That's why it was taken off the clipboard.",
      file: "The file stays as it is.",
      away: "",
    };
    return `${sentence(trouble)} ${where[place]} Drag over the picture to hide what's private, then copy it.`;
  }
  if (found.length > 0) return "Click on a box to hide it. Drag over the picture to hide more.";
  return "Did SnipScrub miss something? Drag over the picture to hide it.";
}

interface CheckProps {
  name: string;
  places: number[];
  /** The places of everything that's hidden. */
  hidden: number[];
  onChange: (places: number[], hide: boolean) => void;
}

/** A checkbox for some of the things that were found, half on if only some are hidden. */
function Check({ name, places, hidden, onChange }: CheckProps) {
  const count = places.filter((place) => hidden.includes(place)).length;
  return (
    <label>
      <input
        type="checkbox"
        checked={count === places.length}
        ref={(box) => {
          if (box) box.indeterminate = count > 0 && count < places.length;
        }}
        onChange={(event) => onChange(places, event.target.checked)}
      />
      {name}
      <Count of={places.length} />
    </label>
  );
}

function Count({ of }: { of: number }) {
  return of > 1 && <small>{of}</small>;
}
