pub fn app() -> laravel::Application {
    laravel::Application::configure()
        .replace_env(laravel::config::Env::default())
        .create()
}
