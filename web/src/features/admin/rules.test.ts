import { describe, expect, test } from "bun:test";
import {
  type AdminUser,
  assignableRoles,
  auditDetail,
  auditLabel,
  auditPerson,
  canChangeRoleOrStatus,
  canManage,
  canManageAccess,
  canReadAudit,
  formatWhen,
} from "./rules";

const user = (id: string, role: AdminUser["role"]): AdminUser => ({
  id,
  role,
  status: "active",
  username: id,
  nickname: id,
  grade: 7,
  createdAt: "2026-12-10T08:00:00.000Z",
});

describe("admin rules", () => {
  test("an admin hands out student and teacher only; a superadmin every role", () => {
    expect(assignableRoles("admin")).toEqual(["student", "teacher"]);
    expect(assignableRoles("superadmin")).toEqual(["student", "teacher", "admin", "superadmin"]);
    expect(assignableRoles("teacher")).toEqual([]);
    expect(assignableRoles("student")).toEqual([]);
  });

  test("an admin never manages another admin or a superadmin", () => {
    expect(canManage("admin", "teacher")).toBe(true);
    expect(canManage("admin", "admin")).toBe(false);
    expect(canManage("admin", "superadmin")).toBe(false);
    expect(canManage("superadmin", "superadmin")).toBe(true);
  });

  test("nobody changes their own role or status", () => {
    expect(canChangeRoleOrStatus("superadmin", "me", user("me", "superadmin"))).toBe(false);
    expect(canChangeRoleOrStatus("superadmin", "me", user("other", "superadmin"))).toBe(true);
    expect(canChangeRoleOrStatus("admin", "me", user("other", "admin"))).toBe(false);
  });

  test("only a superadmin reads the audit", () => {
    expect(canReadAudit("superadmin")).toBe(true);
    expect(canReadAudit("admin")).toBe(false);
    expect(canManageAccess("superadmin")).toBe(true);
    expect(canManageAccess("admin")).toBe(false);
  });

  test("audit actions read in Indonesian; an unknown one stays as the server names it", () => {
    expect(auditLabel("user.created")).toBe("Akun dibuat");
    expect(auditLabel("key.revoked")).toBe("key.revoked");
  });

  test("an audit row names people by username and its change in words", () => {
    expect(auditPerson("budi", "01a25f1b-0000")).toBe("@budi");
    expect(auditPerson(null, "01a25f1b-0000-7000")).toBe("01a25f1b");
    expect(auditPerson(null, null)).toBe("sistem");
    expect(auditDetail({ role: "admin", fields: ["role", "nickname"] })).toBe(
      "Peran: Admin · Diubah: nama panggilan",
    );
    expect(auditDetail({ status: "disabled", fields: ["status"] })).toBe("Status: Nonaktif");
    expect(auditDetail({ purpose: "reset" })).toBe("Kode atur ulang");
    expect(auditDetail({ other: 1 })).toBe("other: 1");
    expect(auditDetail(null)).toBe("");
    expect(
      auditDetail({
        tenant: "sekolah-a",
        label: "Kelas 7",
        keyPrefix: "abcdefgh",
        grade: 7,
        capability: "practice",
      }),
    ).toBe(
      "Tenant: sekolah-a · Label: Kelas 7 · Asisten: Latihan · Kelas 7 · Kunci: bek_abcdefgh…",
    );
    // Stored detail comes back with its keys sorted; the reading order does not depend on that.
    expect(auditDetail({ capability: "ask", label: "x", tenant: "t" })).toBe(
      "Tenant: t · Label: x · Asisten: Tanya",
    );
    expect(auditLabel("engine.key_revoked")).toBe("Kunci API dicabut");
  });

  test("times show in Jakarta", () => {
    // 08:07 UTC is 15:07 in Jakarta.
    expect(formatWhen("2026-12-10T08:07:00.000Z")).toContain("15.07");
    expect(formatWhen("bukan tanggal")).toBe("bukan tanggal");
  });
});
