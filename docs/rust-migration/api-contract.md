# Ling — API contract (Rust backend ⇄ React SPA)

Source of truth for the migration from Next.js to **Rust (axum on Vercel) + React 19 SPA (Vite)**.
Behaviour must match the old Next.js app in `src/` (still in the repo for reference until cut-over).

## Conventions

- All endpoints live under `/api`. One Vercel function (`api/index.rs`) serves them all.
- JSON in/out. Errors: HTTP status + `{ "error": "<pesan Indonesia>" }` (+ optional extra fields).
- Row shapes are **exactly the Supabase/PostgREST rows** the old pages passed as props
  (see `src/types/database.ts`). Rust passes rows through as JSON; do not rename fields.
- **Auth:** the SPA uses `@supabase/supabase-js` in the browser (session in localStorage) and sends
  `Authorization: Bearer <access_token>`. Rust validates with Supabase Auth.
  - `public`: no auth. `user`: any signed-in user (401 otherwise). `admin`: primary admin email or
    `profiles.role='admin'` (401/403). Admin handlers use the service role, like `assertAdminApi`.
- **Cookies kept from the old app** (same names/semantics): `ling_ref` (affiliate code, set by the SPA
  from `?ref=`), `ling_acc_<orderNumber>` (HttpOnly order-access token set by `POST /api/checkout`),
  `ling_rd_<hex32>` (HttpOnly reader token, `Path=/api/reader/<id>`).
- **Caching:** public catalog reads send `Cache-Control: public, max-age=0, s-maxage=60,
  stale-while-revalidate=86400` (Vercel CDN). Per-user/live data sends `private, no-store`.
  Admin writes also clear the per-instance cache (`state.cache.invalidate_prefix("store:")`).
- Demo mode (Supabase env missing): read endpoints return defaults (`isDemoMode: true`), writes 503.

## Public reads (new — replace server components)

| Method & path | Auth | Response |
|---|---|---|
| GET `/api/storefront` | public, CDN | `{ settings, blocks, products, isDemoMode }` — port of `getStorefrontBundle` |
| GET `/api/products/:slug` | public, CDN | `{ product, variants, courseSections, availability, orderBumpProduct, recentDonations, settings, isDemoMode }` — port of `getProductBySlug`; 404 `{error}` when product missing/not published |
| GET `/api/checkout-config/:slug` | public, no-store | same as above **plus** `enabledPaymentMethods: string[]` (`getActivePaymentMethods`). Starts payment-channel auto-detect in the background when due (old `after()` in checkout page) |
| GET `/api/orders/:orderNumber` | public (cookie-aware), no-store | Order page data (port of `src/app/orders/[orderNumber]/page.tsx`): `{ order: {order_number, payment_status, payment_method, total_amount, subtotal_amount, discount_amount, shipping_amount, buyer_name, buyer_email, created_at, paid_at, payment_instructions, payment_expires_at}, item: {product_title, product_type, quantity} \| null, accessUrl: string \| null (only if ling_acc cookie verifies), snapRedirectUrl: string \| null, source: "db" \| "midtrans" }`. Runs the live Midtrans sync when pending and older than 10 s. QR SVG is rendered client-side from `payment_instructions.qrString`. |
| GET `/api/access/:token` | public (token), no-store | `loadOrderAccess(token)` result, 404 when invalid |
| GET `/api/me` | user, no-store | `{ user: {id, email}, profile, isAdmin }` (port of `getCurrentUserProfile`) |

## Existing endpoints (ported 1:1 from `src/app/api/**/route.ts`)

Checkout & payments: POST `/api/checkout`, POST `/api/webhooks/midtrans`,
GET `/api/orders/:orderNumber/status[?live=1]`, POST `/api/vouchers/validate`,
GET `/api/appointments/:productId/slots?date=`, GET `/api/access/:token/download/:assetId`,
POST `/api/analytics/track`, GET `/api/cron/keepalive`.

Member: PUT `/api/member/profile`, POST `/api/member/ebooks/:id/session`,
POST `/api/member/ebooks/:id/progress`, POST `/api/portal/course/progress`,
GET `/api/portal/download/:assetId` (**SPA note:** browser navigation can't send a bearer header — accept
`?access_token=` as a fallback for this GET only).
Reader: GET `/api/reader/:id` (cookie). Covers: GET `/api/ebooks/:id/cover`.
Affiliate: POST `/api/affiliate/register`, POST `/api/affiliate/payout`.

Admin (all `admin`): PUT `/api/admin/blocks`, PATCH `/api/admin/orders`,
POST `/api/admin/payment-methods/detect`, POST/PUT/DELETE `/api/admin/products`,
POST `/api/admin/products/cover` (multipart `file`), PUT/PATCH `/api/admin/settings`,
POST/DELETE `/api/admin/vouchers`, POST/DELETE `/api/admin/webhooks`, POST `/api/admin/webhooks/test`,
POST/PUT/DELETE `/api/admin/ebooks`, POST/DELETE `/api/admin/ebooks/grants`,
GET/POST `/api/admin/ebooks/upload` (GET `?thumb=` proxies the Drive thumbnail).

Removed (handled in the SPA by supabase-js): `/api/auth/callback`, `/api/auth/signout`.

## Member reads (new, `user`, no-store)

| Path | Response |
|---|---|
| GET `/api/member/dashboard` | `{ library, orders, courses, memberships, schedule }` (`lib/member-data.ts`, user key) |
| GET `/api/member/library` | `{ library }` (RPC `get_member_library`) |
| GET `/api/member/orders` | `{ orders }` (`getMemberOrders(50)`) |
| GET `/api/member/courses` | `{ courses }` |
| GET `/api/member/memberships` | `{ memberships }` |
| GET `/api/member/schedule` | `{ bookings, tickets }` (shape of `getMemberSchedule`) |
| GET `/api/member/digital` | `{ assets }` (page `member/(area)/digital`) |
| GET `/api/member/ebooks/:id/reader` | `{ ebook: {id,title,author,page_count}, progress: {page, bookmarks} \| null, watermark }`; 403 `{error, locked:true}` if `can_read_ebook` is false; 404 if missing |
| GET `/api/portal/course/:slug` | `{ product, sections, completedLessonIds }`; 404 unless course |
| GET `/api/affiliate/me` | `{ affiliate \| null, products, programEnabled, settings }` |

## Admin reads (new, `admin`, no-store) — one per old admin page

| Path | Response (props of the old page/component) |
|---|---|
| GET `/api/admin/shell` | `{ settings, isMidtransActive }` (admin layout) |
| GET `/api/admin/overview` | data of `src/app/admin/page.tsx` (`{ revenue, paidOrders, productCount, pageViews, recentOrders }`) |
| GET `/api/admin/analytics` | data of `src/app/admin/analytics/page.tsx` |
| GET `/api/admin/affiliates` | `{ affiliates, settings }` |
| GET `/api/admin/builder` | `{ settings, blocks, products, isDemoMode }` |
| GET `/api/admin/ebooks` | `{ ebooks, products, grants }` |
| GET `/api/admin/integrations` | `{ settings, webhooks, midtransConfig, configuredMethods, channels, detectedAt }` |
| GET `/api/admin/orders` | `{ orders }` |
| GET `/api/admin/products` | `{ products }` (excluding `metadata->deleted_at` not null) |
| GET `/api/admin/vouchers` | `{ vouchers }` |

## Known bugs to fix during the port (agreed)

- `/api/auth/callback` open redirect — gone (SPA handles auth).
- Voucher / referral lookups use exact case-insensitive match (escape LIKE wildcards).
- `/api/admin/webhooks/test` always requires admin.
- `/api/member/ebooks/:id/progress` only updates `ebooks.page_count` when `can_read_ebook` is true.
- Admin product PUT must not insert a duplicate `product_digital_assets` row when the same URL exists.
