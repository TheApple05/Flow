use mod_api::Hooks;
#[derive(Default)]
struct Empty;
#[mod_api::horizon_mod]
impl Hooks for Empty {}
