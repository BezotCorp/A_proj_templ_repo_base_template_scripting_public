pub(crate) trait Command {
    fn run(&self) -> Result<(), String>;
    fn help(&self) -> &'static str;
}
