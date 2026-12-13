use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    LaunchGui(Option<PathBuf>),
    ListFormats,
    Inspect(PathBuf),
    DumpText(PathBuf),
    ShowHelp,
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<CliAction, String> {
    let mut iter = args.into_iter().skip(1);
    match iter.next().as_deref() {
        None => Ok(CliAction::LaunchGui(None)),
        Some("-h" | "--help") => Ok(CliAction::ShowHelp),
        Some("--formats") => Ok(CliAction::ListFormats),
        Some("--inspect") => iter
            .next()
            .map(|p| CliAction::Inspect(PathBuf::from(p)))
            .ok_or_else(|| "falta la ruta después de --inspect".to_owned()),
        Some("--dump-text") => iter
            .next()
            .map(|p| CliAction::DumpText(PathBuf::from(p)))
            .ok_or_else(|| "falta la ruta después de --dump-text".to_owned()),
        Some(path) => Ok(CliAction::LaunchGui(Some(PathBuf::from(path)))),
    }
}

pub fn run_cli(action: CliAction) -> i32 {
    let _ = action;
    0
}
