import { useCallback } from "react";
import { Navigate, Route, Routes, useLocation } from "react-router";
import { api } from "../../contracts/client";
import { adminChangeMessage, adminCreateMessage, generalMessage } from "../../contracts/messages";
import { err, ok } from "../../contracts/result";
import {
  AdminLayout,
  type AdminTab,
  AuditScreen,
  type AuditScreenProps,
  canReadAudit,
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

/** `/admin/*`: admins and superadmins only; everyone else sees the ordinary "not found". */
export default function AdminRoutes() {
  const { student } = useAuth();
  const { pathname } = useLocation();
  if (student === null || !isAdmin(student)) return <NotFound />;
  const audit = canReadAudit(student.role);
  const current: AdminTab = pathname.startsWith("/admin/audit") ? "audit" : "pengguna";
  const tabs = [
    { key: "pengguna" as const, label: "Pengguna", href: "/admin" },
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
        <Route path="audit" element={audit ? <AuditRoute /> : <Navigate to="/admin" replace />} />
        <Route path="*" element={<Navigate to="/admin" replace />} />
      </Routes>
    </AdminLayout>
  );
}
