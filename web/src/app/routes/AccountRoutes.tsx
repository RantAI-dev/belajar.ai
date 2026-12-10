import { useEffect, useState } from "react";
import { useLocation } from "react-router";
import { api } from "../../contracts/client";
import {
  activateMessage,
  generalMessage,
  passwordChangeMessage,
  setupMessage,
} from "../../contracts/messages";
import {
  ActivateScreen,
  celebrateMs,
  type NewPasswordErrors,
  NewPasswordScreen,
  type SetupErrors,
  type SetupPhase,
  SetupScreen,
  type StageOutcome,
} from "../../features/auth";
import { useAuth } from "../session";

// After activation or setup the route guard moves the account on, like after a sign-in.

/** `/aktifkan?u=budi`: the printed slip carries the username, the student types the code. */
export function ActivateRoute() {
  const { search } = useLocation();
  const auth = useAuth();
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | undefined>(undefined);
  const [outcome, setOutcome] = useState<StageOutcome | undefined>(undefined);
  const next = (kind: StageOutcome["kind"]) =>
    setOutcome((o) => ({ kind, key: (o?.key ?? 0) + 1 }));
  const initialUsername = new URLSearchParams(search).get("u") ?? "";
  return (
    <ActivateScreen
      loginHref="/masuk"
      initialUsername={initialUsername}
      submitting={submitting}
      {...(error !== undefined ? { error } : {})}
      {...(outcome !== undefined ? { outcome } : {})}
      onSubmit={async (values) => {
        setSubmitting(true);
        const r = await api.post("/v1/auth/activate", values);
        if (r.ok) {
          next("success");
          await new Promise((done) => window.setTimeout(done, celebrateMs()));
          // The server already set the session cookie; loading it moves the guard on.
          await auth.refresh();
          return;
        }
        setSubmitting(false);
        const m = activateMessage(r.error);
        setError(m.form ?? Object.values(m.fields)[0]);
        next("failure");
      }}
    />
  );
}

const SETUP_FIELDS = ["setupToken", "nickname", "username", "email", "password"] as const;

const setupErrors = (fields: Partial<Record<string, string>>): SetupErrors => {
  const out: { -readonly [K in keyof SetupErrors]: SetupErrors[K] } = {};
  for (const f of SETUP_FIELDS) {
    const hint = fields[f];
    if (hint !== undefined) out[f] = hint;
  }
  return out;
};

/** `/setup`: open only while the app has no superadmin; afterwards it says so and links to Masuk. */
export function SetupRoute() {
  const auth = useAuth();
  const [phase, setPhase] = useState<SetupPhase>("checking");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | undefined>(undefined);
  const [serverErrors, setServerErrors] = useState<SetupErrors>({});

  useEffect(() => {
    let live = true;
    void api.get("/v1/setup").then((r) => {
      if (!live) return;
      if (r.ok) setPhase(r.value.needed ? "open" : "done");
      else if (r.error.status === 404) setPhase("done");
      else {
        // The form stays usable: the server checks the token on submit anyway.
        setPhase("open");
        setError(generalMessage(r.error));
      }
    });
    return () => {
      live = false;
    };
  }, []);

  return (
    <SetupScreen
      phase={phase}
      loginHref="/masuk"
      submitting={submitting}
      serverErrors={serverErrors}
      {...(error !== undefined ? { error } : {})}
      onSubmit={async (values) => {
        setSubmitting(true);
        const r = await auth.setup(values);
        setSubmitting(false);
        if (r.ok) return;
        if (r.error.status === 404) {
          setPhase("done");
          return;
        }
        const m = setupMessage(r.error);
        setServerErrors(setupErrors(m.fields));
        setError(m.form ?? undefined);
      }}
    />
  );
}

const PASSWORD_FIELDS: Readonly<Record<string, keyof NewPasswordErrors>> = {
  currentPassword: "current",
  newPassword: "password",
};

/** Stands in for every page while `mustChangePassword` is set. */
export function NewPasswordGate() {
  const auth = useAuth();
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | undefined>(undefined);
  const [serverErrors, setServerErrors] = useState<NewPasswordErrors>({});
  return (
    <NewPasswordScreen
      submitting={submitting}
      serverErrors={serverErrors}
      {...(error !== undefined ? { error } : {})}
      onLogout={() => void auth.logout()}
      onSubmit={async ({ current, next }) => {
        setSubmitting(true);
        const r = await api.post("/v1/auth/password", {
          currentPassword: current,
          newPassword: next,
        });
        if (r.ok) {
          // The server cleared the flag; loading the account again lets every page through.
          await auth.refresh();
          setSubmitting(false);
          return;
        }
        setSubmitting(false);
        const m = passwordChangeMessage(r.error);
        const mapped: { -readonly [K in keyof NewPasswordErrors]: NewPasswordErrors[K] } = {};
        for (const [field, hint] of Object.entries(m.fields)) {
          const key = PASSWORD_FIELDS[field];
          if (key !== undefined && hint !== undefined) mapped[key] = hint;
        }
        setServerErrors(mapped);
        setError(m.form ?? undefined);
      }}
    />
  );
}
