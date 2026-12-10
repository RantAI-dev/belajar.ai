import { describe, expect, test } from "bun:test";
import {
  type IssuedInvite,
  inviteDetail,
  inviteText,
  inviteUrl,
  type TeacherInvite,
} from "./invites";

const invite: TeacherInvite = {
  id: "i1",
  note: "Bu Ani",
  status: "pending",
  createdBy: "owner",
  createdAt: "2026-12-10T03:00:00.000Z",
  expiresAt: "2026-12-17T03:00:00.000Z",
  usedAt: null,
  usedBy: null,
};

describe("invites", () => {
  test("the link carries the code and the text says how long it works", () => {
    expect(inviteUrl("https://x.test/daftar/guru", "AB3K-9MNP")).toBe(
      "https://x.test/daftar/guru?kode=AB3K-9MNP",
    );
    const issued: IssuedInvite = { invite, code: "AB3K-9MNP" };
    const text = inviteText("https://x.test/daftar/guru", issued);
    expect(text).toContain("Kode: AB3K-9MNP");
    expect(text).toContain("?kode=AB3K-9MNP");
    expect(text).toContain("satu akun");
  });

  test("the detail line follows the status", () => {
    expect(inviteDetail(invite)).toStartWith("Berlaku sampai");
    expect(inviteDetail({ ...invite, status: "used", usedBy: "bu.ani" })).toBe(
      "Dipakai oleh bu.ani",
    );
    expect(inviteDetail({ ...invite, status: "revoked" })).toStartWith("Dibuat");
  });
});
