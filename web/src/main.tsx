import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import { captureRefCookie } from "@/lib/ref";
import { App } from "@/routes/router";

// Affiliate last-click attribution (?ref=CODE → ling_ref cookie), like the old proxy.ts.
captureRefCookie();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>
);

// Allow a future stale-chunk reload once this boot proved healthy.
window.setTimeout(() => {
  try {
    sessionStorage.removeItem("ling_chunk_reload");
  } catch {
    /* storage blocked */
  }
}, 10_000);
