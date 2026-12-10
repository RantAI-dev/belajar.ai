import { lazy, Suspense } from "react";
import { BrowserRouter, Route, Routes } from "react-router";
import { LinkProvider } from "../ui";
import { HomeProvider } from "./home";
import { RequireSession } from "./RequireSession";
import { RouterLink } from "./RouterLink";
import { ActivateRoute, SetupRoute } from "./routes/AccountRoutes";
import { AkunRoute } from "./routes/AkunRoute";
import { LoginRoute, RegisterRoute } from "./routes/AuthRoutes";
import { BelajarHomeRoute, ChapterMapRoute, ChapterSessionRoute } from "./routes/BelajarRoutes";
import { BerandaRoute } from "./routes/BerandaRoute";
import { GoogleSignupRoute } from "./routes/GoogleSignupRoute";
import { LatihanSetupRoute, QuizRoute, ResultRoute } from "./routes/LatihanRoutes";
import { NotFound } from "./routes/NotFound";
import { ProgresRoute } from "./routes/ProgresRoute";
import { TanyaRoute } from "./routes/TanyaRoute";
import { TeacherSignupRoute } from "./routes/TeacherSignupRoute";
import { TugasRoute } from "./routes/TugasRoute";
import { Shell } from "./Shell";
import { AuthProvider } from "./session";
import { ThemeProvider } from "./theme";

// The brand style sheet: lazy, so it never weighs on the first load.
const DesainRoute = lazy(() => import("./routes/DesainRoute"));
// The admin pages: lazy, so a student never downloads them.
const AdminRoutes = lazy(() => import("./routes/AdminRoutes"));
// The teacher pages: lazy for the same reason.
const GuruRoutes = lazy(() => import("./routes/GuruRoutes"));

export function App() {
  return (
    <BrowserRouter>
      <LinkProvider component={RouterLink}>
        <AuthProvider>
          <ThemeProvider>
            <HomeProvider>
              <Routes>
                <Route
                  path="/desain"
                  element={
                    <Suspense>
                      <DesainRoute />
                    </Suspense>
                  }
                />
                <Route element={<RequireSession />}>
                  <Route path="/masuk" element={<LoginRoute />} />
                  <Route path="/daftar" element={<RegisterRoute />} />
                  <Route path="/daftar/google" element={<GoogleSignupRoute />} />
                  <Route path="/daftar/guru" element={<TeacherSignupRoute />} />
                  <Route path="/aktifkan" element={<ActivateRoute />} />
                  <Route path="/setup" element={<SetupRoute />} />
                  <Route
                    path="/admin/*"
                    element={
                      <Suspense>
                        <AdminRoutes />
                      </Suspense>
                    }
                  />
                  <Route
                    path="/guru/*"
                    element={
                      <Suspense>
                        <GuruRoutes />
                      </Suspense>
                    }
                  />
                  <Route element={<Shell />}>
                    <Route index element={<BerandaRoute />} />
                    <Route path="tanya" element={<TanyaRoute />} />
                    <Route path="tanya/:conversationId" element={<TanyaRoute />} />
                    <Route path="belajar" element={<BelajarHomeRoute />} />
                    <Route path="belajar/:subjectId" element={<ChapterMapRoute />} />
                    <Route path="belajar/:subjectId/:chapterId" element={<ChapterSessionRoute />} />
                    <Route path="latihan" element={<LatihanSetupRoute />} />
                    <Route path="latihan/tugas/:assignmentId" element={<TugasRoute />} />
                    <Route path="latihan/:setId" element={<QuizRoute />} />
                    <Route path="latihan/:setId/hasil" element={<ResultRoute />} />
                    <Route path="progres" element={<ProgresRoute />} />
                    <Route path="akun" element={<AkunRoute />} />
                    <Route path="*" element={<NotFound />} />
                  </Route>
                </Route>
              </Routes>
            </HomeProvider>
          </ThemeProvider>
        </AuthProvider>
      </LinkProvider>
    </BrowserRouter>
  );
}
