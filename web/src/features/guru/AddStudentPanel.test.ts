import { describe, expect, test } from "bun:test";
import { usernameFrom } from "./AddStudentPanel";

describe("usernameFrom", () => {
  test("lowercases, joins words with dots and drops accents and stray marks", () => {
    expect(usernameFrom("Budi Santoso")).toBe("budi.santoso");
    expect(usernameFrom("  Ané  O'Neil! ")).toBe("ane.o.neil");
    expect(usernameFrom("")).toBe("");
  });
});
