mod app;
mod components;
mod storage;

use app::App;
use leptos::prelude::*;

fn main() {
    mount_to_body(|| view! { <App /> });
}
