import { useRef, useState, type ClipboardEvent } from "react";
import { flushSync } from "react-dom";

/** What empty fields say. From the last one on, it's always the same. */
const EXAMPLES = ["Your first name", "Your last name", "A client or a project"];

interface Props {
  words: string[];
  onChange: (words: string[]) => void;
}

/** The user's own words, each in a field with a number. */
export default function Words({ words, onChange }: Props) {
  const list = useRef<HTMLOListElement>(null);
  // Every field has an id, as others come and go before it.
  const nextId = useRef(0);
  const field = (text: string) => ({ id: nextId.current++, text });
  const [fields, setFields] = useState(() => {
    const empty = EXAMPLES.slice(words.length).map(() => "");
    return [...words, ...empty].map(field);
  });

  const focus = (index: number) => list.current!.querySelectorAll("input")[index]?.focus();
  const change = (next: typeof fields) => {
    flushSync(() => setFields(next));
    onChange(next.map(({ text }) => text.trim()).filter(Boolean));
  };
  const add = (index: number) => {
    change(fields.toSpliced(index, 0, field("")));
    focus(index);
  };
  const remove = (index: number) => {
    change(fields.toSpliced(index, 1));
    focus(Math.min(index, fields.length - 2));
  };
  /** A list with one word per line gets a field for each. */
  const paste = (event: ClipboardEvent<HTMLInputElement>, index: number) => {
    const { value, selectionStart, selectionEnd } = event.currentTarget;
    const pasted = event.clipboardData.getData("text");
    const text = value.slice(0, selectionStart!) + pasted + value.slice(selectionEnd!);
    const lines = text.split(/[\r\n]+/).map((line) => line.trim()).filter(Boolean);
    if (lines.length < 2) return;
    event.preventDefault();
    change(fields.toSpliced(index, 1, ...lines.map(field)));
    focus(index + lines.length - 1);
  };

  return (
    <>
      <ol ref={list}>
        {fields.map(({ id, text }, index) => (
          <li key={id}>
            <input
              type="text"
              aria-label={`Word ${index + 1}`}
              placeholder={EXAMPLES[index] ?? EXAMPLES.at(-1)}
              spellCheck={false}
              value={text}
              onChange={({ target }) => change(fields.with(index, { id, text: target.value }))}
              onKeyDown={({ key }) => {
                if (key !== "Enter") return;
                fields[index + 1]?.text === "" ? focus(index + 1) : add(index + 1);
              }}
              onPaste={(event) => paste(event, index)}
            />
            <button
              className="icon"
              aria-label={`Remove word ${index + 1}`}
              title="Remove"
              onClick={() => remove(index)}
            >
              {/* A cross, in the font Windows has for icons */}
              {"\ue711"}
            </button>
          </li>
        ))}
      </ol>
      <button onClick={() => add(fields.length)}>Add a word</button>
    </>
  );
}
