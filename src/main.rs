use gpui_kit::*;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init()
        .ok();

    let cfg = fixstock::config::AppConfig::load();
    let data_dir = cfg
        .data_dir
        .clone()
        .unwrap_or_else(fixstock::config::install_dir);
    fixstock::db::set_data_dir(data_dir.clone());
    let path = fixstock::db::db_path();
    let pool = fixstock::db::init_pool(&path).expect("数据库初始化失败");
    if let Err(e) = fixstock::service::auto_backup_if_due(&pool) {
        tracing::warn!("自动备份失败: {e}");
    }
    let pool_for_window = pool.clone();

    let platform = gpui_kit::platform::current_platform(false);
    gpui_kit::Application::new_inaccessible(platform)
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(1520.0), px(900.0)), cx);
            let pool = pool_for_window.clone();
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1400.0), px(820.0))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("FixStock".into()),
                        ..Default::default()
                    }),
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
