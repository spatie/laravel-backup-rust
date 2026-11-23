#![doc = include_str!("../../../README.md")]

pub mod adapters;
pub mod cloud;
pub mod database;
pub mod filesystem;
pub mod locking;
pub mod notifications;
mod runtime;
pub mod scheduling;

pub use runtime::{Application, JsonConfig, LocalCommands, LocalContainer};

#[cfg(doctest)]
mod guide {
    #[doc = include_str!("../../../docs/introduction.md")]
    mod introduction {}
    #[doc = include_str!("../../../docs/basic-usage/service-providers.md")]
    mod providers {}
    #[doc = include_str!("../../../docs/basic-usage/config-and-services.md")]
    mod config {}
    #[doc = include_str!("../../../docs/basic-usage/models-and-migrations.md")]
    mod models {}
    #[doc = include_str!("../../../docs/basic-usage/commands.md")]
    mod commands {}
    #[doc = include_str!("../../../docs/basic-usage/testing.md")]
    mod testing {}
    #[doc = include_str!("../../../docs/advanced-usage/replacing-the-runtime.md")]
    mod replacing {}
}
