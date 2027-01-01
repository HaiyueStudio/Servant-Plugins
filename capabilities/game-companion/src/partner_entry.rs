// Cross-component fixtures are built once in the host test target.
#[cfg(not(test))]
include!("partner.rs");
