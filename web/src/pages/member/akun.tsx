import { useDocumentHead } from "@/lib/head";
import { formatDateID } from "@/lib/utils";
import { AccountClient } from "@/components/member/account-client";
import { useMe } from "@/components/app/guards";
import { MemberSkeleton } from "@/components/app/skeletons";

export function Component() {
  useDocumentHead({ title: "Akun Saya · Member Area", noindex: true });
  const me = useMe();
  if (!me) return <MemberSkeleton />;
  const { user, profile } = me;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">Akun Saya</h1>
        <p className="mt-1 text-sm font-medium text-muted">Kelola data diri dan keamanan akun.</p>
      </div>
      <AccountClient
        key={`${profile?.full_name ?? ""}|${profile?.phone ?? ""}`}
        email={user.email}
        fullName={profile?.full_name ?? ""}
        phone={profile?.phone ?? ""}
        memberSince={profile?.created_at ? formatDateID(profile.created_at) : "-"}
      />
    </div>
  );
}
