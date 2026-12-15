mod imports;
mod model;
mod ui;

use std::borrow::Cow;

use gpui_kit::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use ui::AgentReplay;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "-h" | "--help"))
    {
        println!("{}", imports::USAGE);
        return;
    }
    let sources = imports::Sources::parse(args.into_iter()).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    run(sources);
}

fn run(sources: imports::Sources) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            init(cx);
            // Les dimensions de la fenêtre native sont en pixels logiques.
            let bounds = Bounds::centered(None, size(px(1080.), px(620.)), cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let opening = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(820.), px(480.))),
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    window.set_window_title("AgentReplay");
                    cx.new(|cx| AgentReplay::new(sources, window, cx))
                },
            );
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    eprintln!("Impossible d’ouvrir AgentReplay — {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
}

fn init(cx: &mut App) {
    gpui_kit::init(cx);
    ui::bind_keys(cx);
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/inter/Inter-Regular.ttf")),
            Cow::Borrowed(include_bytes!("../assets/inter/Inter-SemiBold.ttf")),
            Cow::Borrowed(include_bytes!(
                "../assets/jetbrains-mono/JetBrainsMono-Regular.ttf"
            )),
        ])
        .expect("Impossible de charger les polices intégrées");
}
