import { Search, X } from "lucide-react";
import { cx } from "@/lib/cx";

export interface CustomSearchInputProps {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  className?: string;
}

export function CustomSearchInput({
  value,
  onChange,
  placeholder = "Cari...",
  className,
}: CustomSearchInputProps) {
  return (
    <div className={cx("relative w-full", className)}>
      <Search className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 h-4 w-4 text-ink" />
      <input
        type="text"
        role="searchbox"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        className="w-full h-11 rounded-xl border border-line bg-white pl-10 pr-9 text-base sm:text-sm font-medium text-ink placeholder:text-muted shadow-card transition-all focus:outline-none focus:border-brand-500 focus:ring-4 focus:ring-brand-500/12"
      />
      {value && (
        <button
          type="button"
          onClick={() => onChange("")}
          aria-label="Hapus pencarian"
          className="absolute right-2.5 top-1/2 -translate-y-1/2 flex h-6 w-6 items-center justify-center rounded-md border border-line bg-iris-50 text-ink hover:bg-iris-600 hover:text-white cursor-pointer"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      )}
    </div>
  );
}
