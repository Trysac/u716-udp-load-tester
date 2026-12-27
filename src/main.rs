fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    std::process::exit(udp_load_tester::cli::run(
        args,
        stdin.lock(),
        &mut stdout,
        &mut stderr,
    ));
}
