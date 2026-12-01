/** Member-area page chunks (one per tab), shared by the router and the idle preloader. */
export const memberPages = {
  dashboard: () => import("@/pages/member/dashboard"),
  akun: () => import("@/pages/member/akun"),
  digital: () => import("@/pages/member/digital"),
  ebooks: () => import("@/pages/member/ebooks"),
  jadwal: () => import("@/pages/member/jadwal"),
  kelas: () => import("@/pages/member/kelas"),
  membership: () => import("@/pages/member/membership"),
  pesanan: () => import("@/pages/member/pesanan"),
};

export function preloadMemberPages() {
  for (const load of Object.values(memberPages)) void load().catch(() => {});
}
