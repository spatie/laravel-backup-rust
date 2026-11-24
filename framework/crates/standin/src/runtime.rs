use serde_json::{Map, Value};
use spatie_laravel_contracts::{
    Binding, Command, CommandOutput, Commands, Config, Container, Error, Lifetime, Result, Runtime,
    ServiceProvider, services::Service,
};
use std::{any::TypeId, cell::RefCell, collections::HashMap, sync::Arc};

#[derive(Default)]
pub struct JsonConfig {
    values: Map<String, Value>,
}

impl Config for JsonConfig {
    fn get(&self, key: &str) -> Option<Value> {
        let mut segments = key.split('.');
        let mut value = self.values.get(segments.next()?)?;
        for segment in segments {
            value = value.as_object()?.get(segment)?;
        }
        Some(value.clone())
    }

    fn set(&mut self, key: &str, value: Value) -> Result<()> {
        let segments: Vec<_> = key.split('.').collect();
        if segments.iter().any(|segment| segment.is_empty()) {
            return Err(Error::Invalid(
                "config keys cannot contain empty segments".into(),
            ));
        }
        let mut values = &mut self.values;
        for segment in &segments[..segments.len() - 1] {
            values = values
                .entry(*segment)
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .ok_or_else(|| Error::Invalid(format!("{segment} is not an object")))?;
        }
        values.insert(segments[segments.len() - 1].to_owned(), value);
        Ok(())
    }

    fn defaults(&mut self, namespace: &str, values: Value) -> Result<()> {
        if namespace.is_empty() || namespace.contains('.') {
            return Err(Error::Invalid(
                "config namespace must be one nonempty segment".into(),
            ));
        }
        let Value::Object(mut defaults) = values else {
            return Err(Error::Invalid("config defaults must be an object".into()));
        };
        if let Some(existing) = self.values.get(namespace) {
            let existing = existing
                .as_object()
                .ok_or_else(|| Error::Invalid(format!("{namespace} is not an object")))?;
            defaults.extend(existing.clone());
        }
        self.values
            .insert(namespace.to_owned(), Value::Object(defaults));
        Ok(())
    }
}

#[derive(Default)]
pub struct LocalContainer {
    bindings: HashMap<TypeId, Binding>,
    singletons: RefCell<HashMap<TypeId, Service>>,
    scoped: RefCell<HashMap<TypeId, Service>>,
    resolving: RefCell<Vec<(TypeId, Lifetime)>>,
}

struct ResolutionGuard<'a>(&'a RefCell<Vec<(TypeId, Lifetime)>>);

impl Drop for ResolutionGuard<'_> {
    fn drop(&mut self) {
        self.0.borrow_mut().pop();
    }
}

impl Container for LocalContainer {
    fn bind(&mut self, id: TypeId, name: &'static str, binding: Binding) -> Result<()> {
        if self.bindings.contains_key(&id) {
            return Err(Error::Duplicate(name.into()));
        }
        self.bindings.insert(id, binding);
        Ok(())
    }

    fn resolve(&self, id: TypeId, name: &'static str) -> Result<Service> {
        let binding = self
            .bindings
            .get(&id)
            .ok_or_else(|| Error::NotFound(name.into()))?;
        {
            let resolving = self.resolving.borrow();
            if resolving
                .iter()
                .any(|(resolving_id, _)| *resolving_id == id)
            {
                return Err(Error::Resolution(format!("circular dependency: {name}")));
            }
            if binding.lifetime == Lifetime::Scoped
                && resolving
                    .iter()
                    .any(|(_, lifetime)| *lifetime == Lifetime::Singleton)
            {
                return Err(Error::Resolution(format!(
                    "singleton cannot capture scoped service: {name}"
                )));
            }
        }
        let cached = match binding.lifetime {
            Lifetime::Singleton => self.singletons.borrow().get(&id).cloned(),
            Lifetime::Scoped => self.scoped.borrow().get(&id).cloned(),
            Lifetime::Transient => None,
        };
        if let Some(service) = cached {
            return Ok(service);
        }
        self.resolving.borrow_mut().push((id, binding.lifetime));
        let _guard = ResolutionGuard(&self.resolving);
        let service = (binding.factory)(self)?;
        match binding.lifetime {
            Lifetime::Singleton => {
                self.singletons.borrow_mut().insert(id, service.clone());
            }
            Lifetime::Scoped => {
                self.scoped.borrow_mut().insert(id, service.clone());
            }
            Lifetime::Transient => {}
        }
        Ok(service)
    }

    fn reset_scope(&mut self) {
        self.scoped.get_mut().clear();
    }
}

#[derive(Default)]
pub struct LocalCommands {
    commands: HashMap<String, Arc<dyn Command>>,
}

impl Commands for LocalCommands {
    fn register(&mut self, command: Arc<dyn Command>) -> Result<()> {
        if self.commands.contains_key(command.name()) {
            return Err(Error::Duplicate(command.name().into()));
        }
        self.commands.insert(command.name().into(), command);
        Ok(())
    }

    fn find(&self, name: &str) -> Result<Arc<dyn Command>> {
        self.commands
            .get(name)
            .cloned()
            .ok_or_else(|| Error::NotFound(name.into()))
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.commands.keys().cloned().collect();
        names.sort();
        names
    }
}

#[derive(Default)]
pub struct Application {
    config: JsonConfig,
    container: LocalContainer,
    commands: LocalCommands,
}

impl Application {
    /// All providers register before any provider boots. Errors discard the partial app.
    pub fn boot(config: JsonConfig, providers: &[&dyn ServiceProvider]) -> Result<Self> {
        let mut app = Self {
            config,
            ..Self::default()
        };
        for provider in providers {
            provider.register(&mut app)?;
        }
        for provider in providers {
            provider.boot(&mut app)?;
        }
        Ok(app)
    }

    /// Every command invocation starts a new request/job scope.
    pub fn run(&mut self, name: &str, args: &[String]) -> Result<CommandOutput> {
        self.container.reset_scope();
        self.commands.find(name)?.run(self, args)
    }
}

impl Runtime for Application {
    fn config(&self) -> &dyn Config {
        &self.config
    }
    fn config_mut(&mut self) -> &mut dyn Config {
        &mut self.config
    }
    fn container(&self) -> &dyn Container {
        &self.container
    }
    fn container_mut(&mut self) -> &mut dyn Container {
        &mut self.container
    }
    fn commands(&self) -> &dyn Commands {
        &self.commands
    }
    fn commands_mut(&mut self) -> &mut dyn Commands {
        &mut self.commands
    }
}
