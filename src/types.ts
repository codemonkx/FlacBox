export type ViewId =
  | "recent"
  | "albums"
  | "artists"
  | "songs"
  | "now-playing"
  | "settings";

export type ArtVariant =
  | "sunset"
  | "blonde"
  | "currents"
  | "after-hours"
  | "orange"
  | "spaces"
  | "violet"
  | "gold"
  | "mint"
  | "ember"
  | "ocean";

export interface Track {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: string;
  codec: string;
  art: ArtVariant;
  plays?: number;
  favorite?: boolean;
}

export interface Album {
  id: string;
  title: string;
  artist: string;
  codec: string;
  art: ArtVariant;
}
