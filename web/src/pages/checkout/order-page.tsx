import * as React from "react";
import { Link, useParams, useSearchParams } from "react-router";
import { useApi } from "@/lib/api";
import type { OrderPageData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { formatDateTimeID } from "@/lib/utils";
import { PAYMENT_METHODS, isPaymentMethodCode, type PaymentInstructions } from "@/lib/payment-methods";
import { Badge, Card } from "@/components/ui/controls";
import { PaymentPanel } from "@/components/checkout/payment-panel";
import { OrderResultCard } from "@/components/checkout/order-result-card";
import { OrderSkeleton } from "@/components/app/skeletons";
import { NotFoundView, PageError } from "@/components/app/states";

function sanitizeMidtransRedirectUrl(url?: string | null): string | null {
  if (!url) return null;
  try {
    const parsed = new URL(url);
    if (
      parsed.protocol === "https:" &&
      (parsed.hostname === "app.midtrans.com" || parsed.hostname === "app.sandbox.midtrans.com")
    ) {
      return parsed.toString();
    }
  } catch {
    // ignore invalid URL
  }
  return null;
}

/** QR SVG rendered in the browser (the `qrcode` lib is loaded only when an order has a QR). */
function useQrSvg(qrString: string | null | undefined): { svg: string | null; ready: boolean } {
  const [state, setState] = React.useState<{ key: string | null; svg: string | null }>({ key: null, svg: null });
  React.useEffect(() => {
    if (!qrString) return;
    let alive = true;
    import("qrcode")
      .then((QRCode) =>
        QRCode.toString(qrString, {
          type: "svg",
          margin: 1,
          errorCorrectionLevel: "M",
          color: { dark: "#0f172a", light: "#ffffff" },
        })
      )
      .then(
        (svg) => alive && setState({ key: qrString, svg }),
        () => alive && setState({ key: qrString, svg: null })
      );
    return () => {
      alive = false;
    };
  }, [qrString]);
  if (!qrString) return { svg: null, ready: true };
  return { svg: state.key === qrString ? state.svg : null, ready: state.key === qrString };
}

export function Component() {
  const { orderNumber = "" } = useParams();
  const [query] = useSearchParams();
  const { data, error, refetch } = useApi<OrderPageData>(`/api/orders/${encodeURIComponent(orderNumber)}`, {
    staleTime: 0,
    refetchOnFocus: true,
  });

  useDocumentHead({ title: `Pesanan ${orderNumber}`, noindex: true });

  const order = data?.order ?? null;
  const displayStatus = order?.payment_status ?? "pending";
  const instructions: PaymentInstructions | null =
    displayStatus === "pending" &&
    order?.payment_instructions &&
    isPaymentMethodCode(order.payment_instructions.method)
      ? order.payment_instructions
      : null;
  const qr = useQrSvg(instructions?.qrString);
  const onSettled = React.useCallback(() => void refetch(), [refetch]);

  const fallbackFromQuery = Boolean(query.get("snap") || query.get("amount"));

  if (!data) {
    if (error?.status === 404) {
      if (!fallbackFromQuery) return <NotFoundView title="Pesanan tidak ditemukan" description="Periksa kembali nomor pesanan Anda." />;
    } else if (error) {
      return <PageError error={error} onRetry={refetch} />;
    } else {
      return <OrderSkeleton />;
    }
  }

  if (instructions && order) {
    if (!qr.ready) return <OrderSkeleton />;
    return (
      <div className="min-h-screen px-4 py-8 sm:py-12 flex justify-center">
        <div className="w-full max-w-lg space-y-4">
          <Card className="p-5 sm:p-7">
            <div className="flex items-start justify-between gap-3 pb-4 mb-4 border-b border-line">
              <div className="min-w-0">
                <h1 className="text-lg sm:text-xl font-semibold text-ink">
                  Selesaikan Pembayaran
                </h1>
                <p className="mt-0.5 text-xs font-medium text-muted">
                  Pesanan{" "}
                  <span className="font-mono font-semibold text-ink">{orderNumber}</span>
                </p>
              </div>
              <Badge variant="warning">MENUNGGU</Badge>
            </div>

            <PaymentPanel
              orderNumber={orderNumber}
              totalAmount={Number(order.total_amount)}
              instructions={instructions}
              qrSvg={qr.svg}
              onSettled={onSettled}
            />
          </Card>

          <Card className="p-4 text-xs space-y-2">
            <div className="flex justify-between gap-3">
              <span className="text-muted font-semibold">Pembeli</span>
              <span className="font-bold text-ink text-right">{order.buyer_name}</span>
            </div>
            <div className="flex justify-between gap-3">
              <span className="text-muted font-semibold">Email</span>
              <span className="font-bold text-ink text-right break-all">
                {order.buyer_email}
              </span>
            </div>
            <div className="flex justify-between gap-3">
              <span className="text-muted font-semibold">Dibuat</span>
              <span className="font-medium text-ink">
                {order.created_at ? formatDateTimeID(order.created_at) : "-"}
              </span>
            </div>
          </Card>

          <div className="text-center">
            <Link
              to="/"
              className="inline-block text-xs font-semibold text-ink underline decoration-2 underline-offset-4 hover:text-iris-700"
            >
              Kembali ke Storefront
            </Link>
          </div>
        </div>
      </div>
    );
  }

  const displayTotal = order ? Number(order.total_amount) : Number(query.get("amount") || 0);
  const rawMethod = order?.payment_method ?? null;
  const resolvedMethodCode = isPaymentMethodCode(rawMethod) ? rawMethod : null;
  const displayMethod = resolvedMethodCode
    ? PAYMENT_METHODS[resolvedMethodCode].label
    : rawMethod?.replace(/_/g, " ") ?? null;
  // Legacy Snap orders created before the Core API switch can still resume on Midtrans
  const resumeSnapUrl = sanitizeMidtransRedirectUrl(data?.snapRedirectUrl ?? query.get("snap"));
  // Only the browser that placed the order holds the signed cookie, verified server-side
  const accessUrl = displayStatus === "paid" && data?.accessUrl?.startsWith("/access/") ? data.accessUrl : null;

  return (
    <OrderResultCard
      orderNumber={orderNumber}
      status={displayStatus}
      totalAmount={displayTotal}
      buyerName={order?.buyer_name || query.get("buyer") || null}
      buyerEmail={order?.buyer_email ?? null}
      productTitle={data?.item?.product_title ?? query.get("product") ?? null}
      productSlug={data?.item?.slug ?? data?.item?.product_slug ?? null}
      methodCode={resolvedMethodCode}
      methodLabel={displayMethod}
      createdAt={order?.created_at ?? null}
      paidAt={order?.paid_at ?? null}
      resumeUrl={resumeSnapUrl}
      accessUrl={accessUrl}
    />
  );
}
