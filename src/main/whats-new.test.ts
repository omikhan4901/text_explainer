import { strings } from "../i18n";
import { ENTRIES, NEWEST, unseen, type Entry } from "./whats-new";

const entry = (id: string): Entry => ({ id, items: [`news ${id}`] });

test("entries are newest first, with date ids that sort as text", () => {
  expect(ENTRIES.length).toBeGreaterThan(0);
  for (const e of ENTRIES) {
    // The same rule the Rust side keeps (settings.rs): a date, then a letter for a second one that day.
    expect(e.id).toMatch(/^\d{4}-\d{2}-\d{2}[a-z]?$/);
    expect(Number.isNaN(new Date(`${e.id.slice(0, 10)}T12:00:00`).getTime())).toBe(false);
    expect(e.items.length).toBeGreaterThan(0);
  }
  for (let i = 1; i < ENTRIES.length; i++) expect(ENTRIES[i - 1]!.id > ENTRIES[i]!.id).toBe(true);
  expect(NEWEST).toBe(ENTRIES[0]!.id);
});

test("only news newer than the last seen shows, newest first, at most three", () => {
  const list = ["2027-03-01", "2027-02-01b", "2027-02-01", "2027-01-01", "2026-12-03"].map(entry);
  expect(unseen(list, "2027-03-01")).toEqual([]);
  expect(unseen(list, "2027-02-01").map((e) => e.id)).toEqual(["2027-03-01", "2027-02-01b"]);
  // Nothing seen yet (had the app before this existed): the latest few, not the whole history.
  expect(unseen(list, "").map((e) => e.id)).toEqual(["2027-03-01", "2027-02-01b", "2027-02-01"]);
  // A seen id newer than every entry (a newer version, then going back) shows nothing.
  expect(unseen(list, "9999-12-31")).toEqual([]);
});

test("dates read as words", () => {
  expect(strings.whatsNew.date("2026-12-03")).toBe("3 December 2026");
  expect(strings.whatsNew.date("2026-12-03b")).toBe("3 December 2026");
});
