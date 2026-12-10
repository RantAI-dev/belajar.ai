// Friendly checks for the account forms that are not sign-up: activation with a code, the
// first-run setup and the forced password change. The server has the final word on each.
import { NICKNAME_MAX, PASSWORD_MIN, USERNAME_PATTERN } from "./validate";

type Errors<K extends string> = Partial<Record<K, string>>;

/** An activation or reset code as typed: any case, spaces or dashes. `ab3k 9mnp` → `AB3K-9MNP`. */
export const normalizeCode = (raw: string): string => {
  const plain = raw.replace(/[\s-]/g, "").toUpperCase();
  return plain.length === 8 ? `${plain.slice(0, 4)}-${plain.slice(4)}` : plain;
};

/** Eight characters once spaces and dashes are gone: the server's code length. */
const isCodeShaped = (raw: string): boolean =>
  /^[A-Z0-9]{8}$/.test(raw.replace(/[\s-]/g, "").toUpperCase());

const passwordPair = (password: string, confirm: string): Errors<"password" | "confirm"> => {
  if (password.length < PASSWORD_MIN) {
    return { password: `Kata sandi minimal ${PASSWORD_MIN} karakter.` };
  }
  if (confirm !== password) return { confirm: "Kedua kata sandi belum sama. Ketik ulang, ya." };
  return {};
};

export type ActivateValues = {
  readonly username: string;
  readonly code: string;
  readonly password: string;
  readonly confirm: string;
};
export type ActivateErrors = Errors<keyof ActivateValues>;

export const validateActivate = (v: ActivateValues): ActivateErrors => ({
  ...(v.username.trim().length === 0 ? { username: "Tulis nama penggunamu." } : {}),
  ...(isCodeShaped(v.code) ? {} : { code: "Kodenya 8 huruf dan angka, seperti AB3K-9MNP." }),
  ...passwordPair(v.password, v.confirm),
});

export type SetupValues = {
  readonly setupToken: string;
  readonly nickname: string;
  readonly username: string;
  readonly email: string;
  readonly password: string;
  readonly confirm: string;
};
export type SetupErrors = Errors<keyof SetupValues>;

export const validateSetup = (v: SetupValues): SetupErrors => {
  const nickname = v.nickname.trim();
  return {
    ...(v.setupToken.trim().length === 0
      ? { setupToken: "Salin token dari log server, lalu tempel di sini." }
      : {}),
    ...(nickname.length === 0
      ? { nickname: "Tulis nama yang mau ditampilkan." }
      : nickname.length > NICKNAME_MAX
        ? { nickname: `Paling panjang ${NICKNAME_MAX} huruf.` }
        : {}),
    ...(USERNAME_PATTERN.test(v.username.trim())
      ? {}
      : { username: "Pakai 3–32 huruf, angka, titik atau garis bawah, tanpa spasi." }),
    ...(/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v.email.trim())
      ? {}
      : { email: "Tulis alamat email yang lengkap, misalnya nama@sekolah.sch.id." }),
    ...passwordPair(v.password, v.confirm),
  };
};

export type TeacherSignupValues = {
  readonly code: string;
  readonly nickname: string;
  readonly username: string;
  /** May be empty: a second way to sign in, nothing more. */
  readonly email: string;
  readonly password: string;
  readonly confirm: string;
};
export type TeacherSignupErrors = Errors<keyof TeacherSignupValues | "grade">;

export const validateTeacherSignup = (
  v: TeacherSignupValues,
  grade: number | null,
): TeacherSignupErrors => {
  const nickname = v.nickname.trim();
  const email = v.email.trim();
  return {
    ...(isCodeShaped(v.code)
      ? {}
      : { code: "Kode undangan 8 huruf dan angka, seperti AB3K-9MNP." }),
    ...(nickname.length === 0
      ? { nickname: "Tulis nama yang mau ditampilkan ke siswa." }
      : nickname.length > NICKNAME_MAX
        ? { nickname: `Paling panjang ${NICKNAME_MAX} huruf.` }
        : {}),
    ...(USERNAME_PATTERN.test(v.username.trim())
      ? {}
      : { username: "Pakai 3–32 huruf, angka, titik atau garis bawah, tanpa spasi." }),
    ...(email === "" || /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)
      ? {}
      : { email: "Tulis alamat email yang lengkap, atau kosongkan saja." }),
    ...(grade === null ? { grade: "Pilih kelas yang paling sering kamu ajar." } : {}),
    ...passwordPair(v.password, v.confirm),
  };
};

export type NewPasswordValues = {
  readonly current: string;
  readonly password: string;
  readonly confirm: string;
};
export type NewPasswordErrors = Errors<keyof NewPasswordValues>;

export const validateNewPassword = (v: NewPasswordValues): NewPasswordErrors => ({
  ...(v.current.length === 0 ? { current: "Tulis kata sandimu yang sekarang." } : {}),
  ...passwordPair(v.password, v.confirm),
});

export const noErrors = (e: object): boolean => Object.keys(e).length === 0;
