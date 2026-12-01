-- Aggregates paid-order revenue in the database for the admin overview/analytics pages,
-- instead of pulling up to 1,000 raw rows into the API (which also silently truncated totals).
-- Called by the Rust API with the service role; not exposed to anon/authenticated users.

create index if not exists idx_orders_paid_at on public.orders (paid_at) where payment_status = 'paid';

create or replace function public.admin_sales_summary(p_days integer default 7)
returns json
language sql
stable
security definer
set search_path = public
as $$
  with paid as (
    select total_amount, coalesce(paid_at, created_at) as ts
    from public.orders
    where payment_status = 'paid'
  ),
  days as (
    select (timezone('Asia/Jakarta', now())::date - g) as day
    from generate_series(0, greatest(p_days, 1) - 1) as g
  ),
  daily as (
    select timezone('Asia/Jakarta', ts)::date as day, sum(total_amount) as revenue
    from paid
    where ts >= now() - make_interval(days => greatest(p_days, 1) + 1)
    group by 1
  )
  select json_build_object(
    'paid_orders', (select count(*) from paid),
    'revenue', (select coalesce(sum(total_amount), 0) from paid),
    'days', (
      select coalesce(json_agg(json_build_object('day', d.day, 'revenue', coalesce(daily.revenue, 0)) order by d.day), '[]'::json)
      from days d left join daily on daily.day = d.day
    )
  );
$$;

revoke all on function public.admin_sales_summary(integer) from public, anon, authenticated;
grant execute on function public.admin_sales_summary(integer) to service_role;
