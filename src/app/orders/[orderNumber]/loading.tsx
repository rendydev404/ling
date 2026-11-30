export default function OrderStatusLoading() {
  return (
    <div className="min-h-screen px-4 py-10 sm:py-14 flex justify-center bg-canvas">
      <div className="w-full max-w-lg space-y-4 animate-pulse">
        <div className="h-[440px] rounded-2xl border border-line bg-white p-6 shadow-float" />
        <div className="h-24 rounded-2xl border border-line bg-white p-4 shadow-card" />
      </div>
    </div>
  );
}
