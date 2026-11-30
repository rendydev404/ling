export default function RootLoading() {
  return (
    <div className="min-h-screen bg-canvas">
      {/* Top Navbar Skeleton */}
      <div className="h-16 border-b border-line bg-white px-4 sm:px-6">
        <div className="mx-auto flex h-full max-w-5xl items-center justify-between">
          <div className="flex items-center gap-2.5">
            <div className="h-9 w-9 animate-pulse rounded-xl border border-line bg-brand-100" />
            <div className="h-4 w-24 animate-pulse rounded-md bg-line-strong" />
          </div>
          <div className="flex items-center gap-2">
            <div className="h-9 w-20 animate-pulse rounded-xl border border-line bg-brand-50" />
            <div className="h-9 w-24 animate-pulse rounded-xl border border-line bg-iris-50" />
          </div>
        </div>
      </div>

      {/* Main Content Skeleton */}
      <div className="mx-auto max-w-5xl px-4 sm:px-6 pt-6 sm:pt-8 space-y-6">
        <div className="rounded-3xl border border-line bg-white p-6 shadow-float space-y-4">
          <div className="flex items-center gap-4">
            <div className="h-20 w-20 animate-pulse rounded-2xl border border-line bg-brand-100" />
            <div className="space-y-2.5 flex-1">
              <div className="h-6 w-44 animate-pulse rounded-lg bg-line-strong" />
              <div className="h-4 w-64 max-w-full animate-pulse rounded-lg bg-line" />
            </div>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
          {[0, 1, 2].map((idx) => (
            <div
              key={idx}
              className="h-64 animate-pulse rounded-2xl border border-line bg-white shadow-raised"
            />
          ))}
        </div>
      </div>
    </div>
  );
}
