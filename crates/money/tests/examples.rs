//! Runs every example in `examples/`, so the code the docs show is tested.

mod split_bill {
    include!("../examples/split_bill.rs");
    #[test]
    fn runs() {
        main().unwrap();
    }
}

mod vat_invoice {
    include!("../examples/vat_invoice.rs");
    #[test]
    fn runs() {
        main().unwrap();
    }
}

mod fx_triangulate {
    include!("../examples/fx_triangulate.rs");
    #[test]
    fn runs() {
        main().unwrap();
    }
}
