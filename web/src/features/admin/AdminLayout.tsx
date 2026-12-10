import { StaffLayout, type StaffLayoutProps } from "../../ui";

export type AdminTab = "pengguna" | "undangan" | "qa" | "audit" | "akses";

export type AdminLayoutProps = Omit<StaffLayoutProps<AdminTab>, "title">;

/** The admin pages' frame. Audit and Akses tabs are passed only to superadmins. */
export function AdminLayout(props: AdminLayoutProps) {
  return <StaffLayout title="Admin" {...props} />;
}
