"use client";

import * as React from "react";
import { Loader2 } from "lucide-react";
import { cn } from "@/lib/utils";

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "secondary" | "outline" | "ghost" | "danger";
  size?: "sm" | "md" | "lg" | "icon";
  isLoading?: boolean;
}

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  (
    {
      className,
      variant = "primary",
      size = "md",
      isLoading = false,
      disabled,
      children,
      type = "button",
      ...props
    },
    ref
  ) => {
    const variants: Record<NonNullable<ButtonProps["variant"]>, string> = {
      primary:
        "bg-brand-600 text-white shadow-brand hover:bg-brand-700 active:scale-[0.98]",
      secondary:
        "bg-ink text-white shadow-raised hover:bg-ink-soft active:scale-[0.98]",
      outline:
        "bg-white text-ink border border-line shadow-card hover:border-line-strong hover:bg-surface-2 active:scale-[0.98]",
      ghost:
        "bg-transparent text-ink-2 hover:bg-brand-50 hover:text-brand-700",
      danger:
        "bg-danger-600 text-white shadow-raised hover:bg-danger-700 active:scale-[0.98]",
    };

    const sizes: Record<NonNullable<ButtonProps["size"]>, string> = {
      sm: "h-9 px-3.5 text-xs font-semibold rounded-xl gap-1.5",
      md: "h-11 px-4.5 text-sm font-semibold rounded-xl gap-2",
      lg: "h-12 px-6 text-[15px] font-semibold rounded-2xl gap-2",
      icon: "h-10 w-10 p-0 rounded-xl justify-center",
    };

    return (
      <button
        ref={ref}
        type={type}
        disabled={disabled || isLoading}
        className={cn(
          "inline-flex items-center justify-center whitespace-nowrap transition-all duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 focus-visible:ring-offset-2 disabled:opacity-50 disabled:pointer-events-none cursor-pointer",
          variants[variant],
          sizes[size],
          className
        )}
        {...props}
      >
        {isLoading && <Loader2 className="h-4 w-4 animate-spin shrink-0" />}
        {children}
      </button>
    );
  }
);

Button.displayName = "Button";
