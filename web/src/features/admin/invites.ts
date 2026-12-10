// Teacher invitations as the admin pages show them.
import type { components } from "../../contracts/api.gen";
import { formatWhen } from "./rules";

export type TeacherInvite = components["schemas"]["TeacherInviteDto"];
export type IssuedInvite = components["schemas"]["IssuedInviteDto"];
export type InviteStatus = TeacherInvite["status"];

export const INVITE_STATUS_LABEL: Readonly<Record<InviteStatus, string>> = {
  pending: "Belum dipakai",
  used: "Sudah dipakai",
  revoked: "Dicabut",
  expired: "Kedaluwarsa",
};

/** The sign-up link with the code filled in, so the teacher only chooses their own fields. */
export const inviteUrl = (signupBase: string, code: string): string =>
  `${signupBase}?kode=${encodeURIComponent(code)}`;

/** What an admin pastes into a chat with the teacher. */
export const inviteText = (signupBase: string, issued: IssuedInvite): string =>
  [
    "Undangan guru belajar.ai",
    `Kode: ${issued.code}`,
    `Daftar di ${inviteUrl(signupBase, issued.code)}`,
    `Berlaku sampai ${formatWhen(issued.invite.expiresAt)} WIB, untuk satu akun.`,
  ].join("\n");

/** The line under an invitation's note: who used it, or until when it works. */
export const inviteDetail = (invite: TeacherInvite): string => {
  if (invite.status === "used") {
    return invite.usedBy ? `Dipakai oleh ${invite.usedBy}` : "Sudah dipakai";
  }
  if (invite.status === "pending") return `Berlaku sampai ${formatWhen(invite.expiresAt)} WIB`;
  return `Dibuat ${formatWhen(invite.createdAt)} WIB`;
};
