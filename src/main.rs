use eframe::egui;

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init()
        .ok();

    let path = fixstock::db::db_path();
    let pool = fixstock::db::init_pool(&path).expect("数据库初始化失败");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1024.0, 700.0])
            .with_title("FixStock - 手机维修进销存"),
        ..Default::default()
    };

    eframe::run_native(
        "FixStock",
        options,
        Box::new(move |cc| Ok(Box::new(fixstock::ui::App::new(cc, pool.clone())))),
    )
}
