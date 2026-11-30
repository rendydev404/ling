export default function CheckoutLoading() {
  return (
    <div className="min-h-screen bg-canvas">
      <div className="sticky top-0 z-20 border-b border-line bg-white">
        <div className="mx-auto flex h-14 max-w-4xl items-center justify-between px-4">
          <div className="h-8 w-24 animate-pulse rounded-lg border border-line bg-brand-50" />
          <div className="h-8 w-44 animate-pulse rounded-lg border border-line bg-brand-100" />
        </div>
      </div>

      <div className="mx-auto max-w-4xl px-4 py-8 grid grid-cols-1 lg:grid-cols-12 gap-6 animate-pulse">
        <div className="lg:col-span-7 space-y-5">
          <div className="h-64 rounded-2xl border border-line bg-white shadow-raised" />
          <div className="h-72 rounded-2xl border border-line bg-white shadow-raised" />
        </div>
        <div className="lg:col-span-5">
          <div className="h-80 rounded-2xl border border-line bg-white shadow-raised" />
        </div>
      </div>
    </div>
  );
}
