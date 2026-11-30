export default function ProductDetailLoading() {
  return (
    <div className="min-h-screen bg-canvas">
      <div className="sticky top-0 z-20 border-b border-line bg-white">
        <div className="mx-auto flex h-14 max-w-3xl items-center justify-between px-4">
          <div className="h-8 w-28 animate-pulse rounded-lg border border-line bg-brand-50" />
          <div className="h-8 w-28 animate-pulse rounded-lg border border-line bg-iris-50" />
        </div>
      </div>

      <div className="mx-auto max-w-3xl px-4 py-8 space-y-6 animate-pulse">
        <div className="rounded-2xl border border-line bg-white p-6 sm:p-8 shadow-float space-y-5">
          <div className="h-56 w-full rounded-2xl border border-line bg-brand-50" />
          <div className="h-6 w-32 rounded-lg bg-line-strong" />
          <div className="h-9 w-3/4 rounded-lg bg-line-strong" />
          <div className="h-4 w-full rounded-md bg-line" />
          <div className="h-20 w-full rounded-2xl border border-line bg-brand-50" />
        </div>
      </div>
    </div>
  );
}
