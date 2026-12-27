use std::{
    env, io,
    os::unix::fs::PermissionsExt,
    process::{Command, Stdio},
    thread,
};

const GTK_LAUNCH: &str = "gtk-launch";

pub(crate) fn available() -> bool {
    let path = env::var_os("PATH").unwrap_or_else(|| "/bin:/usr/bin".into());
    env::split_paths(&path).any(|dir| {
        dir.join(GTK_LAUNCH)
            .metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
    })
}

fn command(desktop_id: &str) -> Command {
    let mut command = Command::new(GTK_LAUNCH);
    // Config validation requires a desktop ID, not options, a path, or a command line.
    command.arg(desktop_id).stdin(Stdio::null());
    command
}

pub(crate) fn launch(desktop_id: &str) {
    if let Err(error) = thread::Builder::new().name("gtk-launch".into()).spawn({
        let desktop_id = desktop_id.to_owned();
        move || {
            eprintln!("circle-launcher: launching {desktop_id}");
            // Inherit stderr so gtk-launch can report the actual desktop-entry error.
            // Wait off the UI thread to reap the helper, not the launched application.
            match command(&desktop_id).status() {
                Ok(status) if status.success() => {}
                Ok(status) => eprintln!("circle-launcher: gtk-launch failed for {desktop_id}: {status}"),
                Err(error) if error.kind() == io::ErrorKind::NotFound => eprintln!(
                    "circle-launcher: cannot launch {desktop_id}: gtk-launch not found on PATH (install gtk3 on Arch)"
                ),
                Err(error) => eprintln!("circle-launcher: cannot launch {desktop_id}: {error}"),
            }
        }
    }) {
        eprintln!("circle-launcher: could not start a launch worker for {desktop_id}: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_the_desktop_id_as_one_argument_without_a_shell() {
        let launch = command("code-oss.desktop");
        assert_eq!(launch.get_program(), "gtk-launch");
        assert_eq!(launch.get_args().collect::<Vec<_>>(), ["code-oss.desktop"]);
    }
}
