// The Indonesian sentence for each problem, chosen by `code`. The server's English `message` is
// for logs and developers; a student never sees it.
import type { ApiProblem } from "./problem";

export const MESSAGES = {
  wrongCredentials: "Nama pengguna atau kata sandi salah.",
  usernameTaken: "Nama pengguna ini sudah dipakai. Coba nama lain.",
  wrongCurrentPassword: "Kata sandi lama salah.",
  network: "Tidak bisa terhubung. Periksa internetmu, lalu coba lagi.",
  generic: "Ada yang tidak beres di pihak kami. Coba lagi sebentar lagi.",
  busy: "Lagi ada gangguan sebentar. Coba lagi dalam beberapa saat, ya.",
  checkFields: "Ada isian yang perlu diperbaiki.",
} as const;

/** "Terlalu banyak percobaan. Coba lagi dalam 2 menit." Unknown wait reads as one minute. */
export const rateLimitMessage = (retryAfterSeconds: number | null): string => {
  const minutes = Math.max(1, Math.ceil((retryAfterSeconds ?? 60) / 60));
  return `Terlalu banyak percobaan. Coba lagi dalam ${minutes} menit.`;
};

/** Field names as the server names them (the JSON Pointer without its slash). */
export type FieldName =
  | "username"
  | "password"
  | "nickname"
  | "grade"
  | "currentPassword"
  | "newPassword";

// Lengths mirror rust/crates/server/src/routes/auth.rs and me.rs.
const FIELD_HINTS: Readonly<Record<FieldName, Readonly<Record<string, string>>>> = {
  username: {
    required: "Tulis nama penggunamu.",
    too_short: "Nama pengguna minimal 3 karakter.",
    too_long: "Nama pengguna paling panjang 32 karakter.",
    invalid_format: "Pakai huruf, angka, titik atau garis bawah saja.",
  },
  password: {
    required: "Tulis kata sandimu.",
    too_short: "Kata sandi minimal 8 karakter.",
    too_long: "Kata sandi paling panjang 128 karakter.",
  },
  newPassword: {
    required: "Tulis kata sandi barumu.",
    too_short: "Kata sandi baru minimal 8 karakter.",
    too_long: "Kata sandi baru paling panjang 128 karakter.",
  },
  currentPassword: { required: "Tulis kata sandimu yang sekarang." },
  nickname: {
    required: "Tulis nama panggilanmu, ya.",
    too_short: "Tulis nama panggilanmu, ya.",
    too_long: "Nama panggilan paling panjang 40 huruf.",
  },
  grade: { required: "Pilih kelasmu dulu.", out_of_range: "Pilih kelas 1 sampai 12." },
};

const CODE_HINTS: Readonly<Record<string, string>> = {
  required: "Bagian ini wajib diisi.",
  too_short: "Isiannya terlalu pendek.",
  too_long: "Isiannya terlalu panjang.",
  invalid_format: "Bentuk isiannya belum benar.",
  out_of_range: "Nilainya di luar batas.",
};

const isFieldName = (name: string): name is FieldName => Object.hasOwn(FIELD_HINTS, name);

/** A short hint for one bad field. */
export const fieldHint = (field: string, code: string): string => {
  const name = field.replace(/^\//, "");
  const specific = isFieldName(name) ? FIELD_HINTS[name][code] : undefined;
  return specific ?? CODE_HINTS[code] ?? CODE_HINTS.invalid_format ?? MESSAGES.generic;
};

/** Every bad field's hint, keyed by field name (`username`, not `/username`). */
export const fieldHints = (problem: ApiProblem): Partial<Record<string, string>> => {
  const out: Record<string, string> = {};
  for (const [field, code] of Object.entries(problem.fieldErrors)) {
    out[field.replace(/^\//, "")] = fieldHint(field, code);
  }
  return out;
};

/** The sentence for codes every screen treats the same. */
export const generalMessage = (problem: ApiProblem): string => {
  if (problem.code === "network") return MESSAGES.network;
  if (problem.code === "rate_limited") return rateLimitMessage(problem.retryAfterSeconds);
  if (problem.code === "invalid_request") return MESSAGES.checkFields;
  // A dependency is briefly down or slow: retrying helps, and nothing is wrong with the question.
  if (problem.code === "unavailable" || problem.code === "timeout") return MESSAGES.busy;
  return MESSAGES.generic;
};

/** What a screen shows: one sentence for the form and/or hints next to fields. */
export type FormMessage = {
  readonly form: string | null;
  readonly fields: Partial<Record<string, string>>;
};

const formOnly = (form: string): FormMessage => ({ form, fields: {} });

/** A form's message: invalid fields go next to their inputs; everything else is one sentence. */
const formMessage = (
  problem: ApiProblem,
  special: Partial<Record<string, string>>,
): FormMessage => {
  const s = special[problem.code];
  if (s !== undefined) return formOnly(s);
  if (problem.code === "invalid_request" && Object.keys(problem.fieldErrors).length > 0) {
    return { form: null, fields: fieldHints(problem) };
  }
  return formOnly(generalMessage(problem));
};

export const loginMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, { unauthenticated: MESSAGES.wrongCredentials });

export const registerMessage = (problem: ApiProblem): FormMessage =>
  problem.code === "conflict"
    ? { form: null, fields: { username: MESSAGES.usernameTaken } }
    : formMessage(problem, {});

export const profileMessage = (problem: ApiProblem): FormMessage => formMessage(problem, {});

export const passwordChangeMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, { permission_denied: MESSAGES.wrongCurrentPassword });

/** A wrong, used or expired code, or a username without one, all read the same: no enumeration. */
export const ACTIVATE_FAILED =
  "Kode atau nama pengguna tidak cocok, atau kodenya sudah kedaluwarsa. Minta kode baru ke guru atau admin.";

export const activateMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, { unauthenticated: ACTIVATE_FAILED });

export const setupMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, {
    unauthenticated: "Token setup tidak cocok. Salin lagi dari log server, tanpa spasi tambahan.",
    not_found: "Aplikasi ini sudah disiapkan. Masuk dengan akun superadmin.",
    conflict: "Nama pengguna atau email ini sudah dipakai.",
  });

/** Creating an account from the admin pages. */
export const adminCreateMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, {
    conflict: "Nama pengguna atau email ini sudah dipakai akun lain.",
    permission_denied: "Peran ini hanya bisa dibuat oleh superadmin.",
  });

/** Creating an engine tenant or key from the access page. */
export const accessMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, {
    conflict: "Slug ini sudah dipakai tenant lain. Pilih slug lain.",
    not_found: "Tenant ini tidak ditemukan di engine. Muat ulang halaman.",
  });

/** Starting an eval run, or marking one of its cases, from the QA page. */
export const evalMessage = (problem: ApiProblem): string => {
  if (problem.code === "eval_run_active")
    return "Masih ada run yang berjalan. Tunggu sampai selesai.";
  if (problem.code === "eval_disabled") return "Worker eval belum dipasang di server ini.";
  if (problem.code === "not_found")
    return "Run atau kasus ini sudah tidak ada. Muat ulang halaman.";
  return generalMessage(problem);
};

/** Changing an account, or handing out a code, from the admin pages. */
export const adminChangeMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, {
    conflict: "Harus selalu ada minimal satu superadmin aktif.",
    permission_denied: "Kamu tidak punya izin untuk mengubah akun ini.",
    not_found: "Akun ini sudah tidak ada. Muat ulang daftarnya.",
  });

/** Adding a student, giving them a code, or making an assignment from the teacher pages. */
export const teacherMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, {
    conflict: "Nama pengguna ini sudah dipakai. Coba tambahkan angka atau inisial.",
    permission_denied: "Akun ini bukan akun siswa, jadi kodenya hanya bisa dibuat admin.",
    not_found: "Kelas atau siswa ini sudah tidak ada. Muat ulang halaman.",
  });

/** A student typing a class code under Akun. */
export const joinClassMessage = (problem: ApiProblem): FormMessage =>
  problem.code === "invalid_request"
    ? { form: null, fields: { code: "Kode kelas terdiri dari 8 huruf dan angka, mis. AB12-CD34." } }
    : formMessage(problem, {
        not_found: "Kode kelas tidak dikenal. Cek lagi ke gurumu.",
        permission_denied: "Hanya akun siswa yang bisa bergabung ke kelas.",
      });

/** Making or changing an assignment from the teacher pages. */
export const assignmentMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, {
    conflict:
      "Sudah ada siswa yang mulai mengerjakan, jadi soalnya tidak bisa diganti. Judul dan tenggat tetap bisa diubah.",
    not_found: "Tugas ini sudah tidak ada. Muat ulang halaman.",
  });

/** A teacher signing up with an invitation code. A bad code never says which way it is bad. */
export const teacherSignupMessage = (problem: ApiProblem): FormMessage =>
  formMessage(problem, {
    unauthenticated:
      "Kode undangan tidak cocok, sudah dipakai, atau sudah tidak berlaku. Minta kode baru ke admin.",
    conflict: "Nama pengguna atau email ini sudah dipakai akun lain. Pilih yang lain.",
  });

/** Making or revoking a teacher invitation from the admin pages. */
export const inviteMessage = (problem: ApiProblem): string => {
  if (problem.code === "conflict") return "Undangan ini sudah dipakai, jadi tidak bisa dicabut.";
  if (problem.code === "not_found") return "Undangan ini sudah tidak ada. Muat ulang halaman.";
  return generalMessage(problem);
};
