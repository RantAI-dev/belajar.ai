import { api } from "../../contracts/client";
import {
  generalMessage,
  joinClassMessage,
  passwordChangeMessage,
  profileMessage,
} from "../../contracts/messages";
import { err, ok } from "../../contracts/result";
import { AkunScreen } from "../../features/akun";
import { useHeaderStats } from "../headerStats";
import { isAdmin, isTeacher, useAuth } from "../session";
import { useTheme } from "../theme";

export function AkunRoute() {
  const auth = useAuth();
  const stats = useHeaderStats();
  const theme = useTheme();
  const { student } = auth;
  // RequireSession renders this route only for a signed-in student.
  if (student === null) return null;
  return (
    <AkunScreen
      {...(isAdmin(student) ? { adminHref: "/admin" } : {})}
      {...(isTeacher(student)
        ? { guruHref: "/guru" }
        : {
            onJoinClass: async (code: string) => {
              const r = await api.post("/v1/classes/join", { code });
              return r.ok ? ok({ name: r.value.name }) : err(joinClassMessage(r.error));
            },
          })}
      view={{
        nickname: student.nickname,
        username: student.username,
        grade: student.grade,
        stars: stats.stars,
        streakDays: stats.streakDays,
        theme: theme.preference,
      }}
      onSaveProfile={async (p) => {
        const r = await auth.updateProfile(p);
        return r.ok ? ok(undefined) : err(profileMessage(r.error));
      }}
      onChangePassword={async ({ current, next }) => {
        const r = await api.post("/v1/auth/password", {
          currentPassword: current,
          newPassword: next,
        });
        return r.ok ? ok(undefined) : err(passwordChangeMessage(r.error));
      }}
      onThemeChange={async (next) => {
        const r = await theme.setPreference(next);
        return r.ok ? ok(undefined) : err(profileMessage(r.error));
      }}
      onLogout={async () => {
        const r = await auth.logout();
        return r.ok ? ok(undefined) : err({ form: generalMessage(r.error), fields: {} });
      }}
    />
  );
}
