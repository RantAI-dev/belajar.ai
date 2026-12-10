// Who may do what on the admin pages, and how roles and states read. The server enforces every
// rule (belajar-core `roles`); this copy only decides which controls to offer.
import type { components } from "../../contracts/api.gen";
import { CAPABILITY_LABEL, isCapability, keyPreview } from "./access";

export type Role = components["schemas"]["RoleDto"];
export type AccountStatus = components["schemas"]["AccountStatusDto"];
export type AdminUser = components["schemas"]["AdminUserDto"];
export type AuditEntry = components["schemas"]["AuditEntryDto"];
export type IssuedCode = {
  readonly username: string;
  readonly code: string;
  readonly expiresAt: string;
  readonly purpose: components["schemas"]["CodePurposeDto"];
};

export const ROLES: readonly Role[] = ["student", "teacher", "admin", "superadmin"];
export const STATUSES: readonly AccountStatus[] = ["active", "pending_setup", "disabled"];

export const ROLE_LABEL: Readonly<Record<Role, string>> = {
  student: "Siswa",
  teacher: "Guru",
  admin: "Admin",
  superadmin: "Superadmin",
};

export const STATUS_LABEL: Readonly<Record<AccountStatus, string>> = {
  active: "Aktif",
  pending_setup: "Menunggu aktivasi",
  disabled: "Nonaktif",
};

export const isRole = (value: string): value is Role =>
  (ROLES as readonly string[]).includes(value);
export const isStatus = (value: string): value is AccountStatus =>
  (STATUSES as readonly string[]).includes(value);

/** Roles this actor may hand out, on a new account or a change: an admin only students and teachers. */
export const assignableRoles = (actor: Role): readonly Role[] => {
  if (actor === "superadmin") return ROLES;
  if (actor === "admin") return ["student", "teacher"];
  return [];
};

/** Whether this actor may change or hand codes to an account with this role. */
export const canManage = (actor: Role, target: Role): boolean =>
  assignableRoles(actor).includes(target);

/** Nobody changes their own role or status: another superadmin must. */
export const canChangeRoleOrStatus = (actor: Role, actorId: string, target: AdminUser): boolean =>
  actorId !== target.id && canManage(actor, target.role);

export const canReadAudit = (actor: Role): boolean => actor === "superadmin";

/** Engine tenants and keys open the engine to outside callers: superadmins only. */
export const canManageAccess = (actor: Role): boolean => actor === "superadmin";

const AUDIT_LABEL: Readonly<Record<string, string>> = {
  "setup.completed": "Setup awal selesai",
  "user.created": "Akun dibuat",
  "user.code_issued": "Kode dibuat",
  "user.updated": "Akun diubah",
  "engine.tenant_created": "Tenant engine dibuat",
  "engine.key_created": "Kunci API dibuat",
  "engine.key_revoked": "Kunci API dicabut",
  "eval.run_queued": "Run eval dijalankan",
  "eval.case_reviewed": "Kasus eval ditandai",
  "eval.review_cleared": "Tanda kasus eval dihapus",
  "class.student_added": "Siswa ditambahkan ke kelas",
  "class.student_removed": "Siswa dikeluarkan dari kelas",
  "invite.created": "Undangan guru dibuat",
  "invite.revoked": "Undangan guru dicabut",
  "invite.used": "Guru mendaftar dengan undangan",
};

/** An audit action in words; an action this page does not know yet shows as the server names it. */
export const auditLabel = (action: string): string => AUDIT_LABEL[action] ?? action;

/** "@budi", or, for a row whose account is gone, the start of its id; nobody acting is the system. */
export const auditPerson = (
  username: string | null | undefined,
  id: string | null | undefined,
): string => {
  if (username) return `@${username}`;
  return id ? id.slice(0, 8) : "sistem";
};

const FIELD_LABEL: Readonly<Record<string, string>> = {
  nickname: "nama panggilan",
  grade: "kelas",
  email: "email",
  role: "peran",
  status: "status",
};

const DETAIL_ORDER = [
  "tenant",
  "label",
  "capability",
  "grade",
  "keyPrefix",
  "role",
  "status",
  "purpose",
  "fields",
];

/** A row's detail in words: `{ role: "admin", fields: ["role"] }` → `Peran: Admin`. */
export const auditDetail = (detail: unknown): string => {
  if (typeof detail !== "object" || detail === null) return "";
  const parts: string[] = [];
  // The database stores detail keys sorted; read them in the order a person scans a change.
  const rank = (key: string) => {
    const i = DETAIL_ORDER.indexOf(key);
    return i === -1 ? DETAIL_ORDER.length : i;
  };
  const entries = Object.entries(detail).sort(([a], [b]) => rank(a) - rank(b));
  for (const [key, value] of entries) {
    if (key === "role" && typeof value === "string" && isRole(value)) {
      parts.push(`Peran: ${ROLE_LABEL[value]}`);
    } else if (key === "status" && typeof value === "string" && isStatus(value)) {
      parts.push(`Status: ${STATUS_LABEL[value]}`);
    } else if (key === "capability" && typeof value === "string" && isCapability(value)) {
      parts.push(`Asisten: ${CAPABILITY_LABEL[value]}`);
    } else if (key === "keyPrefix" && typeof value === "string") {
      parts.push(`Kunci: ${keyPreview(value)}`);
    } else if (key === "grade" && typeof value === "number") {
      parts.push(`Kelas ${value}`);
    } else if ((key === "tenant" || key === "label") && typeof value === "string") {
      parts.push(`${key === "tenant" ? "Tenant" : "Label"}: ${value}`);
    } else if (key === "purpose") {
      parts.push(value === "reset" ? "Kode atur ulang" : "Kode aktivasi");
    } else if (key === "fields" && Array.isArray(value)) {
      // Role and status already show with their new value; name only the other fields.
      const rest = value.filter(
        (f): f is string => typeof f === "string" && f !== "role" && f !== "status",
      );
      if (rest.length > 0) parts.push(`Diubah: ${rest.map((f) => FIELD_LABEL[f] ?? f).join(", ")}`);
    } else {
      parts.push(`${key}: ${typeof value === "string" ? value : JSON.stringify(value)}`);
    }
  }
  return parts.join(" · ");
};

const WHEN = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: "Asia/Jakarta",
});

/** "17 Des 2026, 15.07" in Jakarta time, the zone every school here keeps. */
export const formatWhen = (iso: string): string => {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : WHEN.format(d);
};
