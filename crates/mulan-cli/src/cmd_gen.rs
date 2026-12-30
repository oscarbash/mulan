use crate::error_reporting::ToReport as _;
use crate::i18n::{Locale, t};

/// Executes the subcommand:
///
/// ```sh
/// $ mulan gen ...
/// ```
pub fn execute(args: &crate::GenArgs) -> miette::Result<()> {
    let config = mulan_config::Config::locate_and_read()
        .map_err(|err| err.to_report(&mulan_config::Config::dummy()))?;
    let bundle = mulan_parser::Bundle::from_fs(&config).map_err(|err| err.to_report(&config))?;
    let files = mulan_gen::generate(&config, &bundle).map_err(|err| err.to_report(&config))?;
    if args.check {
        self::check(&config, &files)?;
    } else {
        self::generate(&config, &files)?;
    }
    Ok(())
}

fn generate(
    config: &mulan_config::Config,
    files: &mulan_gen::GeneratedFiles,
) -> miette::Result<()> {
    files.write().map_err(|err| err.to_report(config))?;
    let targets = {
        config
            .generate
            .as_ref()
            .expect("mulan-gen verified they exist")
    };
    for target in targets {
        let log = t::cmd_gen::Generated {
            bold: crate::style::bold,
            path: target.path().as_str(),
            path_markup: crate::style::fs_path,
            target: target.language().name(),
        }
        .get_in(Locale::default());
        #[expect(clippy::print_stderr, reason = "deliberate logging")]
        {
            eprintln!("{log}");
        }
    }
    Ok(())
}

fn check(config: &mulan_config::Config, files: &mulan_gen::GeneratedFiles) -> miette::Result<()> {
    files.check().map_err(|err| err.to_report(config))?;
    let log = t::cmd_gen::Checked.get_in(Locale::default());
    #[expect(clippy::print_stderr, reason = "deliberate logging")]
    {
        eprintln!("{log}");
    }
    Ok(())
}
