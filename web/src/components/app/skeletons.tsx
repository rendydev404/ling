// Loading skeletons ported 1:1 from the old Next.js loading.tsx files.

export function HomeSkeleton() {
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

export function ProductsSkeleton() {
  return (
    <div className="min-h-screen bg-canvas">
      <div className="h-16 border-b border-line bg-white px-4 sm:px-6">
        <div className="mx-auto flex h-full max-w-5xl items-center justify-between">
          <div className="h-9 w-36 animate-pulse rounded-xl border border-line bg-brand-50" />
          <div className="h-9 w-28 animate-pulse rounded-xl border border-line bg-iris-50" />
        </div>
      </div>

      <div className="mx-auto max-w-5xl px-4 sm:px-6 py-8 space-y-6 animate-pulse">
        <div className="h-40 rounded-3xl border border-line bg-brand-100 shadow-float" />
        <div className="h-24 rounded-2xl border border-line bg-white shadow-raised" />
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-5">
          {[0, 1, 2, 3, 4, 5].map((idx) => (
            <div
              key={idx}
              className="h-72 rounded-2xl border border-line bg-white shadow-raised"
            />
          ))}
        </div>
      </div>
    </div>
  );
}

export function ProductSkeleton() {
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

export function CheckoutSkeleton() {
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

export function OrderSkeleton() {
  return (
    <div className="min-h-screen px-4 py-10 sm:py-14 flex justify-center bg-canvas">
      <div className="w-full max-w-lg space-y-4 animate-pulse">
        <div className="h-[440px] rounded-2xl border border-line bg-white p-6 shadow-float" />
        <div className="h-24 rounded-2xl border border-line bg-white p-4 shadow-card" />
      </div>
    </div>
  );
}

export function MemberSkeleton() {
  return (
    <div className="animate-pulse space-y-5">
      <div className="space-y-2">
        <div className="h-7 w-52 rounded-lg bg-line-strong" />
        <div className="h-4 w-80 max-w-full rounded-lg bg-line" />
      </div>
      <div className="grid grid-cols-2 gap-3 sm:gap-4 xl:grid-cols-4">
        {[0, 1, 2, 3].map((i) => (
          <div key={i} className="h-24 rounded-2xl border border-line bg-white shadow-raised" />
        ))}
      </div>
      <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-5">
        {[0, 1, 2, 3, 4].map((i) => (
          <div key={i} className="aspect-[3/4] rounded-xl border border-line bg-white shadow-card" />
        ))}
      </div>
    </div>
  );
}

export function AdminSkeleton() {
  return (
    <div className="space-y-5 animate-pulse">
      <div className="flex items-center justify-between gap-4">
        <div className="space-y-2">
          <div className="h-7 w-44 rounded-lg bg-line-strong" />
          <div className="h-4 w-72 max-w-full rounded-lg bg-line" />
        </div>
        <div className="h-10 w-32 rounded-xl border border-line bg-brand-100" />
      </div>

      <div className="grid grid-cols-2 xl:grid-cols-4 gap-3 sm:gap-4">
        {[0, 1, 2, 3].map((idx) => (
          <div
            key={idx}
            className="h-28 rounded-2xl border border-line bg-white shadow-raised"
          />
        ))}
      </div>

      <div className="h-72 rounded-2xl border border-line bg-white shadow-raised" />
    </div>
  );
}
