import { describe, expect, it } from "vitest";
import { formatDuration, buildAlbums, toTrack } from "./library";

describe("formatDuration", () => {
  it("formats ms as m:ss", () => {
    expect(formatDuration(0)).toBe("0:00");
    expect(formatDuration(61000)).toBe("1:01");
    expect(formatDuration(243000)).toBe("4:03");
  });
});

describe("buildAlbums/toTrack", () => {
  it("groups tracks into albums", () => {
    const tracks = [
      toTrack({
        id: "1",
        path: "1",
        title: "A",
        artist: "X",
        album: "AL",
        durationMs: 1000,
        codec: "FLAC",
        art: "sunset",
      }),
      toTrack({
        id: "2",
        path: "2",
        title: "B",
        artist: "X",
        album: "AL",
        durationMs: 1000,
        codec: "FLAC",
        art: "sunset",
      }),
      toTrack({
        id: "3",
        path: "3",
        title: "C",
        artist: "Y",
        album: "BL",
        durationMs: 1000,
        codec: "MP3",
        art: "mint",
      }),
    ];
    const albums = buildAlbums(tracks);
    expect(albums).toHaveLength(2);
    expect(albums[0].title).toBe("AL");
  });
});
