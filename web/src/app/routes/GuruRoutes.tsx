import { useCallback } from "react";
import { Navigate, Route, Routes, useParams } from "react-router";
import { api } from "../../contracts/client";
import { generalMessage, teacherMessage } from "../../contracts/messages";
import { err, ok } from "../../contracts/result";
import { ROLE_LABEL } from "../../features/admin";
import {
  AssignmentScreen,
  type AssignmentScreenProps,
  ClassesScreen,
  type ClassesScreenProps,
  ClassScreen,
  type ClassScreenProps,
} from "../../features/guru";
import { StaffLayout } from "../../ui";
import { isTeacher, useAuth } from "../session";
import { NotFound } from "./NotFound";

const GURU_PATH = "/guru";
const classHref = (id: string) => `${GURU_PATH}/kelas/${id}`;
const activateUrl = (username: string) =>
  `${window.location.origin}/aktifkan?u=${encodeURIComponent(username)}`;

/** A form's error as one sentence, for actions that have no form of their own. */
const sentence = (m: {
  readonly form: string | null;
  readonly fields: Partial<Record<string, string>>;
}) => m.form ?? Object.values(m.fields)[0] ?? "Ada yang belum benar. Coba lagi.";

function ClassesRoute({ grade }: { readonly grade: number }) {
  const load = useCallback<ClassesScreenProps["load"]>(async () => {
    const r = await api.get("/v1/teacher/classes");
    return r.ok ? ok(r.value.data) : err(generalMessage(r.error));
  }, []);
  const create = useCallback<ClassesScreenProps["create"]>(async (c) => {
    const r = await api.post("/v1/teacher/classes", c);
    return r.ok ? ok(r.value) : err(teacherMessage(r.error));
  }, []);
  return <ClassesScreen load={load} create={create} classHref={classHref} defaultGrade={grade} />;
}

function ClassRoute() {
  const { id = "" } = useParams();
  const load = useCallback<ClassScreenProps["load"]>(async () => {
    const r = await api.get("/v1/teacher/classes/{id}", { pathParams: { id } });
    return r.ok ? ok(r.value) : err(sentence(teacherMessage(r.error)));
  }, [id]);
  const newJoinCode = useCallback<ClassScreenProps["newJoinCode"]>(async () => {
    const r = await api.post("/v1/teacher/classes/{id}/join-code", undefined, {
      pathParams: { id },
    });
    return r.ok ? ok(r.value) : err(sentence(teacherMessage(r.error)));
  }, [id]);
  const addStudent = useCallback<ClassScreenProps["addStudent"]>(
    async (s) => {
      const r = await api.post("/v1/teacher/classes/{id}/students", s, { pathParams: { id } });
      return r.ok ? ok(r.value) : err(teacherMessage(r.error));
    },
    [id],
  );
  const issueCode = useCallback<ClassScreenProps["issueCode"]>(
    async (m) => {
      const r = await api.post("/v1/teacher/classes/{id}/students/{studentId}/code", undefined, {
        pathParams: { id, studentId: m.studentId },
      });
      return r.ok
        ? ok({
            username: m.username,
            code: r.value.code,
            expiresAt: r.value.expiresAt,
            purpose: r.value.purpose,
          })
        : err(sentence(teacherMessage(r.error)));
    },
    [id],
  );
  const removeStudent = useCallback<ClassScreenProps["removeStudent"]>(
    async (m) => {
      const r = await api.delete("/v1/teacher/classes/{id}/students/{studentId}", {
        pathParams: { id, studentId: m.studentId },
      });
      return r.ok ? ok(null) : err(sentence(teacherMessage(r.error)));
    },
    [id],
  );
  const loadSubjects = useCallback<ClassScreenProps["loadSubjects"]>(async () => {
    const r = await api.get("/v1/teacher/classes/{id}/subjects", { pathParams: { id } });
    return r.ok ? ok(r.value.data) : err(generalMessage(r.error));
  }, [id]);
  const loadChapters = useCallback<ClassScreenProps["loadChapters"]>(
    async (subjectId) => {
      const r = await api.get("/v1/teacher/classes/{id}/subjects/{subjectId}/chapters", {
        pathParams: { id, subjectId },
      });
      return r.ok ? ok(r.value.data) : err(generalMessage(r.error));
    },
    [id],
  );
  const createAssignment = useCallback<ClassScreenProps["createAssignment"]>(
    async (a) => {
      const r = await api.post("/v1/teacher/classes/{id}/assignments", a, { pathParams: { id } });
      return r.ok ? ok(r.value) : err(teacherMessage(r.error));
    },
    [id],
  );
  const assignmentHref = useCallback(
    (assignmentId: string) => `${classHref(id)}/tugas/${assignmentId}`,
    [id],
  );
  return (
    <ClassScreen
      key={id}
      load={load}
      newJoinCode={newJoinCode}
      addStudent={addStudent}
      issueCode={issueCode}
      removeStudent={removeStudent}
      loadSubjects={loadSubjects}
      loadChapters={loadChapters}
      createAssignment={createAssignment}
      assignmentHref={assignmentHref}
      activateUrl={activateUrl}
      backHref={GURU_PATH}
    />
  );
}

function AssignmentRoute() {
  const { id = "", assignmentId = "" } = useParams();
  const load = useCallback<AssignmentScreenProps["load"]>(async () => {
    const r = await api.get("/v1/teacher/classes/{id}/assignments/{assignmentId}", {
      pathParams: { id, assignmentId },
    });
    return r.ok ? ok(r.value) : err(sentence(teacherMessage(r.error)));
  }, [id, assignmentId]);
  return <AssignmentScreen key={assignmentId} load={load} backHref={classHref(id)} />;
}

/** `/guru/*`: teachers and the admins above them; a student sees the ordinary "not found". */
export default function GuruRoutes() {
  const { student } = useAuth();
  if (student === null || !isTeacher(student)) return <NotFound />;
  return (
    <StaffLayout
      title="Guru"
      current="kelas"
      tabs={[{ key: "kelas", label: "Kelas", href: GURU_PATH }]}
      accountName={student.nickname}
      roleLabel={ROLE_LABEL[student.role]}
      appHref="/"
    >
      <Routes>
        <Route index element={<ClassesRoute grade={student.grade} />} />
        <Route path="kelas/:id" element={<ClassRoute />} />
        <Route path="kelas/:id/tugas/:assignmentId" element={<AssignmentRoute />} />
        <Route path="*" element={<Navigate to={GURU_PATH} replace />} />
      </Routes>
    </StaffLayout>
  );
}
