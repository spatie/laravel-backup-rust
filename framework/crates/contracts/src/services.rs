use crate::{Error, Result};
use std::{
    any::{Any, TypeId, type_name},
    sync::Arc,
};

pub type Service = Arc<dyn Any + Send + Sync>;
pub type Factory = Arc<dyn Fn(&dyn Container) -> Result<Service> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifetime {
    Transient,
    Singleton,
    Scoped,
}

#[derive(Clone)]
pub struct Binding {
    pub lifetime: Lifetime,
    pub factory: Factory,
}

/// The erased operations keep this boundary object-safe. Use the typed functions below.
pub trait Container {
    fn bind(&mut self, id: TypeId, name: &'static str, binding: Binding) -> Result<()>;
    fn resolve(&self, id: TypeId, name: &'static str) -> Result<Service>;
    /// Forget scoped instances between requests or jobs, retaining singleton instances.
    fn reset_scope(&mut self);
}

pub fn bind<T, F>(container: &mut dyn Container, lifetime: Lifetime, factory: F) -> Result<()>
where
    T: Any + Send + Sync,
    F: Fn(&dyn Container) -> Result<T> + Send + Sync + 'static,
{
    container.bind(
        TypeId::of::<T>(),
        type_name::<T>(),
        Binding {
            lifetime,
            factory: Arc::new(move |container| Ok(Arc::new(factory(container)?))),
        },
    )
}

pub fn instance<T: Any + Send + Sync>(container: &mut dyn Container, value: T) -> Result<()> {
    let service: Service = Arc::new(value);
    container.bind(
        TypeId::of::<T>(),
        type_name::<T>(),
        Binding {
            lifetime: Lifetime::Singleton,
            factory: Arc::new(move |_| Ok(service.clone())),
        },
    )
}

/// Explicit, runtime-local facade access without process-global state.
pub fn resolve<T: Any + Send + Sync>(container: &dyn Container) -> Result<Arc<T>> {
    container
        .resolve(TypeId::of::<T>(), type_name::<T>())?
        .downcast::<T>()
        .map_err(|_| Error::Resolution(format!("wrong type for {}", type_name::<T>())))
}
