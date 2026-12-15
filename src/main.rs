use gpui_kit::*;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init()
        .ok();

    let path = fixstock::db::db_path();
    let pool = fixstock::db::init_pool(&path).expect("数据库初始化失败");
    let pool_for_window = pool.clone();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
            let pool = pool_for_window.clone();
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                move |_, cx| {
                    let pool = pool.clone();
                    cx.new(move |cx| fixstock::ui::App::new(cx, pool.clone()))
                },
            )
            .detach_and_log_err(cx);
        });
}
