//! Runs real scripts with the interpreters of this computer.

use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use stackkey_core::{Script, ScriptLanguage};
use stackkey_script::{End, Output, RunError, ScriptRun, StopSignal, run};

/// The language that all computers with this system have.
const SYSTEM: ScriptLanguage = if cfg!(windows) {
    ScriptLanguage::PowerShell
} else {
    ScriptLanguage::Shell
};

fn script(language: ScriptLanguage, source: &str, timeout_seconds: u32) -> Script {
    Script {
        language,
        source: source.into(),
        timeout_seconds,
    }
}

#[expect(clippy::unwrap_used, reason = "only the tests call this function")]
fn start(language: ScriptLanguage, source: &str) -> ScriptRun {
    run(&script(language, source, 60), &StopSignal::default()).unwrap()
}

/// Selects the source for the system of this computer.
const fn source<'a>(powershell: &'a str, shell: &'a str) -> &'a str {
    if cfg!(windows) { powershell } else { shell }
}

fn wait_for(file: &Path) {
    let start = Instant::now();
    while !file.exists() {
        assert!(start.elapsed() < Duration::from_secs(30), "no file");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn output_keeps_all_characters_and_both_streams() {
    let result = start(
        SYSTEM,
        source(
            "Write-Output 'ığüşöç €'\r\n[Console]::Error.WriteLine('problem')",
            "echo 'ığüşöç €'\r\necho problem >&2\r\n",
        ),
    );
    assert_eq!(result.end, End::Exited(0), "{:?}", result.output);
    assert_eq!(result.output.stdout, "ığüşöç €\n");
    assert_eq!(result.output.stderr.trim(), "problem");
    assert!(!result.output.cut);
}

#[test]
fn the_exit_code_of_the_script_is_the_result() {
    assert_eq!(start(SYSTEM, "exit 3").end, End::Exited(3));
    let failed = start(SYSTEM, source("throw 'bad'", "set -e\nfalse\necho no"));
    assert_eq!(failed.end, End::Exited(1));
}

#[cfg(windows)]
#[test]
fn powershell_ignores_the_code_of_a_program_in_the_middle() {
    let result = start(SYSTEM, "cmd /c exit 1\r\nWrite-Output 'ok'");
    assert_eq!(result.end, End::Exited(0), "{:?}", result.output);
}

#[test]
fn quotation_marks_in_the_source_have_no_effect_on_the_command() {
    let result = start(SYSTEM, r#"echo "a 'b' & c; exit 9""#);
    assert_eq!(result.end, End::Exited(0));
    assert_eq!(result.output.stdout, "a 'b' & c; exit 9\n");
}

#[test]
fn a_long_output_does_not_block_the_script() {
    let result = start(
        SYSTEM,
        source(
            "[Console]::Out.Write('x' * 300000); Write-Output 'end'",
            "head -c 300000 /dev/zero | tr '\\0' x; echo end",
        ),
    );
    assert_eq!(result.end, End::Exited(0));
    assert!(result.output.cut);
    // On Windows, the line end becomes one byte shorter after the cut.
    assert!((Output::LIMIT - 1..=Output::LIMIT).contains(&result.output.stdout.len()));
    assert!(result.output.stdout.ends_with("xend\n"));
}

#[test]
fn a_time_limit_ends_the_script_and_keeps_its_output() {
    let source = source(
        "Write-Output 'before'; Start-Sleep 60",
        "echo before; sleep 60",
    );
    let begin = Instant::now();
    let result = run(&script(SYSTEM, source, 15), &StopSignal::default()).unwrap();
    assert_eq!(result.end, End::TimedOut);
    assert_eq!(result.output.stdout, "before\n");
    assert!(begin.elapsed() < Duration::from_secs(30));
}

/// The background process would write a file. If it is dead, there is no file.
#[test]
fn a_stop_also_ends_the_processes_of_the_script() {
    let directory = tempfile::tempdir().unwrap();
    let ready = directory.path().join("ready");
    let late = directory.path().join("late");
    let source = if cfg!(windows) {
        format!(
            "Start-Process powershell -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', \
             \"Set-Content ''{}'' 1; Start-Sleep 4; Set-Content ''{}'' 1\"\nStart-Sleep 60",
            ready.display(),
            late.display()
        )
        .replace("''", "'")
    } else {
        format!(
            "(touch '{}'; sleep 4; touch '{}') &\nsleep 60",
            ready.display(),
            late.display()
        )
    };
    let stop = StopSignal::default();
    let other = stop.clone();
    let signal = ready.clone();
    let stopper = thread::spawn(move || {
        wait_for(&signal);
        other.stop();
    });
    let result = run(&script(SYSTEM, &source, 60), &stop).unwrap();
    stopper.join().unwrap();
    assert_eq!(result.end, End::Stopped);
    thread::sleep(Duration::from_secs(5));
    assert!(!late.exists(), "the background process continues to run");
}

#[test]
fn a_background_program_does_not_hold_the_task() {
    let begin = Instant::now();
    let result = start(
        SYSTEM,
        source(
            "Start-Process powershell -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', 'Start-Sleep 40'\n'ok'",
            "sleep 40 &\necho ok",
        ),
    );
    assert_eq!(result.end, End::Exited(0));
    assert_eq!(result.output.stdout, "ok\n");
    assert!(begin.elapsed() < Duration::from_secs(30));
}

#[test]
fn python_uses_utf8_and_reports_its_errors() {
    let result = run(
        &script(
            ScriptLanguage::Python,
            "print('ığüşöç €')\nraise ValueError('bad')",
            60,
        ),
        &StopSignal::default(),
    );
    match result {
        // The computer of a developer possibly does not have Python.
        Err(RunError::NoInterpreter(_)) => {}
        result => {
            let result = result.unwrap();
            assert_eq!(result.end, End::Exited(1), "{:?}", result.output);
            assert_eq!(result.output.stdout, "ığüşöç €\n");
            assert!(result.output.stderr.contains("ValueError: bad"));
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn applescript_gives_its_result() {
    let result = start(ScriptLanguage::AppleScript, "return \"ığ\" & (1 + 2)");
    assert_eq!(result.end, End::Exited(0), "{:?}", result.output);
    assert_eq!(result.output.stdout, "ığ3\n");
}

#[test]
fn a_language_of_a_different_system_is_an_error() {
    let language = if cfg!(windows) {
        ScriptLanguage::Shell
    } else if cfg!(target_os = "macos") {
        return;
    } else {
        ScriptLanguage::AppleScript
    };
    let result = run(&script(language, "x", 1), &StopSignal::default());
    assert!(matches!(result, Err(RunError::NoInterpreter(l)) if l == language));
}
