import { useEffect, useState } from "react";
import { elsewhere, showOriginal, type Places } from "./api";

interface Props {
  /** The picture's. */
  number: number;
  onError: (error: unknown) => void;
}

/** Says where else the original of a picture may be, and how to delete it. */
export default function Elsewhere({ number, onError }: Props) {
  const [places, setPlaces] = useState<Places>();

  useEffect(() => {
    const look = () => void elsewhere(number).then(setPlaces, () => setPlaces(undefined));
    look();
    // Windows may take a moment to save it, and the user may delete it.
    const again = setTimeout(look, 3000);
    window.addEventListener("focus", look);
    return () => {
      clearTimeout(again);
      window.removeEventListener("focus", look);
    };
  }, [number]);

  if (!places?.saved && !places?.history) return null;
  return (
    <section>
      {places.saved && (
        <p>
          The original is also in the Screenshots folder
          {places.uploaded && ", which OneDrive uploads"}.{" "}
          <button className="link" onClick={() => showOriginal(number).catch(onError)}>
            Show it
          </button>
        </p>
      )}
      {places.history && (
        <p>
          The original may be in the clipboard history too
          {places.synced && ", here and on your other devices"}. Press Win+V to delete it.
        </p>
      )}
    </section>
  );
}
