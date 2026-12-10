import { useCallback } from "react";
import { Navigate, Route, Routes, useLocation, useParams } from "react-router";
import { api } from "../../contracts/client";
import {
  accessMessage,
  adminChangeMessage,
  adminCreateMessage,
  evalMessage,
  generalMessage,
  inviteMessage,
} from "../../contracts/messages";
import type { ApiProblem } from "../../contracts/problem";
import { err, ok } from "../../contracts/result";
import {
  type AccessProblem,
  AccessScreen,
  type AccessScreenProps,
  AdminLayout,
  type AdminTab,
  AuditScreen,
  type AuditScreenProps,
  canManageAccess,
  canReadAudit,
  EvalRunScreen,
  type EvalRunScreenProps,
  EvalRunsScreen,
  type EvalRunsScreenProps,
  InvitesScreen,
  type InvitesScreenProps,
  type NewAccount,
  ROLE_LABEL,
  type Role,
  type UserChanges,
  UsersScreen,
  type UsersScreenProps,
} from "../../features/admin";
import { isAdmin, useAuth } from "../session";
import { NotFound } from "./NotFound";

const ACTIVATE_PATH = "/aktifkan";

function UsersRoute({
  actorId,
  actorRole,
}: {
  readonly actorId: string;
  readonly actorRole: Role;
}) {
  const load = useCallback<UsersScreenProps["load"]>(async (query) => {
    const r = await api.get("/v1/admin/users", {
      query: {
        q: query.q.length > 0 ? query.q : undefined,
        role: query.role ?? undefined,
        status: query.status ?? undefined,
        cursor: query.cursor ?? undefined,
      },
    });
    return r.ok
      ? ok({ data: r.value.data, nextCursor: r.value.nextCursor ?? null })
      : err(generalMessage(r.error));
  }, []);

  const create = useCallback(async (a: NewAccount) => {
    const r = await api.post("/v1/admin/users", {
      role: a.role,
      nickname: a.nickname,
      username: a.username,
      grade: a.grade,
      email: a.email,
    });
    return r.ok
      ? ok({
          username: r.value.user.username,
          code: r.value.code,
          expiresAt: r.value.expiresAt,
          purpose: "activate" as const,
        })
      : err(adminCreateMessage(r.error));
  }, []);

  const save = useCallback(async (id: string, changes: UserChanges) => {
    const r = await api.patch("/v1/admin/users/{id}", changes, { pathParams: { id } });
    return r.ok ? ok(r.value) : err(adminChangeMessage(r.error));
  }, []);

  const issueCode = useCallback<UsersScreenProps["issueCode"]>(async (user) => {
    const r = await api.post("/v1/admin/users/{id}/codes", undefined, {
      pathParams: { id: user.id },
    });
    return r.ok
      ? ok({
          username: user.username,
          code: r.value.code,
          expiresAt: r.value.expiresAt,
          purpose: r.value.purpose,
        })
      : err(adminChangeMessage(r.error));
  }, []);

  return (
    <UsersScreen
      actorId={actorId}
      actorRole={actorRole}
      activateBase={`${window.location.origin}${ACTIVATE_PATH}`}
      load={load}
      create={create}
      save={save}
      issueCode={issueCode}
    />
  );
}

function AuditRoute() {
  const load = useCallback<AuditScreenProps["load"]>(async (cursor) => {
    const r = await api.get("/v1/admin/audit", { query: { cursor: cursor ?? undefined } });
    return r.ok
      ? ok({ data: r.value.data, nextCursor: r.value.nextCursor ?? null })
      : err(generalMessage(r.error));
  }, []);
  return <AuditScreen load={load} />;
}

/** The engine-access switch being off is not a failure to retry: the page says how to turn it on. */
const accessProblem = (problem: ApiProblem): AccessProblem =>
  problem.code === "engine_access_disabled"
    ? { kind: "off" }
    : { kind: "failed", message: generalMessage(problem) };

function AccessRoute() {
  const loadTenants = useCallback<AccessScreenProps["loadTenants"]>(async () => {
    const r = await api.get("/v1/admin/access/tenants");
    return r.ok ? ok(r.value.data) : err(accessProblem(r.error));
  }, []);
  const loadKeys = useCallback<AccessScreenProps["loadKeys"]>(async (tenant, cursor) => {
    const r = await api.get("/v1/admin/access/keys", {
      query: { tenant: tenant ?? undefined, cursor: cursor ?? undefined },
    });
    return r.ok
      ? ok({ data: r.value.data, nextCursor: r.value.nextCursor ?? null })
      : err(accessProblem(r.error));
  }, []);
  const createTenant = useCallback<AccessScreenProps["createTenant"]>(async (tenant) => {
    const r = await api.post("/v1/admin/access/tenants", tenant);
    return r.ok ? ok(r.value) : err(accessMessage(r.error));
  }, []);
  const createKey = useCallback<AccessScreenProps["createKey"]>(async (key) => {
    const r = await api.post("/v1/admin/access/keys", key);
    return r.ok ? ok(r.value) : err(accessMessage(r.error));
  }, []);
  const revokeKey = useCallback<AccessScreenProps["revokeKey"]>(async (id) => {
    const r = await api.post("/v1/admin/access/keys/{id}/revoke", undefined, {
      pathParams: { id },
    });
    return r.ok ? ok(r.value) : err(generalMessage(r.error));
  }, []);
  return (
    <AccessScreen
      loadTenants={loadTenants}
      loadKeys={loadKeys}
      createTenant={createTenant}
      createKey={createKey}
      revokeKey={revokeKey}
    />
  );
}

const INVITES_PATH = "/admin/undangan";

function InvitesRoute() {
  const load = useCallback<InvitesScreenProps["load"]>(async (cursor) => {
    const r = await api.get("/v1/admin/invites", { query: { cursor: cursor ?? undefined } });
    return r.ok
      ? ok({ data: r.value.data, nextCursor: r.value.nextCursor ?? null })
      : err(generalMessage(r.error));
  }, []);
  const create = useCallback<InvitesScreenProps["create"]>(async (note) => {
    const r = await api.post("/v1/admin/invites", { note });
    return r.ok ? ok(r.value) : err(inviteMessage(r.error));
  }, []);
  const revoke = useCallback<InvitesScreenProps["revoke"]>(async (id) => {
    const r = await api.post("/v1/admin/invites/{id}/revoke", undefined, { pathParams: { id } });
    return r.ok ? ok(r.value) : err(inviteMessage(r.error));
  }, []);
  return (
    <InvitesScreen
      load={load}
      create={create}
      revoke={revoke}
      signupBase={`${window.location.origin}/daftar/guru`}
    />
  );
}

const QA_PATH = "/admin/qa";

function EvalRunsRoute() {
  const load = useCallback<EvalRunsScreenProps["load"]>(async (cursor) => {
    const r = await api.get("/v1/admin/eval/runs", { query: { cursor: cursor ?? undefined } });
    return r.ok
      ? ok({ data: r.value.data, nextCursor: r.value.nextCursor ?? null, canRun: r.value.canRun })
      : err(generalMessage(r.error));
  }, []);
  const queue = useCallback<EvalRunsScreenProps["queue"]>(async (kind) => {
    const r = await api.post("/v1/admin/eval/runs", { kind });
    return r.ok ? ok(r.value) : err(evalMessage(r.error));
  }, []);
  const runHref = useCallback((id: string) => `${QA_PATH}/${id}`, []);
  return <EvalRunsScreen load={load} queue={queue} runHref={runHref} />;
}

function EvalRunRoute() {
  const { id = "" } = useParams();
  const load = useCallback<EvalRunScreenProps["load"]>(async () => {
    const r = await api.get("/v1/admin/eval/runs/{id}", { pathParams: { id } });
    return r.ok ? ok(r.value) : err(evalMessage(r.error));
  }, [id]);
  const review = useCallback<EvalRunScreenProps["review"]>(
    async (caseId, verdict, note) => {
      const r = await api.put(
        "/v1/admin/eval/runs/{id}/cases/{caseId}/review",
        { verdict, note },
        { pathParams: { id, caseId } },
      );
      return r.ok ? ok(r.value) : err(evalMessage(r.error));
    },
    [id],
  );
  const clearReview = useCallback<EvalRunScreenProps["clearReview"]>(
    async (caseId) => {
      const r = await api.delete("/v1/admin/eval/runs/{id}/cases/{caseId}/review", {
        pathParams: { id, caseId },
      });
      return r.ok ? ok(null) : err(evalMessage(r.error));
    },
    [id],
  );
  return <EvalRunScreen load={load} review={review} clearReview={clearReview} backHref={QA_PATH} />;
}

/** `/admin/*`: admins and superadmins only; everyone else sees the ordinary "not found". */
export default function AdminRoutes() {
  const { student } = useAuth();
  const { pathname } = useLocation();
  if (student === null || !isAdmin(student)) return <NotFound />;
  const audit = canReadAudit(student.role);
  const access = canManageAccess(student.role);
  const current: AdminTab = pathname.startsWith("/admin/audit")
    ? "audit"
    : pathname.startsWith("/admin/akses")
      ? "akses"
      : pathname.startsWith(QA_PATH)
        ? "qa"
        : pathname.startsWith(INVITES_PATH)
          ? "undangan"
          : "pengguna";
  const tabs = [
    { key: "pengguna" as const, label: "Pengguna", href: "/admin" },
    { key: "undangan" as const, label: "Undangan", href: INVITES_PATH },
    { key: "qa" as const, label: "Kualitas", href: QA_PATH },
    ...(access ? [{ key: "akses" as const, label: "Akses", href: "/admin/akses" }] : []),
    ...(audit ? [{ key: "audit" as const, label: "Audit", href: "/admin/audit" }] : []),
  ];
  return (
    <AdminLayout
      current={current}
      tabs={tabs}
      accountName={student.nickname}
      roleLabel={ROLE_LABEL[student.role]}
      appHref="/"
    >
      <Routes>
        <Route index element={<UsersRoute actorId={student.id} actorRole={student.role} />} />
        <Route path="undangan" element={<InvitesRoute />} />
        <Route path="qa" element={<EvalRunsRoute />} />
        <Route path="qa/:id" element={<EvalRunRoute />} />
        <Route path="audit" element={audit ? <AuditRoute /> : <Navigate to="/admin" replace />} />
        <Route path="akses" element={access ? <AccessRoute /> : <Navigate to="/admin" replace />} />
        <Route path="*" element={<Navigate to="/admin" replace />} />
      </Routes>
    </AdminLayout>
  );
}
