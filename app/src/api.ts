// What the pages can ask of the app: the commands in review.rs, settings.rs,
// autostart.rs, tray.rs and notice.rs, all in src-tauri/src.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** A part of a picture, in whole pixels. */
export interface Area {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Something private in a picture, and the boxes that hide it. */
export interface Found {
  name: string;
  boxes: Area[];
}

/** What the user wants hidden. */
export interface Choice {
  /** Things that were found, by their place in the list. */
  found: number[];
  /** Boxes the user drew. */
  own: Area[];
}

/**
 * Where the original of a picture is. If that's the app's memory, it was taken
 * off the clipboard. If it's a file, it was only saved and never copied, and
 * then it's away once a clean one has the file's place.
 */
export type Place = "clipboard" | "memory" | "file" | "away";

export interface Picture {
  kind: "checked";
  number: number;
  width: number;
  height: number;
  found: Found[];
  /** Why nobody knows what's private in it. */
  trouble: string | null;
  place: Place;
  hidden: Choice;
}

export type LastPicture = { kind: "none" } | { kind: "unchecked" } | Picture;

export const lastPicture = () => invoke<LastPicture>("last_picture");

/** Copies a made-up screenshot, which goes the way of every other. */
export const copyExample = () => invoke<void>("copy_example");

/**
 * The pixels of these areas, one after the other, with `hidden` painted over:
 * four bytes each.
 */
export const pixels = (number: number, hidden: Choice, areas: Area[]) =>
  invoke<ArrayBuffer>("pixels", { number, hidden, areas });

export const copyPicture = (number: number, hidden: Choice) =>
  invoke<void>("copy_picture", { number, hidden });

/** Returns the name of the file, and the folder it's in. */
export const savePicture = (number: number, hidden: Choice) =>
  invoke<{ name: string; folder: string }>("save_picture", { number, hidden });

export const showSaved = () => invoke<void>("show_saved");

/** Where the original of a picture may be, besides the clipboard. */
export interface Places {
  /** Windows' clipboard history is on, */
  history: boolean;
  /** and goes to the user's other devices. */
  synced: boolean;
  /**
   * It's a file: where Windows saved it, in the folder for originals, or in the
   * Recycle Bin. In the last two cases, a clean one has its place.
   */
  file: "screenshots" | "originals" | "bin" | null;
  /** OneDrive uploads that. */
  uploaded: boolean;
}

export const elsewhere = (number: number) => invoke<Places>("elsewhere", { number });

export const showOriginal = (number: number) => invoke<void>("show_original", { number });

/** Puts the picture with `hidden` painted over in the place of its file. */
export const replaceOriginal = (number: number, hidden: Choice) =>
  invoke<void>("replace_original", { number, hidden });

/** Calls `look` when the file of the last picture has changed. */
export const onFiles = (look: () => void) => listen("files", look);

/** What stays of a saved screenshot: a clean one, the original, or both. */
export type Keep = "both" | "clean" | "original";

export interface Settings {
  /** Whether nothing is hidden before the user says so. */
  askFirst: boolean;
  keep: Keep;
  /** Whether a screenshot stays on the clipboard when its file is deleted. */
  keepDeleted: boolean;
  /** The user's own words to hide. */
  words: string[];
}

export const loadSettings = () => invoke<Settings>("settings");

export const changeSettings = (settings: Settings) =>
  invoke<void>("change_settings", { settings });

/** Whether Windows starts the app when the user signs in. */
export const loadAutostart = () => invoke<boolean>("autostart");

export const changeAutostart = (on: boolean) => invoke<void>("change_autostart", { on });

export interface About {
  version: string;
  /** Then Windows gets newer versions by itself. */
  fromStore: boolean;
  /** Whether there's most likely a newer version. */
  isOld: boolean;
}

export const loadAbout = () => invoke<About>("about");

export type Page = "newest" | "mistake";

/** Opens a web page in the user's browser. */
export const openPage = (page: Page) => invoke<void>("open_page", { page });

/** Ends the app, and not only the window. */
export const quit = () => invoke<void>("quit");

/** What a notice says about the last picture. */
export interface NoticeText {
  /** What's private in it, one name for each thing. */
  names: string[];
  /** Why nobody knows what's private in it. */
  trouble: string | null;
  /** Whether it was only saved, and nothing is hidden yet. */
  saved: boolean;
  /** Why the file where it was saved still shows everything. */
  stays: string | null;
  /** How long it stays. */
  seconds: number;
}

/** Shows the notice, or closes it if there's nothing to say anymore. */
export const loadNotice = () => invoke<NoticeText | null>("notice");

/** Does what the user wants, and closes the notice. */
export const reply = (reply: "review" | "undo" | "nothing") =>
  invoke<void>("reply", { reply });

export const things = (count: number, kind = "thing") =>
  count === 1 ? `1 ${kind}` : `${count} ${kind}s`;

/** An error of the app as a sentence: it comes in lower case and with no period. */
export const sentence = (error: string) => `${error[0].toUpperCase()}${error.slice(1)}.`;

/** Something happened to a picture. */
export interface News {
  number: number;
  /** It's nowhere if the user has deleted the picture's file. */
  place: Place | "nowhere";
}

export const onNews = (tell: (news: News) => void) =>
  listen<News>("news", (event) => tell(event.payload));
