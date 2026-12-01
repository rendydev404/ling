//! Catalogue of payment methods charged through the Midtrans Core API
//! (port of `src/lib/payment-methods.ts`; UI-only fields stay in the SPA).

pub const PAYMENT_METHOD_CODES: &[&str] =
    &["qris", "gopay", "shopeepay", "bca_va", "bni_va", "bri_va", "mandiri_bill", "permata_va", "cimb_va"];

pub fn is_payment_method_code(code: &str) -> bool {
    PAYMENT_METHOD_CODES.contains(&code)
}

/// `"qris" | "ewallet" | "va"`.
pub fn group(code: &str) -> &'static str {
    match code {
        "qris" => "qris",
        "gopay" | "shopeepay" => "ewallet",
        _ => "va",
    }
}

pub fn label(code: &str) -> &'static str {
    match code {
        "qris" => "QRIS",
        "gopay" => "GoPay",
        "shopeepay" => "ShopeePay",
        "bca_va" => "BCA Virtual Account",
        "bni_va" => "BNI Virtual Account",
        "bri_va" => "BRI Virtual Account",
        "mandiri_bill" => "Mandiri Bill Payment",
        "permata_va" => "Permata Virtual Account",
        "cimb_va" => "CIMB Niaga Virtual Account",
        _ => "Metode pembayaran",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_groups() {
        assert!(is_payment_method_code("qris"));
        assert!(!is_payment_method_code("credit_card"));
        assert_eq!(group("gopay"), "ewallet");
        assert_eq!(group("mandiri_bill"), "va");
        assert_eq!(label("bca_va"), "BCA Virtual Account");
    }
}
