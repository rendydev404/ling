import * as React from "react";
import { useNavigate } from "react-router";
import { signOut } from "@/lib/supabase";

/** Replaces the old `<form action="/api/auth/signout">`: supabase-js sign-out, then home. */
export function SignOutButton({
  className,
  children,
  ariaLabel,
}: {
  className: string;
  children: React.ReactNode;
  ariaLabel?: string;
}) {
  const navigate = useNavigate();
  const [busy, setBusy] = React.useState(false);
  return (
    <button
      type="button"
      aria-label={ariaLabel}
      disabled={busy}
      onClick={async () => {
        setBusy(true);
        try {
          await signOut();
        } finally {
          navigate("/", { replace: true });
        }
      }}
      className={className}
    >
      {children}
    </button>
  );
}
