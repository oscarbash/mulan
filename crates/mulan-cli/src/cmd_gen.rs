use crate::error_reporting::ToReport as _;
use crate::i18n::{Locale, t};

/// Executes the subcommand:
///
/// ```sh
/// $ mulan gen ...
/// ```
pub fn execute() -> miette::Result<()> {
    let config = mulan_config::Config::locate_and_read()
        .map_err(|err| err.to_report(&mulan_config::Config::dummy()))?;
    let bundle = mulan_parser::Bundle::from_fs(&config).map_err(|err| err.to_report(&config))?;
    let files = mulan_gen::generate(&config, &bundle).map_err(|err| err.to_report(&config))?;
    files.write().map_err(|err| err.to_report(&config))?;
    let targets = config.generate.expect("mulan-gen verified they exist");
    for target in &targets {
        let log = match target {
            mulan_config::Target::Rust(target_conf) => t::cmd_gen::Log {
                bold: crate::style::bold,
                path: target_conf.file.as_str(),
                path_markup: crate::style::fs_path,
                target: target.language().name(),
            },
        };
        #[expect(clippy::print_stderr, reason = "deliberate logging")]
        {
            eprintln!("{}", log.get_in(Locale::default()));
        }
    }
    Ok(())
}
