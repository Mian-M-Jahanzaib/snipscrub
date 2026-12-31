// What the page can ask of the app: the commands in review.rs and settings.rs,
// both in src-tauri/src.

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

export interface Picture {
  kind: "checked";
  number: number;
  width: number;
  height: number;
  found: Found[];
  /** Why nobody knows what's private in it. */
  trouble: string | null;
  /** Whether the original is on the clipboard. */
  stays: boolean;
  hidden: Choice;
}

export type LastPicture = { kind: "none" } | { kind: "unchecked" } | Picture;

export const lastPicture = () => invoke<LastPicture>("last_picture");

/**
 * The pixels of these areas, one after the other, with `hidden` painted over:
 * four bytes each.
 */
export const pixels = (number: number, hidden: Choice, areas: Area[]) =>
  invoke<ArrayBuffer>("pixels", { number, hidden, areas });

export const copyPicture = (number: number, hidden: Choice) =>
  invoke<void>("copy_picture", { number, hidden });

/** Returns the name of the new file. */
export const savePicture = (number: number, hidden: Choice) =>
  invoke<string>("save_picture", { number, hidden });

export const showSaved = () => invoke<void>("show_saved");

/** Where the original of a picture may be, besides the clipboard. */
export interface Places {
  /** Windows' clipboard history is on, */
  history: boolean;
  /** and goes to the user's other devices. */
  synced: boolean;
  /** It's in the folder for screenshots, */
  saved: boolean;
  /** and OneDrive uploads that. */
  uploaded: boolean;
}

export const elsewhere = (number: number) => invoke<Places>("elsewhere", { number });

export const showOriginal = (number: number) => invoke<void>("show_original", { number });

export interface Settings {
  /** Whether nothing is hidden before the user says so. */
  askFirst: boolean;
  /** The user's own words to hide. */
  words: string[];
}

export const loadSettings = () => invoke<Settings>("settings");

export const changeSettings = (settings: Settings) =>
  invoke<void>("change_settings", { settings });

/** An error of the app as a sentence: it comes in lower case and with no period. */
export const sentence = (error: string) => `${error[0].toUpperCase()}${error.slice(1)}.`;

/** Something happened to a picture. */
export interface News {
  number: number;
  /** Whether the original is on the clipboard now. */
  stays: boolean;
}

export const onNews = (tell: (news: News) => void) =>
  listen<News>("news", (event) => tell(event.payload));
