import { CheckCircle2, Crown, ExternalLink } from "lucide-react";
import { Badge, Card, EmptyState } from "@/components/ui/controls";
import { formatDateID } from "@/lib/utils";
import { useApi } from "@/lib/api";
import { useDocumentHead } from "@/lib/head";
import { MemberSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";
import type { MemberMembership } from "@/lib/member-types";


export function Component() {
  useDocumentHead({ title: "Membership · Member Area", noindex: true });
  const { data, error, refetch } = useApi<{ memberships: MemberMembership[] }>("/api/member/memberships");
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <MemberSkeleton />;
  const memberships = data.memberships ?? [];

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">Membership</h1>
        <p className="mt-1 text-sm font-medium text-muted">
          Status langganan dan akses komunitas eksklusif. Ebook dari membership terbuka selama langganan aktif.
        </p>
      </div>

      {memberships.length === 0 ? (
        <EmptyState
          icon={<Crown className="h-5 w-5" />}
          title="Belum ada membership"
          description="Gabung membership untuk membuka konten, ebook, dan grup privat."
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {memberships.map((m) => {
            const active = m.status === "active";
            return (
              <Card key={m.id} className="space-y-3 p-5">
                <div className="flex items-center justify-between gap-2">
                  {active ? (
                    <Badge variant="success">
                      <CheckCircle2 className="h-3 w-3" /> Aktif
                    </Badge>
                  ) : (
                    <Badge variant="danger">{m.status === "cancelled" ? "Dibatalkan" : "Berakhir"}</Badge>
                  )}
                  <span className="text-xs font-semibold text-muted">
                    {active ? "Berakhir" : "Berakhir pada"}: {formatDateID(m.expires_at)}
                  </span>
                </div>
                <h3 className="text-base font-semibold text-ink">{m.product_title}</h3>
                {active && m.community_link && (
                  <a
                    href={m.community_link}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-transparent bg-brand-600 px-3.5 text-xs font-semibold text-white shadow-card hover:bg-brand-700"
                  >
                    Masuk Grup Privat <ExternalLink className="h-3.5 w-3.5" />
                  </a>
                )}
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
