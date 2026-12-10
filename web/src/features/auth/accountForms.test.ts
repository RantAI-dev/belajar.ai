import { describe, expect, test } from "bun:test";
import {
  noErrors,
  normalizeCode,
  validateActivate,
  validateNewPassword,
  validateSetup,
  validateTeacherSignup,
} from "./accountForms";

describe("account forms", () => {
  test("teacher signup: a code, a name, a username, a grade; the email may stay empty", () => {
    const good = {
      code: "ab3k9mnp",
      nickname: "Bu Ani",
      username: "bu.ani",
      email: "",
      password: "rahasia123",
      confirm: "rahasia123",
    };
    expect(noErrors(validateTeacherSignup(good, 7))).toBe(true);
    expect(Object.keys(validateTeacherSignup(good, null))).toEqual(["grade"]);
    expect(Object.keys(validateTeacherSignup({ ...good, email: "ani@" }, 7))).toEqual(["email"]);
    expect(Object.keys(validateTeacherSignup({ ...good, code: "AB3K" }, 7))).toEqual(["code"]);
    expect(Object.keys(validateTeacherSignup({ ...good, nickname: "  " }, 7))).toEqual([
      "nickname",
    ]);
  });

  test("a code is read in any case, with or without the dash or spaces", () => {
    expect(normalizeCode("ab3k9mnp")).toBe("AB3K-9MNP");
    expect(normalizeCode(" ab3k - 9mnp ")).toBe("AB3K-9MNP");
    expect(normalizeCode("AB3K-9MNP")).toBe("AB3K-9MNP");
    expect(normalizeCode("abc")).toBe("ABC");
  });

  test("activation: a username, an 8-character code and two matching passwords", () => {
    const good = {
      username: "budi",
      code: "ab3k-9mnp",
      password: "rahasia123",
      confirm: "rahasia123",
    };
    expect(noErrors(validateActivate(good))).toBe(true);
    expect(Object.keys(validateActivate({ ...good, username: " " }))).toEqual(["username"]);
    expect(Object.keys(validateActivate({ ...good, code: "AB3K" }))).toEqual(["code"]);
    expect(
      Object.keys(validateActivate({ ...good, password: "pendek", confirm: "pendek" })),
    ).toEqual(["password"]);
    expect(Object.keys(validateActivate({ ...good, confirm: "rahasia124" }))).toEqual(["confirm"]);
  });

  test("setup: every field, a real-looking email and a username the server accepts", () => {
    const good = {
      setupToken: "T373-S6XS",
      nickname: "Pemilik",
      username: "owner",
      email: "owner@sekolah.sch.id",
      password: "rahasia123",
      confirm: "rahasia123",
    };
    expect(noErrors(validateSetup(good))).toBe(true);
    expect(Object.keys(validateSetup({ ...good, setupToken: "" }))).toEqual(["setupToken"]);
    expect(Object.keys(validateSetup({ ...good, email: "owner@" }))).toEqual(["email"]);
    expect(Object.keys(validateSetup({ ...good, username: "o w" }))).toEqual(["username"]);
    expect(Object.keys(validateSetup({ ...good, nickname: "x".repeat(41) }))).toEqual(["nickname"]);
  });

  test("a forced change needs the current password and a new pair", () => {
    expect(
      noErrors(
        validateNewPassword({ current: "lama1234", password: "baru12345", confirm: "baru12345" }),
      ),
    ).toBe(true);
    expect(
      Object.keys(validateNewPassword({ current: "", password: "baru12345", confirm: "x" })),
    ).toEqual(["current", "confirm"]);
  });
});
