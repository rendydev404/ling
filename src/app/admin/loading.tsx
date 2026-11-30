export default function AdminLoading() {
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
