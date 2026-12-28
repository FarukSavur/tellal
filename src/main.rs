use gtk::glib::ExitCode;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--is") {
        tellal::is::calis();
        return ExitCode::SUCCESS;
    }
    tellal::uygulama::calistir()
}
