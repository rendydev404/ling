"use client";

import * as React from "react";
import { Search, X } from "lucide-react";
import { cn } from "@/lib/utils";

export interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  label?: string;
  error?: string;
  helperText?: string;
  leftIcon?: React.ReactNode;
}

export const Input = React.forwardRef<HTMLInputElement, InputProps>(
  ({ className, label, error, helperText, leftIcon, id, type = "text", ...props }, ref) => {
    const generatedId = React.useId();
    const inputId = id ?? generatedId;
    const safeType = type === "search" || type === "date" ? "text" : type;

    return (
      <div className="w-full space-y-1.5">
        {label && (
          <label
            htmlFor={inputId}
            className="block text-[13px] font-semibold text-ink-2"
          >
            {label}
          </label>
        )}
        <div className="relative">
          {leftIcon && (
            <span className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-subtle">
              {leftIcon}
            </span>
          )}
          <input
            ref={ref}
            id={inputId}
            type={safeType}
            className={cn(
              "w-full h-12 rounded-xl border border-line bg-white px-4 text-base sm:text-sm font-medium text-ink placeholder:text-muted shadow-card transition-all focus:outline-none focus:border-brand-500 focus:ring-4 focus:ring-brand-500/12 disabled:bg-surface-2 disabled:text-muted",
              leftIcon && "pl-10",
              error && "border-danger-200 bg-danger-50/40 focus:shadow-raised",
              className
            )}
            {...props}
          />
        </div>
        {error && <p className="text-xs font-bold text-danger-600">{error}</p>}
        {!error && helperText && <p className="text-xs font-medium text-muted">{helperText}</p>}
      </div>
    );
  }
);

Input.displayName = "Input";

export interface TextareaProps extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  label?: string;
  error?: string;
  helperText?: string;
}

export const Textarea = React.forwardRef<HTMLTextAreaElement, TextareaProps>(
  ({ className, label, error, helperText, id, ...props }, ref) => {
    const generatedId = React.useId();
    const textareaId = id ?? generatedId;

    return (
      <div className="w-full space-y-1.5">
        {label && (
          <label
            htmlFor={textareaId}
            className="block text-[13px] font-semibold text-ink-2"
          >
            {label}
          </label>
        )}
        <textarea
          ref={ref}
          id={textareaId}
          className={cn(
            "w-full min-h-[104px] rounded-xl border border-line bg-white px-4 py-3 text-base sm:text-sm font-medium text-ink placeholder:text-muted shadow-card transition-all focus:outline-none focus:border-brand-500 focus:ring-4 focus:ring-brand-500/12 disabled:bg-surface-2 resize-y",
            error && "border-danger-200 bg-danger-50/40 focus:shadow-raised",
            className
          )}
          {...props}
        />
        {error && <p className="text-xs font-bold text-danger-600">{error}</p>}
        {!error && helperText && <p className="text-xs font-medium text-muted">{helperText}</p>}
      </div>
    );
  }
);

Textarea.displayName = "Textarea";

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
    <div className={cn("relative w-full", className)}>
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
