import * as React from "react";
import { BrowserRouter, Navigate, Route, Routes, useLocation, useNavigationType } from "react-router";
import { ToastProvider } from "@/components/ui/custom-toast";
import { AppErrorBoundary, NotFoundView } from "@/components/app/states";
import {
  AdminSkeleton,
  CheckoutSkeleton,
  MemberSkeleton,
  OrderSkeleton,
  ProductSkeleton,
} from "@/components/app/skeletons";
import { HomePage } from "@/pages/storefront/home-page";
import { ProductsPage } from "@/pages/storefront/products-page";
import { loadCheckoutPage, loadProductPage } from "./preload";
import { memberPages } from "./member-routes";
import { adminPages } from "./admin-routes";

/**
 * Declarative routing (BrowserRouter + React.lazy) instead of the data router: ~19 KB gzip less in
 * the entry chunk. Navigations run inside React transitions, so the current page stays on screen
 * while the next route's chunk downloads; Suspense fallbacks only show on a cold first load.
 */
type PageModule = { Component: React.ComponentType };
function page(load: () => Promise<PageModule>) {
  return React.lazy(() => load().then((m) => ({ default: m.Component })));
}

const ProductPage = page(loadProductPage);
const CheckoutPage = page(loadCheckoutPage);
const OrderPage = page(() => import("@/pages/checkout/order-page"));
const AccessPage = page(() => import("@/pages/checkout/access-page"));
const LoginPage = page(() => import("@/pages/auth/login-page"));
const RegisterPage = page(() => import("@/pages/auth/register-page"));
const InternalGatePage = page(() => import("@/pages/auth/internal-gate-page"));
const AuthCallbackPage = page(() => import("@/pages/auth/callback-page"));
const ReaderPage = page(() => import("@/pages/member/reader"));
const MemberLayout = page(() => import("@/pages/member/layout"));
const CoursePage = page(() => import("@/pages/portal/course-page"));
const AffiliatePage = page(() => import("@/pages/affiliate/affiliate-page"));
const AffiliateJoinPage = page(() => import("@/pages/affiliate/join-page"));
const AdminLayout = page(() => import("@/pages/admin/layout"));

const Member = {
  Dashboard: page(memberPages.dashboard),
  Akun: page(memberPages.akun),
  Digital: page(memberPages.digital),
  Ebooks: page(memberPages.ebooks),
  Jadwal: page(memberPages.jadwal),
  Kelas: page(memberPages.kelas),
  Membership: page(memberPages.membership),
  Pesanan: page(memberPages.pesanan),
};
const Admin = {
  Overview: page(adminPages.overview),
  Analytics: page(adminPages.analytics),
  Affiliates: page(adminPages.affiliates),
  Builder: page(adminPages.builder),
  Ebooks: page(adminPages.ebooks),
  Integrations: page(adminPages.integrations),
  Orders: page(adminPages.orders),
  Products: page(adminPages.products),
  Vouchers: page(adminPages.vouchers),
};

const Blank = () => <div className="min-h-screen bg-canvas" />;
const MemberFallback = () => (
  <div className="mx-auto max-w-6xl px-4 py-6">
    <MemberSkeleton />
  </div>
);
const AdminFallback = () => (
  <div className="mx-auto max-w-7xl px-4 py-6">
    <AdminSkeleton />
  </div>
);

function lazyEl(Comp: React.ComponentType, Fallback: React.ComponentType = Blank) {
  return (
    <React.Suspense fallback={<Fallback />}>
      <Comp />
    </React.Suspense>
  );
}

/** Scroll to top on new pages; restore the previous position on back/forward. */
const scrollPositions = new Map<string, number>();
function ScrollManager() {
  const location = useLocation();
  const navType = useNavigationType();

  React.useEffect(() => {
    if ("scrollRestoration" in history) history.scrollRestoration = "manual";
  }, []);

  React.useEffect(() => {
    const key = location.key;
    let frame = 0;
    const onScroll = () => {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        scrollPositions.set(key, window.scrollY);
      });
    };
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      window.removeEventListener("scroll", onScroll);
      if (frame) cancelAnimationFrame(frame);
    };
  }, [location.key]);

  React.useLayoutEffect(() => {
    if (navType !== "POP") {
      if (!location.hash) window.scrollTo(0, 0);
      return;
    }
    const target = scrollPositions.get(location.key) ?? 0;
    let tries = 0;
    let frame = 0;
    const attempt = () => {
      // Data may still be rendering: retry until the page is tall enough (max ~1 s).
      if (document.documentElement.scrollHeight - window.innerHeight >= target || tries > 60) {
        window.scrollTo(0, target);
        return;
      }
      tries += 1;
      frame = requestAnimationFrame(attempt);
    };
    attempt();
    return () => cancelAnimationFrame(frame);
  }, [location.key, location.hash, navType]);

  return null;
}

function AppRoutes() {
  return (
    <Routes>
      <Route index element={<HomePage />} />
      <Route path="products" element={<ProductsPage />} />
      <Route path="p/:slug" element={lazyEl(ProductPage, ProductSkeleton)} />
      <Route path="checkout/:slug" element={lazyEl(CheckoutPage, CheckoutSkeleton)} />
      <Route path="orders/:orderNumber" element={lazyEl(OrderPage, OrderSkeleton)} />
      <Route path="access/:token" element={lazyEl(AccessPage, OrderSkeleton)} />

      <Route path="login" element={lazyEl(LoginPage)} />
      <Route path="register" element={lazyEl(RegisterPage)} />
      <Route path="internal-gate" element={lazyEl(InternalGatePage)} />
      <Route path="auth/callback" element={lazyEl(AuthCallbackPage)} />

      <Route path="member/baca/:id" element={lazyEl(ReaderPage)} />
      <Route path="member" element={lazyEl(MemberLayout, MemberFallback)}>
        <Route index element={<Member.Dashboard />} />
        <Route path="akun" element={<Member.Akun />} />
        <Route path="digital" element={<Member.Digital />} />
        <Route path="ebooks" element={<Member.Ebooks />} />
        <Route path="jadwal" element={<Member.Jadwal />} />
        <Route path="kelas" element={<Member.Kelas />} />
        <Route path="membership" element={<Member.Membership />} />
        <Route path="pesanan" element={<Member.Pesanan />} />
      </Route>
      <Route path="portal" element={<Navigate to="/member" replace />} />
      <Route path="portal/course/:slug" element={lazyEl(CoursePage, MemberFallback)} />

      <Route path="affiliate" element={lazyEl(AffiliatePage, MemberFallback)} />
      <Route path="affiliate/join" element={lazyEl(AffiliateJoinPage, MemberFallback)} />

      <Route path="admin" element={lazyEl(AdminLayout, AdminFallback)}>
        <Route index element={<Admin.Overview />} />
        <Route path="analytics" element={<Admin.Analytics />} />
        <Route path="affiliates" element={<Admin.Affiliates />} />
        <Route path="builder" element={<Admin.Builder />} />
        <Route path="ebooks" element={<Admin.Ebooks />} />
        <Route path="integrations" element={<Admin.Integrations />} />
        <Route path="orders" element={<Admin.Orders />} />
        <Route path="products" element={<Admin.Products />} />
        <Route path="vouchers" element={<Admin.Vouchers />} />
      </Route>

      <Route path="*" element={<NotFoundView />} />
    </Routes>
  );
}

export function App() {
  return (
    <BrowserRouter>
      <ToastProvider>
        <ScrollManager />
        <AppErrorBoundary>
          <AppRoutes />
        </AppErrorBoundary>
      </ToastProvider>
    </BrowserRouter>
  );
}
