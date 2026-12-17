use gpui_kit::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    fixstock::update::cleanup_old_executables();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("FixStock {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--check-update") {
        match fixstock::update::check_latest() {
            Ok(fixstock::update::CheckResult::Available(info)) => {
                println!(
                    "发现新版本 v{}（{}，{}）",
                    info.version, info.tag, info.html_url
                );
                if !info.notes.trim().is_empty() {
                    println!("{}", info.notes.trim());
                }
            }
            Ok(fixstock::update::CheckResult::UpToDate { current, latest }) => {
                println!("当前已是最新版本 v{current}（最新 v{latest}）");
            }
            Err(e) => {
                eprintln!("检查更新失败: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--download-update") {
        let dir = args
            .get(pos + 1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        match fixstock::update::run_download_for_test(&dir) {
            Ok((ver, path)) => println!("已下载并校验 v{ver}: {}", path.display()),
            Err(e) => {
                eprintln!("下载更新失败: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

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
        .with_assets(gpui_kit::assets::AllAssets)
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
