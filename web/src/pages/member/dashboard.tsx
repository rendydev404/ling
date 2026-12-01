import { useApi } from "@/lib/api";
import type { MemberDashboardData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { MemberDashboardView } from "@/components/member/dashboard-view";
import { useMe } from "@/components/app/guards";
import { MemberSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Dashboard · Member Area", noindex: true });
  const me = useMe();
  const { data, error, refetch } = useApi<MemberDashboardData>("/api/member/dashboard");
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <MemberSkeleton />;

  const email = me?.user.email ?? "";
  return (
    <MemberDashboardView
      displayName={me?.profile?.full_name || email.split("@")[0] || "Member"}
      library={(data.library ?? []).map((e) => ({ ...e, bookmarks: e.bookmarks ?? [] }))}
      orders={(data.orders ?? []).slice(0, 5)}
      courses={data.courses ?? []}
      memberships={data.memberships ?? []}
      schedule={{ bookings: data.schedule?.bookings ?? [], tickets: data.schedule?.tickets ?? [] }}
    />
  );
}
