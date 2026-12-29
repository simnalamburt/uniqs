//! uniq(1) alternative with streaming support

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, IsTerminal, Result, Write, stdin, stdout};
use std::sync::{Arc, Mutex};

use clap::{CommandFactory, Parser, Subcommand, builder::ValueHint};
use clap_complete::{Shell, generate};
use indexmap::IndexMap;
use same_file::Handle;

/// uniq(1) alternative with streaming support
///
/// The uniqs utility reads the specified INPUT, and writes only the unique lines that appear in it
/// to OUTPUT. It ignores lines that have already appeared before. If INPUT is a single dash ('-')
/// or absent, standard input is read. If OUTPUT is absent, the standard output is used for output.
#[derive(Parser)]
#[command(version, author, args_conflicts_with_subcommands = true)]
struct Args {
    /// Prefix lines by the number of occurrences
    #[arg(short, long)]
    count: bool,

    /// Path of the input file (default: stdin)
    #[arg(value_hint = ValueHint::FilePath, allow_hyphen_values = true)]
    input: Option<String>,
    /// Path of the output file (default: stdout)
    #[arg(value_hint = ValueHint::FilePath)]
    output: Option<String>,

    /// Subcommands
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate shell completion script for specified shell
    #[command(arg_required_else_help = true)]
    Completion {
        #[arg(value_enum)]
        shell: Shell,
    },
}

fn main() -> Result<()> {
    match run() {
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

fn run() -> Result<()> {
    let args = Args::parse();

    // Handle shell completion
    if let Some(Commands::Completion { shell }) = args.command {
        let mut cmd = Args::command();
        let bin_name = env!("CARGO_PKG_NAME");
        // clap_complete panics on write errors. Handle the actual I/O here.
        let mut script = Vec::new();
        generate(shell, &mut cmd, bin_name, &mut script);
        return stdout().write_all(&script);
    }

    let input_file = args
        .input
        .filter(|path| path != "-")
        .map(File::open)
        .transpose()?;

    let output_file = match args.output {
        Some(path) => {
            let file = File::options()
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?;
            if file.metadata()?.is_file() {
                // Compare open handles before truncating, including aliases and redirected stdin.
                let input = match &input_file {
                    Some(file) => Handle::from_file(file.try_clone()?)?,
                    None => Handle::stdin()?,
                };
                if input == Handle::from_file(file.try_clone()?)? {
                    return Err(std::io::Error::other("input and output are the same file"));
                }
                file.set_len(0)?;
            }
            Some(file)
        }
        None => None,
    };

    let mut input: Box<dyn BufRead> = match input_file {
        Some(file) => Box::new(BufReader::new(file)),
        None => Box::new(stdin().lock()),
    };

    let mut output: Box<dyn Write> = match output_file {
        Some(file) if args.count && file.is_terminal() => {
            return count_interactive(&mut input, file);
        }
        Some(file) => Box::new(file),
        None if args.count && stdout().is_terminal() => {
            return count_interactive(&mut input, stdout());
        }
        None => Box::new(stdout().lock()),
    };
    if args.count {
        count(&mut input, &mut output)
    } else {
        program(&mut input, &mut output)
    }
}

fn program(input: &mut dyn BufRead, output: &mut dyn Write) -> Result<()> {
    let mut set = HashMap::new();

    for line in input.lines() {
        use std::collections::hash_map::Entry;
        match set.entry(line?) {
            Entry::Occupied(_) => continue,
            Entry::Vacant(e) => {
                output.write_all(e.key().as_bytes())?;
                output.write_all(b"\n")?;
                e.insert(());
            }
        }
    }

    Ok(())
}

fn restore(output: &mut impl Write) -> Result<()> {
    use crossterm::terminal::{EnableLineWrap, LeaveAlternateScreen};
    crossterm::execute!(output, EnableLineWrap, LeaveAlternateScreen)
}

fn count_interactive(input: &mut dyn BufRead, output: impl Write + Send + 'static) -> Result<()> {
    let output = Arc::new(Mutex::new(output));
    // Keep the terminal unlocked while waiting for the next input line.
    let terminal = Arc::downgrade(&output);
    let interrupt = move || {
        if let Some(output) = terminal.upgrade() {
            let _ = restore(&mut *output.lock().unwrap());
        }
        std::process::exit(130);
    };
    #[cfg(unix)]
    {
        use signal_hook::{consts::SIGINT, iterator::Signals};
        let mut signals = Signals::new([SIGINT])?;
        std::thread::Builder::new().spawn(move || {
            if signals.forever().next().is_some() {
                interrupt();
            }
        })?;
    }
    #[cfg(windows)]
    ctrlc::set_handler(interrupt).map_err(std::io::Error::other)?;

    let result = render_counts(input, &output);
    let mut output = output.lock().unwrap();
    let restored = restore(&mut *output);
    let map = result?;
    restored?;
    for (line, count) in map {
        writeln!(output, "{count:>7} {line}")?;
    }
    Ok(())
}

fn render_counts(
    input: &mut dyn BufRead,
    terminal: &Mutex<impl Write>,
) -> Result<IndexMap<String, u64>> {
    use std::time::{Duration, Instant};

    use crossterm::{
        QueueableCommand,
        cursor::MoveTo,
        terminal::{Clear, ClearType, DisableLineWrap, EnterAlternateScreen, size},
    };

    {
        let mut output = terminal.lock().unwrap();
        crossterm::execute!(output, EnterAlternateScreen, DisableLineWrap)?;
    }

    // line -> count of occurrences
    let mut map = IndexMap::new();

    let mut last_rendered_time = Instant::now();
    let mut last_dimensions = None;
    let mut rendered = Vec::new();
    let inverse_fps = Duration::from_millis(33); // 30 FPS

    for line in input.lines() {
        use indexmap::map::Entry;
        match map.entry(line?) {
            Entry::Vacant(e) => {
                e.insert(1);
            }
            Entry::Occupied(mut e) => {
                let slot = e.get_mut();
                let count = *slot + 1;
                *slot = count;
            }
        }

        let now = Instant::now();
        if now - last_rendered_time > inverse_fps {
            let mut output = terminal.lock().unwrap();
            let dimensions = size()?;
            if last_dimensions != Some(dimensions) {
                output.queue(Clear(ClearType::All))?;
                rendered.clear();
                last_dimensions = Some(dimensions);
            }
            let visible = map.len().min(usize::from(dimensions.1));
            rendered.resize(visible, 0);
            for (row, (key, count)) in map.iter().take(visible).enumerate() {
                if rendered[row] == *count {
                    continue;
                }
                output.queue(MoveTo(0, row as u16))?;
                write!(output, "{count:>7}")?;
                if rendered[row] == 0 || *count >= 10_000_000 {
                    write!(output, " {key}")?;
                }
                rendered[row] = *count;
            }

            last_rendered_time = now;
            output.flush()?;
        }
    }

    Ok(map)
}

fn count(input: &mut dyn BufRead, output: &mut dyn Write) -> Result<()> {
    // line -> count of occurrences
    let mut map = IndexMap::new();

    for line in input.lines() {
        use indexmap::map::Entry;
        match map.entry(line?) {
            Entry::Occupied(mut e) => {
                *e.get_mut() += 1u64;
            }
            Entry::Vacant(e) => {
                e.insert(1u64);
            }
        }
    }

    for (line, count) in map {
        writeln!(output, "{count:>7} {line}")?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{count, program};

    fn t(mut input: &[u8], expected: &str) {
        let mut actual = Vec::new();
        program(&mut input, &mut actual).unwrap();
        assert_eq!(String::from_utf8(actual).unwrap(), expected);
    }

    #[test]
    fn test_abc() {
        t(
            b"\
aaa
aaa
aaa
bbb
bbb
bbb
ccc
ccc
ccc
",
            "\
aaa
bbb
ccc
",
        )
    }

    #[test]
    fn test_abcabc() {
        t(
            b"\
a
b
c
a
b
c
a
b
c
",
            "\
a
b
c
",
        )
    }

    fn c(mut input: &[u8], expected: &str) {
        let mut actual = Vec::new();
        count(&mut input, &mut actual).unwrap();
        assert_eq!(String::from_utf8(actual).unwrap(), expected);
    }

    #[test]
    fn test_count() {
        c(
            b"\
a
a
a
b
b
c
c
a
a
b
b
c
",
            r#"      5 a
      4 b
      3 c
"#,
        )
    }
}
