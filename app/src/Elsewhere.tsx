import { useEffect, useState } from "react";
import { elsewhere, onFiles, showOriginal, type Places } from "./api";

interface Props {
  /** The picture's. */
  number: number;
  /** Puts what the window shows in the place of the original's file. */
  onReplace: () => void;
  onError: (error: unknown) => void;
}

/** Says where else the original of a picture may be, and how to get rid of it. */
export default function Elsewhere({ number, onReplace, onError }: Props) {
  const [places, setPlaces] = useState<Places>();

  useEffect(() => {
    const look = () => void elsewhere(number).then(setPlaces, () => setPlaces(undefined));
    look();
    // Windows may take a moment to save it, and the user may delete it.
    const again = setTimeout(look, 3000);
    window.addEventListener("focus", look);
    const listening = onFiles(look);
    return () => {
      clearTimeout(again);
      window.removeEventListener("focus", look);
      void listening.then((stop) => stop());
    };
  }, [number]);

  if (!places?.file && !places?.history) return null;
  const show = (
    <button className="link" onClick={() => showOriginal(number).catch(onError)}>
      Show it
    </button>
  );
  const uploads = places.uploaded && ", which OneDrive uploads";
  return (
    <section>
      {places.file === "screenshots" && (
        <p>
          The original is in the Screenshots folder{uploads}. {show} or{" "}
          <button className="link" onClick={onReplace}>
            replace it with this one
          </button>
        </p>
      )}
      {places.file === "originals" && (
        <p>
          The saved screenshot is a clean one now. The original is next to it, in the
          folder Originals{uploads}. {show}
        </p>
      )}
      {places.file === "bin" && (
        <p>
          The saved screenshot is a clean one now. The original is in the Recycle Bin.{" "}
          {show}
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
