mod app;
mod canvas_utils;
mod components;
mod supabase;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
