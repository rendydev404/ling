import * as React from "react";
import { Check, ChevronDown, Search } from "lucide-react";
import { cn } from "@/lib/cn";
import { FloatingPortal, useDismiss, useFloatingPanel } from "./floating";

export interface SelectOption {
  value: string;
  label: string;
  description?: string;
}

export interface CustomSelectProps {
  label?: string;
  value: string;
  onChange: (value: string) => void;
  options: SelectOption[];
  placeholder?: string;
  searchable?: boolean;
  disabled?: boolean;
  error?: string;
  className?: string;
}

export function CustomSelect({
  label,
  value,
  onChange,
  options,
  placeholder = "Pilih opsi...",
  searchable = false,
  disabled = false,
  error,
  className,
}: CustomSelectProps) {
  const [open, setOpen] = React.useState(false);
  const [query, setQuery] = React.useState("");
  const containerRef = React.useRef<HTMLDivElement>(null);

  const selectedOption = options.find((opt) => opt.value === value);

  const filteredOptions = React.useMemo(() => {
    if (!searchable || !query.trim()) return options;
    const lower = query.toLowerCase();
    return options.filter(
      (opt) =>
        opt.label.toLowerCase().includes(lower) ||
        opt.description?.toLowerCase().includes(lower)
    );
  }, [options, query, searchable]);

  const triggerRef = React.useRef<HTMLButtonElement>(null);
  const close = React.useCallback(() => setOpen(false), []);
  const { panelRef, style } = useFloatingPanel(open, triggerRef, { matchWidth: true });
  useDismiss(open, close, [containerRef, panelRef]);

  return (
    <div ref={containerRef} className={cn("relative w-full space-y-1.5", className)}>
      {label && (
        <span className="block text-xs font-semibold uppercase tracking-wider text-ink">
          {label}
        </span>
      )}
      <button
        ref={triggerRef}
        type="button"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((prev) => !prev)}
        className={cn(
          "flex h-10 w-full items-center justify-between rounded-xl border border-line bg-white px-3.5 text-left text-sm font-semibold shadow-card transition-all cursor-pointer focus:outline-none focus:shadow-raised disabled:bg-surface-2 disabled:cursor-not-allowed",
          open && "bg-brand-50 shadow-raised",
          error && "border-danger-200 shadow-raised"
        )}
      >
        <span className={cn("truncate", selectedOption ? "text-ink" : "text-muted")}>
          {selectedOption ? selectedOption.label : placeholder}
        </span>
        <ChevronDown
          className={cn(
            "h-4 w-4 shrink-0 text-ink transition-transform duration-150",
            open && "rotate-180 text-iris-600"
          )}
        />
      </button>

      {open && (
        <FloatingPortal>
        <div
          ref={panelRef}
          role="listbox"
          style={style}
          className="flex flex-col rounded-xl border border-line bg-white p-1.5 shadow-float"
        >
          {searchable && (
            <div className="relative mb-1.5 shrink-0 px-1 pt-1">
              <Search className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 h-3.5 w-3.5 text-ink" />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Cari pilihan..."
                className="h-8 w-full rounded-lg border border-line bg-canvas pl-8 pr-2.5 text-xs font-medium text-ink focus:outline-none focus:bg-white"
              />
            </div>
          )}

          <div className="min-h-0 max-h-60 overflow-y-auto overscroll-contain space-y-1">
            {filteredOptions.length === 0 ? (
              <div className="px-3 py-2 text-xs font-semibold text-muted text-center">
                Tidak ada opsi ditemukan
              </div>
            ) : (
              filteredOptions.map((option) => {
                const isSelected = option.value === value;
                return (
                  <button
                    key={option.value}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    onClick={() => {
                      onChange(option.value);
                      setOpen(false);
                      setQuery("");
                    }}
                    className={cn(
                      "flex w-full items-center justify-between rounded-lg border px-3 py-2 text-left text-sm transition-colors cursor-pointer",
                      isSelected
                        ? "border-transparent bg-brand-600 text-white font-semibold"
                        : "border-transparent text-ink hover:border-line hover:bg-iris-50"
                    )}
                  >
                    <div className="min-w-0 pr-2">
                      <div className="break-words">{option.label}</div>
                      {option.description && (
                        <div className="break-words text-xs font-medium opacity-80">
                          {option.description}
                        </div>
                      )}
                    </div>
                    {isSelected && <Check className="h-4 w-4 shrink-0" />}
                  </button>
                );
              })
            )}
          </div>
        </div>
        </FloatingPortal>
      )}

      {error && <p className="text-xs font-bold text-danger-600">{error}</p>}
    </div>
  );
}
