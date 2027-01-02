#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATIONS: ardios_profile::strict::CountingAlloc = ardios_profile::strict::CountingAlloc;

fn main() {
    ardios_app::env_names::accept_ardios_names();
    ardios_app::enter_pty_if_requested();
    let code = ardios_app::run(std::env::args_os());
    ardios_app::logging::flush();
    std::process::exit(code);
}
