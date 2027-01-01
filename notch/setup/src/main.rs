//! Installs the notch on somebody else's PC. It says what it is going to do and waits for a yes.
//! Seelen UI is only downloaded if it is not there yet.
#![windows_subsystem = "windows"]

mod seelen;
mod settings;
mod steps;
mod window;

use window::{Choice, PLAIN, POINT, Part, ask, tell, work};

fn main() {
    let build = windows_registry::LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|key| key.get_string("CurrentBuildNumber"));
    if build.is_ok_and(|b| b.parse().unwrap_or(0) < 22_000) {
        tell("The notch needs Windows 11", "Nothing was changed.");
        return;
    }
    let seelen = seelen::find();
    let there = steps::installed();
    let choice = ask(
        headline(there),
        &plan(
            seelen.is_some(),
            steps::has_older(),
            steps::may_open_files().is_none(),
        ),
        there,
    );
    let done = match choice {
        Choice::Install => work("Installing the notch", steps::install),
        Choice::Remove => work("Removing the notch", steps::remove),
        Choice::Nothing => return,
    };
    match (done, choice) {
        (Ok(()), Choice::Install) => tell(
            "The notch is ready",
            "Move the pointer to the top of the screen. The gear in it opens its settings.\n\nTo remove it, open this program again.",
        ),
        (Ok(()), _) => tell(
            "The notch is gone",
            "Your Seelen UI settings are back as they were. Seelen UI itself stays, you can remove it in Windows' settings under Apps.",
        ),
        (Err(why), _) => tell("That did not fully work", &why),
    }
}

fn headline(there: bool) -> &'static str {
    if there {
        "Update or remove the notch"
    } else {
        "Install the notch"
    }
}

/// Everything that is going to change, before anything does.
fn plan(has_seelen: bool, has_older: bool, asks: bool) -> Vec<Part> {
    let mut all = Vec::new();
    if !has_seelen {
        all.push(format!(
            "Download Seelen UI {} from its official page (41 MB), check the file and install it. It is a free, open source desktop, its dock takes the place of the Windows taskbar, and it starts with Windows",
            seelen::VERSION
        ));
        all.push(
            "Ask for an administrator's permission once. Seelen UI has a service that needs it"
                .into(),
        );
    }
    if has_older {
        all.push("Delete the older copy of the notch, so only the new one is loaded".into());
    }
    all.extend([
        "Add the notch to the top of your screen and turn it on".into(),
        "Turn off Seelen UI's own top bar and its pop-ups for volume, brightness, music and messages. The notch has them".into(),
        "Run a small helper beside it for the volume keys, shortcuts, night light and message buttons".into(),
        "Turn off other programs' pop-ups in the corner while the notch runs. Windows' own warnings stay".into(),
    ]);
    if asks {
        all.push("Seelen UI then asks if the notch may open files. Please say yes, it starts its helper that way".into());
    }
    let seelen = if has_seelen {
        "You have Seelen UI already. It restarts once, and its settings are saved first."
    } else {
        "Seelen UI sends anonymous usage numbers to its makers."
    };
    let mut parts = vec![(PLAIN, "This is what happens:".into())];
    parts.extend(all.into_iter().map(|what| (POINT, what)));
    parts.push((PLAIN, format!("{seelen} The notch itself sends nothing.")));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seelen_is_only_announced_to_who_does_not_have_it() {
        let loads = |has| {
            plan(has, false, true)
                .iter()
                .any(|(_, what)| what.contains("Download"))
        };
        assert!(loads(false) && !loads(true));
    }

    /// Only to look at: `cargo test -- --ignored the_window`.
    #[test]
    #[ignore]
    fn the_window_without_seelen() {
        ask(headline(false), &plan(false, false, true), false);
    }
}
