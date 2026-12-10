import { useState } from "react";
import { useLocation, useNavigate } from "react-router";
import { api } from "../../contracts/client";
import { teacherSignupMessage } from "../../contracts/messages";
import { type TeacherSignupErrors, TeacherSignupScreen } from "../../features/auth";
import { RETURN_PARAM } from "../guard";
import { useAuth } from "../session";

const FIELDS = ["code", "nickname", "username", "email", "grade", "password"] as const;

const fieldErrors = (fields: Partial<Record<string, string>>): TeacherSignupErrors => {
  const out: { -readonly [K in keyof TeacherSignupErrors]: TeacherSignupErrors[K] } = {};
  for (const f of FIELDS) {
    const hint = fields[f];
    if (hint !== undefined) out[f] = hint;
  }
  return out;
};

/** `/daftar/guru?kode=AB3K-9MNP`: a teacher an admin invited makes their account, then lands in /guru. */
export function TeacherSignupRoute() {
  const { search, pathname } = useLocation();
  const navigate = useNavigate();
  const auth = useAuth();
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | undefined>(undefined);
  const [serverErrors, setServerErrors] = useState<TeacherSignupErrors>({});
  const initialCode = new URLSearchParams(search).get("kode") ?? "";
  return (
    <TeacherSignupScreen
      loginHref="/masuk"
      initialCode={initialCode}
      submitting={submitting}
      serverErrors={serverErrors}
      {...(error !== undefined ? { error } : {})}
      onSubmit={async (values) => {
        setSubmitting(true);
        setError(undefined);
        setServerErrors({});
        const r = await api.post("/v1/auth/teacher-signup", values);
        if (r.ok) {
          // The guard sends a signed-in account to `?ke=`; a new teacher starts in their area.
          navigate(`${pathname}?${RETURN_PARAM}=${encodeURIComponent("/guru")}`, {
            replace: true,
          });
          await auth.refresh();
          return;
        }
        setSubmitting(false);
        const m = teacherSignupMessage(r.error);
        setServerErrors(fieldErrors(m.fields));
        setError(m.form ?? undefined);
      }}
    />
  );
}
