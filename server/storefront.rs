//! Public catalog reads (port of `src/lib/storefront-data.ts`). Uses the anon key (RLS applies)
//! and a 60 s per-instance cache under `store:` keys; admin writes call [`invalidate`].

use std::time::Duration;

use serde_json::{Value, json};

use crate::error::ApiResult;
use crate::state::SharedState;
use crate::supabase::Key;

const CACHE_TTL: Duration = Duration::from_secs(60);

pub const SETTINGS_COLUMNS: &str = "id, brand_name, handle, tagline, bio, avatar_url, verified_badge, theme_config, social_links, seo_config, pixels_config, shipping_options, default_affiliate_commission_pct, affiliate_auto_approve, updated_at";

pub const PRODUCT_COLUMNS: &str = "id, slug, type, title, short_description, description, thumbnail_url, gallery_urls, price, compare_at_price, is_pay_what_you_want, min_price, status, is_featured, stock_quantity, order_bump_product_id, order_bump_price, order_bump_headline, affiliate_enabled, affiliate_commission_pct, metadata, created_at, updated_at";

const BLOCK_COLUMNS: &str = "id, type, title, subtitle, url, image_url, product_id, badge_text, layout_style, is_active, sort_order, click_count, metadata";

/// `DEFAULT_STORE_SETTINGS` from `src/lib/demo-data.ts`.
pub fn default_store_settings() -> Value {
    json!({
        "id": "primary-store-settings",
        "brand_name": "Ling Store",
        "handle": "lingstore",
        "tagline": "Produk Digital, Kelas Online & Konsultasi",
        "bio": "Selamat datang di halaman resmi kami. Pilih produk, kelas, atau layanan di bawah ini.",
        "avatar_url": null,
        "verified_badge": true,
        "theme_config": {
            "preset": "neo-cyan",
            "backgroundColor": "#f4f6fb",
            "surfaceColor": "#ffffff",
            "borderColor": "#e4e9f2",
            "textColor": "#0b1736",
            "mutedTextColor": "#5b6b86",
            "accentColor": "#2152eb",
            "accentTextColor": "#ffffff",
            "secondaryAccentColor": "#14b8a6",
            "buttonRadius": "xl"
        },
        "social_links": [],
        "seo_config": {
            "metaTitle": "Ling Store — Official Storefront",
            "metaDescription": "Produk digital, kelas online, konsultasi 1-on-1, event, dan membership resmi.",
            "ogImageUrl": ""
        },
        "pixels_config": { "metaPixelId": "", "tiktokPixelId": "", "ga4MeasurementId": "" },
        "shipping_options": [
            { "code": "jne-reg", "name": "JNE Reguler", "estimatedDays": "2-4 hari", "cost": 18000 },
            { "code": "jnt-exp", "name": "J&T Express", "estimatedDays": "2-3 hari", "cost": 20000 },
            { "code": "sicepat", "name": "SiCepat BEST", "estimatedDays": "1-2 hari", "cost": 25000 }
        ],
        "default_affiliate_commission_pct": 20,
        "affiliate_auto_approve": true,
        "updated_at": "2026-01-01T00:00:00.000Z"
    })
}

/// Clears every storefront cache entry on this instance (call after admin writes).
pub fn invalidate(state: &SharedState) {
    state.cache.invalidate_prefix("store:");
}

/// `(settings, is_demo)`. Demo = Supabase not configured; a missing row/table falls back to
/// the defaults with `is_demo = false` (same as the Next app).
pub async fn get_store_settings(state: &SharedState) -> ApiResult<(Value, bool)> {
    let Some(db) = state.supa.as_ref() else { return Ok((default_store_settings(), true)) };
    if let Some(v) = state.cache.get("store:settings") {
        return Ok((v, false));
    }
    let res = db
        .from("store_settings", Key::Anon)
        .select(SETTINGS_COLUMNS)
        .eq("singleton_key", "primary")
        .maybe_single()
        .fetch()
        .await;
    match res {
        Ok(v) if v.is_object() => {
            state.cache.set("store:settings", v.clone(), CACHE_TTL);
            Ok((v, false))
        }
        Ok(_) => {
            let d = default_store_settings();
            state.cache.set("store:settings", d.clone(), CACHE_TTL);
            Ok((d, false))
        }
        // Network/schema problems: serve defaults, don't cache them
        Err(_) => Ok((default_store_settings(), false)),
    }
}

/// `{ settings, blocks, products, isDemoMode }`.
pub async fn get_storefront_bundle(state: &SharedState) -> ApiResult<Value> {
    let Some(db) = state.supa.as_ref() else {
        return Ok(json!({ "settings": default_store_settings(), "blocks": [], "products": [], "isDemoMode": true }));
    };
    if let Some(v) = state.cache.get("store:bundle") {
        return Ok(v);
    }
    let blocks_q = db
        .from("bio_blocks", Key::Anon)
        .select(BLOCK_COLUMNS)
        .eq("is_active", true)
        .order("sort_order.asc")
        .limit(100)
        .rows();
    let products_q = db
        .from("products", Key::Anon)
        .select(PRODUCT_COLUMNS)
        .eq("status", "published")
        .order("is_featured.desc")
        .order("created_at.desc")
        .limit(100)
        .rows();
    let (settings, blocks, products) = tokio::join!(get_store_settings(state), blocks_q, products_q);
    let (settings, _) = settings?;

    if matches!(&products, Err(e) if e.is("PGRST205")) {
        return Ok(json!({ "settings": default_store_settings(), "blocks": [], "products": [], "isDemoMode": false }));
    }
    let failed = blocks.is_err() || products.is_err();
    let bundle = json!({
        "settings": settings,
        "blocks": blocks.unwrap_or_default(),
        "products": products.unwrap_or_default(),
        "isDemoMode": false,
    });
    if !failed {
        state.cache.set("store:bundle", bundle.clone(), CACHE_TTL);
    }
    Ok(bundle)
}

fn empty_product_bundle(settings: Value, is_demo: bool) -> Value {
    json!({
        "product": null,
        "variants": [],
        "courseSections": [],
        "availability": [],
        "orderBumpProduct": null,
        "recentDonations": [],
        "settings": settings,
        "isDemoMode": is_demo,
    })
}

/// `{ product, variants, courseSections, availability, orderBumpProduct, recentDonations,
/// settings, isDemoMode }`; `product` is null when the slug doesn't exist (callers decide 404).
pub async fn get_product_by_slug(state: &SharedState, slug: &str) -> ApiResult<Value> {
    let Some(db) = state.supa.as_ref() else { return Ok(empty_product_bundle(default_store_settings(), true)) };
    let key = format!("store:product:{slug}");
    if let Some(v) = state.cache.get(&key) {
        return Ok(v);
    }

    let product_q = db.from("products", Key::Anon).select(PRODUCT_COLUMNS).eq("slug", slug).maybe_single().fetch();
    let (settings, product) = tokio::join!(get_store_settings(state), product_q);
    let (settings, _) = settings?;
    let product = match product {
        Ok(p) if p.is_object() => p,
        Ok(_) => {
            let v = empty_product_bundle(settings, false);
            state.cache.set(key, v.clone(), CACHE_TTL);
            return Ok(v);
        }
        Err(_) => return Ok(empty_product_bundle(settings, false)),
    };

    let id = product["id"].as_str().unwrap_or_default().to_string();
    let ptype = product["type"].as_str().unwrap_or_default();
    let bump_id = product["order_bump_product_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let (is_physical, is_course, is_appt, is_donation) =
        (ptype == "physical", ptype == "course", ptype == "appointment", ptype == "donation");

    let mut out = empty_product_bundle(settings, false);
    if !(is_physical || is_course || is_appt || is_donation || bump_id.is_some()) {
        out["product"] = product;
        state.cache.set(key, out.clone(), CACHE_TTL);
        return Ok(out);
    }

    let variants = async {
        if !is_physical {
            return vec![];
        }
        db.from("product_variants", Key::Anon)
            .select("id, product_id, name, sku, price_override, stock_quantity, weight_grams, is_active")
            .eq("product_id", &id)
            .eq("is_active", true)
            .rows()
            .await
            .unwrap_or_default()
    };
    let sections = async {
        if !is_course {
            return vec![];
        }
        db.from("course_sections", Key::Anon)
            .select("id, product_id, title, sort_order")
            .eq("product_id", &id)
            .order("sort_order.asc")
            .rows()
            .await
            .unwrap_or_default()
    };
    let lessons = async {
        if !is_course {
            return vec![];
        }
        db.from("course_lessons", Key::Anon)
            .select("id, section_id, product_id, title, content_type, video_url, body_markdown, duration_minutes, is_free_preview, sort_order")
            .eq("product_id", &id)
            .order("sort_order.asc")
            .rows()
            .await
            .unwrap_or_default()
    };
    let availability = async {
        if !is_appt {
            return vec![];
        }
        db.from("appointment_availability", Key::Anon)
            .select("id, product_id, day_of_week, start_time, end_time, is_active")
            .eq("product_id", &id)
            .eq("is_active", true)
            .rows()
            .await
            .unwrap_or_default()
    };
    let bump = async {
        let Some(bid) = bump_id.as_deref() else { return Value::Null };
        db.from("products", Key::Anon).select(PRODUCT_COLUMNS).eq("id", bid).maybe_single().fetch().await.unwrap_or(Value::Null)
    };
    let donations = async {
        if !is_donation {
            return vec![];
        }
        db.from("donations", Key::Anon)
            .select("id, supporter_name, is_anonymous, message, amount, created_at")
            .eq("product_id", &id)
            .eq("is_visible", true)
            .order("created_at.desc")
            .limit(10)
            .rows()
            .await
            .unwrap_or_default()
    };
    let (variants, sections, lessons, availability, bump, donations) =
        tokio::join!(variants, sections, lessons, availability, bump, donations);

    let course_sections: Vec<Value> = sections
        .into_iter()
        .map(|mut sec| {
            let sid = sec["id"].clone();
            let own: Vec<Value> = lessons.iter().filter(|l| l["section_id"] == sid).cloned().collect();
            sec["lessons"] = Value::Array(own);
            sec
        })
        .collect();

    out["product"] = product;
    out["variants"] = Value::Array(variants);
    out["courseSections"] = Value::Array(course_sections);
    out["availability"] = Value::Array(availability);
    out["orderBumpProduct"] = bump;
    out["recentDonations"] = Value::Array(donations);
    state.cache.set(key, out.clone(), CACHE_TTL);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_shape() {
        let s = default_store_settings();
        assert_eq!(s["brand_name"], "Ling Store");
        assert_eq!(s["shipping_options"].as_array().unwrap().len(), 3);
        assert_eq!(s["shipping_options"][1]["cost"], 20000);
        assert_eq!(s["theme_config"]["accentColor"], "#2152eb");
    }

    #[test]
    fn empty_bundle_shape() {
        let b = empty_product_bundle(json!({}), true);
        assert!(b["product"].is_null());
        assert_eq!(b["isDemoMode"], true);
        assert!(b["courseSections"].as_array().unwrap().is_empty());
    }
}
