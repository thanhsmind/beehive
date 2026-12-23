// installer_contracts — the two installers' cross-platform invariants.
//
// WHY THIS FILE EXISTS. `scripts/install.sh` and `scripts/install.ps1` are the
// only two entry points a new host has, and after the R6 cutover NOTHING
// checked them: their suite (`packages/bee/scripts/test_onboard_bee.mjs` and
// friends) was deleted with the Node tree as unrunnable. Two invariants those
// tests had held then went quiet, and both had already drifted by the time
// anyone looked:
//
//   * install.ps1 says of itself "Keep this file pure ASCII: the onboard test
//     enforces it" — and the cutover commit put an em dash in a comment. On
//     Windows PowerShell 5.1 a non-ASCII byte in a BOM-less .ps1 is a
//     parse-time bomb (docs/knowledge/patterns/20260714-non-ascii-in-a-ps1-...).
//   * The Node preflight, in BOTH directions. It was once removed while the
//     installers still needed Node (the failure then lands as `node: command
//     not found` after a clone and a multi-minute cargo build); it would now
//     be equally wrong to KEEP one, because neither installer runs node any
//     more — `bee dev plugin-distribution` and `bee dev install-support`
//     replaced every call. A preflight for a tool the script never invokes
//     refuses installs for no reason. The test below asserts the biconditional
//     rather than either half.
//
// These are cheap invariants with expensive failure modes, which is exactly
// what a guard is for.

use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn read(rel: &str) -> String {
    let path = repo_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Windows PowerShell 5.1 decodes a BOM-less script as the ANSI codepage, so a
/// single multi-byte character anywhere — comments included — can break parsing
/// on the exact platform this file exists to serve.
#[test]
fn install_ps1_is_pure_ascii() {
    let text = read("scripts/install.ps1");
    let offenders: Vec<(usize, char)> = text
        .lines()
        .enumerate()
        .flat_map(|(i, line)| {
            line.chars().filter(|c| !c.is_ascii()).map(move |c| (i + 1, c)).collect::<Vec<_>>()
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "install.ps1 must stay pure ASCII (PowerShell 5.1 parses BOM-less files as ANSI); found {:?}",
        offenders
    );
}

/// Every tool an installer RUNS, it must preflight — and every tool it no
/// longer runs, it must stop preflighting. Both directions matter: a missing
/// preflight surfaces as `node: command not found` after a clone and a full
/// cargo build, and a stale one refuses an install over a tool the script never
/// invokes.
///
/// The probe reads code, not prose. An earlier version of this test matched the
/// whole file and was satisfied by the phrase "`node -e`" inside a comment
/// explaining that the `node -e` steps were gone — a guard green on the very
/// sentence describing its own subject's removal.
#[test]
fn both_installers_preflight_every_tool_they_require() {
    for (rel, cargo_probe, node_probe) in [
        ("scripts/install.sh", "command -v cargo", "command -v node"),
        ("scripts/install.ps1", "Get-Command cargo", "Get-Command node"),
    ] {
        let text = read(rel);
        assert!(text.contains(cargo_probe), "{rel} builds with cargo but never preflights it");
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        let uses_node = code.contains("node -e") || code.contains("| node") || code.contains("node $");
        assert_eq!(
            uses_node,
            code.contains(node_probe),
            "{rel} must preflight node exactly when it still RUNS node. Runs node={uses_node}. \
             When the last `node -e` step is ported, drop the preflight in the same commit."
        );
    }
}

/// The helper is ported and its file is gone. This used to assert the opposite
/// — that the `.mjs` still existed — which is exactly the shape of guard that
/// has to flip when the work it was waiting for lands. It now pins the other
/// direction: no installer may reach for the deleted script, and both must
/// drive the verb that replaced it.
#[test]
fn the_distribution_helper_is_the_verb_not_the_deleted_script() {
    let helper = repo_root().join("packages/bee/scripts/plugin_distribution.mjs");
    assert!(
        !helper.exists(),
        "plugin_distribution.mjs is back — it was ported to `bee dev plugin-distribution`; two \
         implementations of the distribution transaction is the one outcome worth failing over"
    );
    for rel in ["scripts/install.sh", "scripts/install.ps1"] {
        let text = read(rel);
        assert!(
            !text.contains("plugin_distribution.mjs\""),
            "{rel} still invokes the deleted helper"
        );
        assert!(
            text.contains("dev plugin-distribution"),
            "{rel} must drive the distribution preflight through the native verb"
        );
    }
}

/// The cutover deleted `onboard_bee.mjs`; both installers now drive
/// `bee onboard` through the native binary. Help text that still names it sends
/// a USER to a file that has not existed since 2026-08-02.
///
/// Comments are deliberately out of scope. The repository's convention is that
/// a retired name written in prose reads as history — `install.sh` carries a
/// load-bearing example ("this probe keyed on ... which is deleted"), and a
/// check that forced its removal would delete the record of why the probe
/// changed. What a user sees is the bar; what a maintainer reads is not.
#[test]
fn no_installer_help_text_names_the_deleted_node_onboarder() {
    for rel in ["scripts/install.sh", "scripts/install.ps1"] {
        let text = read(rel);
        let hits: Vec<usize> = text
            .lines()
            .enumerate()
            .filter(|(_, l)| {
                let t = l.trim_start();
                !t.starts_with('#') && l.contains("onboard_bee.mjs")
            })
            .map(|(i, _)| i + 1)
            .collect();
        assert!(
            hits.is_empty(),
            "{rel} shows the deleted onboard_bee.mjs to a user at line(s) {hits:?}"
        );
    }
}

/// Cloning a TAG lands on a detached HEAD, and git then prints ~15 lines of
/// advice about branches and `git switch` — to stderr, where `--quiet` does not
/// reach it. In an installer that wall is the loudest output of an otherwise
/// successful run, about a throwaway checkout the user will never touch, and it
/// reads as a failure. A user hit exactly that on 2.1.1 and asked what broke.
#[test]
fn neither_installer_lets_git_lecture_the_user_about_detached_head() {
    for rel in ["scripts/install.sh", "scripts/install.ps1"] {
        let text = read(rel);
        for (i, line) in text.lines().enumerate() {
            let t = line.trim_start();
            // `--branch` is what makes it a clone-at-a-ref, and it is what
            // lands the checkout detached. Keying on the substring "clone"
            // instead matched `sparse-checkout`, which takes no ref at all.
            if t.starts_with('#') || !t.contains("git ") || !t.contains("--branch") {
                continue;
            }
            assert!(
                line.contains("advice.detachedHead=false"),
                "{rel}:{} clones without silencing git's detached-HEAD advice:
  {}",
                i + 1,
                t
            );
        }
    }
}

/// The fetch line must name the ref it ACTUALLY clones. It printed `$REF` —
/// which defaults to `main` — while cloning `${PREBUILT_TAG:-$REF}`, so a user
/// who downloaded a release binary was told they were fetching main and was
/// given the pinned tag. A log that names the wrong input is worse than no log:
/// it is the line someone reaches for when the two disagree.
#[test]
fn the_fetch_line_names_the_ref_that_is_cloned() {
    let text = read("scripts/install.sh");
    let clone_line = text
        .lines()
        .find(|l| !l.trim_start().starts_with('#') && l.contains("clone") && l.contains("--branch"))
        .expect("install.sh must clone somewhere");
    let logged = text
        .lines()
        .find(|l| !l.trim_start().starts_with('#') && l.contains("log \"fetch"))
        .expect("install.sh must log its fetch");
    // Whatever variable the clone pins to, the log must print the same one.
    let var = clone_line
        .split("--branch")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .map(|v| v.trim_matches('"').to_string())
        .expect("the clone names a ref");
    assert!(
        logged.contains(&var),
        "the fetch log prints a different ref from the one cloned.
  clones: {var}
  logs:   {}",
        logged.trim()
    );
}

/// cargo emits `bee` on unix and `bee.exe` on windows. An installer that knows
/// only one of the two works on only one of the two platforms.
#[test]
fn both_installers_handle_both_binary_names() {
    for rel in ["scripts/install.sh", "scripts/install.ps1"] {
        let text = read(rel);
        assert!(text.contains("bee.exe"), "{rel} never mentions bee.exe — Windows build unhandled");
        let unix_form = text.contains("release/bee\"")
            || text.contains("release/bee'")
            || text.contains("release/bee ")
            || text.contains("release\\bee'")
            || text.contains("target/release/bee[");
        assert!(unix_form, "{rel} never falls back to the extension-less unix binary name");
    }
}

/// No shipped script carries a raw control byte.
///
/// THE DEFECT THIS EXISTS TO CATCH. `install.sh` resolved the newest release
/// with
///
///     sed -n 's|.*/releases/tag/\(v[0-9][^"]*\)".*|\1|p'
///
/// except that the two characters `\1` had been written to disk as the single
/// byte 0x01 — some tool in the authoring chain ate the backslash and left
/// SOH. sed then substituted the captured tag with a control character, and
/// one mangled byte took out BOTH install paths:
///
///   * `$RELEASES/download/<SOH>/bee-…` is not a URL — curl exits 3
///     ("Malformed input to a URL function"), so no published binary is ever
///     downloaded on any platform;
///   * `git clone --branch "${PREBUILT_TAG:-$REF}"` — SOH is NOT empty, so
///     the `:-` default never fires and git is asked for a branch named
///     "\x01". On Linux the clone dies there and the installer exits 1 having
///     installed nothing at all.
///
/// It is invisible in every ordinary view: a terminal prints SOH as nothing,
/// a diff shows the line as unchanged-looking, and `grep '||p'` does not match
/// because the replacement is not empty. Only `cat -A` or a byte dump shows
/// it. That is why this is a byte-level law and not a review checklist item.
#[test]
fn no_installer_carries_a_raw_control_byte() {
    let mut offenders: Vec<String> = Vec::new();
    let mut scanned = 0usize;
    for rel in ["scripts/install.sh", "scripts/install.ps1"] {
        let bytes = std::fs::read(repo_root().join(rel))
            .unwrap_or_else(|e| panic!("reading {rel}: {e}"));
        scanned += 1;
        for (i, b) in bytes.iter().enumerate() {
            // Tab, LF and CR are the only control bytes a shell script has any
            // business containing.
            if *b < 0x20 && !matches!(*b, b'\t' | b'\n' | b'\r') {
                let line = bytes[..i].iter().filter(|c| **c == b'\n').count() + 1;
                offenders.push(format!("{rel}:{line}: byte 0x{b:02x}"));
            }
        }
    }
    assert_eq!(scanned, 2, "the scan lost an installer — it can no longer go red");
    assert!(
        offenders.is_empty(),
        "a shipped installer contains a raw control byte. Almost certainly an escape sequence \
         that lost its backslash on the way to disk — check any sed/regex replacement nearby:\n  {}",
        offenders.join("\n  ")
    );
}

/// The capture is actually emitted. A `sed` substitution that captures a group
/// and then throws it away is the shape the bug above took, and it survives a
/// control-byte scan the moment the mangled byte happens to be printable.
#[test]
fn every_capturing_sed_substitution_in_install_sh_emits_its_capture() {
    let text = read("scripts/install.sh");
    let mut checked = 0usize;
    let mut offenders: Vec<String> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let Some(start) = line.find("sed -n 's|") else { continue };
        let body = &line[start + "sed -n 's|".len()..];
        let Some(end) = body.find("|p'") else { continue };
        let expr = &body[..end];
        // pattern|replacement — split on the LAST unescaped bar.
        let Some(bar) = expr.rfind('|') else { continue };
        let (pattern, replacement) = (&expr[..bar], &expr[bar + 1..]);
        if !pattern.contains(r"\(") {
            continue; // no capture group, nothing to emit
        }
        checked += 1;
        if !replacement.contains(r"\1") {
            offenders.push(format!(
                "scripts/install.sh:{}: captures a group but the replacement is {replacement:?}",
                n + 1
            ));
        }
    }
    assert!(checked > 0, "no capturing sed substitution found — the scan went vacuous");
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

/// The vendored binary lands under the name everything else names.
///
/// THE DEFECT THIS EXISTS TO CATCH. Both installers copied the binary with
/// `basename` / `Split-Path -Leaf`. That yields `bee` only when the binary was
/// BUILT locally. On the published-binary path — the default, and the whole
/// point of shipping release assets — the source file is called
/// `bee-x86_64-unknown-linux-gnu`, so the host ended up with
/// `.bee/bin/bee-x86_64-unknown-linux-gnu` while every hook command, the
/// AGENTS.md block and every skill say `.bee/bin/bee`. Nothing errored: the
/// installer verified through that same wrong path and printed
/// "bee installed." The hooks were simply never going to fire.
#[test]
fn both_installers_vendor_the_binary_under_its_canonical_name() {
    // CODE ONLY. A law a comment can turn red is a law people satisfy by
    // rewording comments — and the comment right above the fix in install.sh
    // quotes the very expression this forbids, in order to explain it.
    let code = |rel: &str| -> String {
        read(rel)
            .lines()
            .map(str::trim_start)
            .filter(|l| !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join("
")
    };
    let sh = code("scripts/install.sh");
    let ps1 = code("scripts/install.ps1");

    // What the wiring actually invokes — read from the shipped manifest, so
    // this law cannot drift away from the path onboarding writes.
    let manifest = read("packages/bee/hooks/claude-hooks.json");
    assert!(
        manifest.contains(".bee/bin/bee"),
        "the shipped hook manifest no longer names .bee/bin/bee — re-point this law"
    );

    assert!(
        !sh.contains(r#"basename "$BEE_BIN""#),
        "install.sh vendors under the source file name again — a downloaded asset          is not called bee"
    );
    assert!(
        sh.contains("HOST_BEE_NAME"),
        "install.sh must pick a canonical vendored name"
    );
    assert!(
        !ps1.contains("Split-Path $beeBin -Leaf)) -Force"),
        "install.ps1 vendors under the source file name again"
    );
    assert!(
        ps1.contains("hostBeeName"),
        "install.ps1 must pick a canonical vendored name"
    );
}

/// Onboarding is invoked from the source checkout, and the binary is in place
/// before the apply — in BOTH installers.
///
/// THE DEFECT THIS EXISTS TO CATCH, twice. `bee onboard` vendors FROM a bee
/// checkout and locates one by walking up from the binary and from the cwd. On
/// the published path those are a temp dir and the target repo, so onboarding
/// refused every run and the install died. Separately, hook wiring is
/// FEATURE-DETECTED against `.bee/bin/bee[.exe]`: vendoring the binary after
/// the apply left the first apply wiring for a file that was not there, so a
/// fresh install never converged in one pass while a second run did.
///
/// install.sh was fixed first and install.ps1 shipped one release still
/// carrying both — which is the argument for a law that reads both files
/// rather than the one that happened to be under the debugger.
#[test]
fn both_installers_onboard_from_the_source_and_vendor_before_applying() {
    // install.sh — a subshell `cd "$BEE_SRC"` around each onboard call.
    let sh = read("scripts/install.sh");
    let sh_calls: Vec<&str> =
        sh.lines().filter(|l| l.contains("onboard --repo-root")).collect();
    assert!(sh_calls.len() >= 3, "install.sh onboard call sites vanished: {sh_calls:?}");
    for line in &sh_calls {
        assert!(
            line.contains(r#"cd "$BEE_SRC""#),
            "install.sh calls onboard without cd-ing to the source checkout: {line}"
        );
    }

    // install.ps1 — Push-Location $beeSrc around each one.
    let ps1 = read("scripts/install.ps1");
    let ps_lines: Vec<(usize, &str)> = ps1.lines().enumerate().collect();
    let ps_calls: Vec<usize> = ps_lines
        .iter()
        .filter(|(_, l)| l.contains("onboard --repo-root"))
        .map(|(i, _)| *i)
        .collect();
    assert!(ps_calls.len() >= 2, "install.ps1 onboard call sites vanished");
    for i in &ps_calls {
        let window = ps_lines[i.saturating_sub(3)..=*i]
            .iter()
            .map(|(_, l)| *l)
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            window.contains("Push-Location $beeSrc"),
            "install.ps1 calls onboard without Push-Location to the source: {}",
            ps_lines[*i].1
        );
    }

    // Ordering: the vendored copy precedes the apply, in both.
    // Anchor on the INVOCATIONS, not on any mention: `--apply` also appears in
    // the help text near the top of the file, and matching that would compare
    // prose against code and call the ordering wrong.
    let sh_copy = sh.find(r#"cp "$BEE_BIN""#)
        .expect("install.sh no longer copies the binary into the target");
    let sh_apply = sh
        .find(r#"onboard --repo-root "$TARGET_DIR" --apply"#)
        .expect("install.sh no longer applies onboarding");
    assert!(sh_copy < sh_apply, "install.sh vendors the binary AFTER the apply again");

    let ps_copy = ps1.find("Copy-Item $beeBin").expect("install.ps1 no longer copies a binary");
    let ps_apply = ps1.find("--apply @onboardFlags").expect("install.ps1 no longer applies");
    assert!(ps_copy < ps_apply, "install.ps1 vendors the binary AFTER the apply again");
}

/// Since rustc 1.95 an rlib holds only a metadata STUB; the full metadata lives
/// in a sibling .rmeta. Cargo's build pipelining hands a dependent that .rmeta
/// before the .rlib is finished, and when the two race the build dies with
/// "only metadata stub found for `rlib` dependency <crate>" trailed by a
/// cascade — cannot resolve a prelude import, cannot find attribute `derive`,
/// cannot find macro `write` — that reads as a corrupt toolchain and is not one
/// (rust-lang/cargo#16790). A user who hits it has no way to know that, and the
/// installer's own advice was "Fix the build", which is not advice. The
/// fallback build is a single cold compile that gains almost nothing from
/// pipelining, so it must not gamble on the race.
#[test]
fn both_installers_build_with_pipelining_disabled() {
    let sh = read("scripts/install.sh");
    let ps1 = read("scripts/install.ps1");

    // The contract is that the fallback build's OWN line carries the setting —
    // never that the assignment sits flush against `cargo`. Other env pins live
    // on that line too (`CARGO_TARGET_DIR`, added by ba1fe413), and an assertion
    // that pinned adjacency called a correct line wrong the moment one landed.
    // `--manifest-path` is what separates the INVOCATION from the log line
    // above it, which also spells "cargo build --release" as prose.
    let sh_build = sh
        .lines()
        .find(|l| l.contains("cargo build --release --manifest-path"))
        .expect("install.sh no longer runs a fallback cargo build");
    assert!(
        sh_build.contains("CARGO_BUILD_PIPELINING=false"),
        "install.sh runs the fallback cargo build with pipelining ON again"
    );
    assert!(
        ps1.contains("$env:CARGO_BUILD_PIPELINING = 'false'"),
        "install.ps1 runs the fallback cargo build with pipelining ON again"
    );

    // Set BEFORE the build, not after it — an assignment that trails the
    // invocation is a comment with syntax.
    let set = ps1
        .find("$env:CARGO_BUILD_PIPELINING = 'false'")
        .expect("checked above");
    let build = ps1
        .find("cargo build --release --manifest-path $cargoToml")
        .expect("install.ps1 no longer builds from source");
    assert!(set < build, "install.ps1 sets CARGO_BUILD_PIPELINING after the build it guards");
}

/// Windows PowerShell 5.1 takes its TLS floor from .NET's ServicePointManager,
/// which on plenty of hosts still resolves to Ssl3|Tls10 — and github.com has
/// refused everything below TLS 1.2 since 2018. Without this line
/// Invoke-WebRequest throws, the catch swallows it, and a Windows user with a
/// published bee-x86_64-pc-windows-msvc.exe waiting for them compiles the whole
/// crate graph instead. That is the failure this whole download path exists to
/// remove, reintroduced by omission.
#[test]
fn install_ps1_raises_the_tls_floor_before_it_downloads() {
    let ps1 = read("scripts/install.ps1");

    let floor = ps1
        .find("[Net.SecurityProtocolType]::Tls12")
        .expect("install.ps1 no longer raises the TLS floor; PS 5.1 hosts will fall back to a source build");
    // Anchor on the INVOCATION, not on any mention: the comment explaining this
    // very workaround names Invoke-WebRequest, and matching that would compare
    // prose against code and call the ordering wrong.
    let first_fetch = ps1
        .find("Invoke-WebRequest -UseBasicParsing")
        .expect("install.ps1 no longer downloads a published binary");
    assert!(floor < first_fetch, "install.ps1 raises the TLS floor AFTER its first download");

    // Widened, never narrowed, and only on 5.1: PowerShell 7 starts at
    // SystemDefault, where a bare assignment would FORBID the TLS 1.3 it would
    // otherwise negotiate.
    assert!(
        ps1.contains("-bor [Net.SecurityProtocolType]::Tls12"),
        "install.ps1 assigns the TLS floor instead of OR-ing it in — that narrows PS 7"
    );
    assert!(
        ps1.contains("$PSVersionTable.PSVersion.Major -lt 6"),
        "install.ps1 applies the 5.1 TLS workaround unconditionally"
    );
}

/// Every published-binary failure here is non-fatal by design: it logs and lets
/// the source build take over. That is right, and it was silent — the catch
/// discarded the exception, so a TLS failure, a proxy, a rate limit and a
/// genuinely absent release all printed the same reasonless line before minutes
/// of compiling. The one datum that tells a user what to fix must survive.
///
/// It survived on ONE installer. This test asserted the Windows half and said
/// nothing about the POSIX half, so `install.sh` kept printing the reasonless
/// line for a year of releases and a user who watched it compile could not say
/// why afterwards. A contract pinned on one of two parallel implementations is
/// the gap, not the guard — assert both.
#[test]
fn both_installers_name_why_the_published_binary_was_skipped() {
    let ps1 = read("scripts/install.ps1");

    assert!(
        ps1.contains("$prebuiltErr = $_.Exception.Message"),
        "install.ps1 discards the reason the release could not be resolved"
    );
    assert!(
        ps1.contains("could not resolve a published release$why"),
        "install.ps1 no longer reports WHY it could not resolve a release"
    );
    assert!(
        ps1.contains(r#"no downloadable asset at $prebuiltTag ($($_.Exception.Message))"#),
        "install.ps1 discards the reason the asset download failed"
    );

    let sh = read("scripts/install.sh");

    assert!(
        sh.contains("FETCH_ERR="),
        "install.sh's fetch() discards the transport's stderr, so neither \
         fallback line can name a reason"
    );
    assert!(
        sh.contains("could not resolve a published release$FETCH_WHY"),
        "install.sh no longer reports WHY it could not resolve a release"
    );
    assert!(
        sh.contains("no downloadable asset at $PREBUILT_TAG$FETCH_WHY"),
        "install.sh discards the reason the asset download failed"
    );
    // curl's diagnostics are multi-line. Pasted raw, they strand the closing
    // paren and the "building from source" verdict on a line of their own.
    assert!(
        sh.contains(r#"tr '\n\r\t' '   '"#),
        "install.sh pastes a multi-line transport error straight into a log \
         line, splitting the verdict away from its reason"
    );
}

/// A single blipped connection cost a multi-minute cargo build, because the
/// fallback is a full source compile and the download that guards it got one
/// attempt with no deadline. Three retries cost seconds; the build they avoid
/// costs minutes. `install.ps1` is deliberately absent here — Windows
/// PowerShell 5.1 has no `-MaximumRetryCount` and the script still supports it
/// (it raises that host's TLS floor by hand), so retry parity there is a
/// separate question with a separate risk.
#[test]
fn install_sh_retries_a_blipped_download_before_falling_back_to_a_build() {
    let sh = read("scripts/install.sh");

    assert!(
        sh.contains("--retry 3") && sh.contains("--connect-timeout"),
        "install.sh's curl branch gives a blipped download one attempt and no \
         deadline before paying for a source build"
    );
    assert!(
        sh.contains("--tries=3") && sh.contains("--timeout="),
        "install.sh's wget branch gives a blipped download one attempt and no \
         deadline before paying for a source build"
    );
}

#[cfg(unix)]
fn prepare_install_sh_sandbox(sandbox: &std::path::Path) -> Vec<String> {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let repo = repo_root();
    let src = sandbox.join("src");
    for (dir, real, own) in [
        (src.clone(), repo.clone(), &["packages", "skills"][..]),
        (src.join("packages"), repo.join("packages"), &["bee-rs"][..]),
    ] {
        std::fs::create_dir_all(&dir).unwrap();
        for entry in std::fs::read_dir(&real).unwrap() {
            let name = entry.unwrap().file_name();
            if !own.iter().any(|o| name == *o) && name != ".git" {
                symlink(real.join(&name), dir.join(&name)).unwrap();
            }
        }
    }
    let copied = std::process::Command::new("cp").arg("-R").arg(repo.join("skills")).arg(&src).status().unwrap();
    assert!(copied.success(), "could not copy the skills tree into the sandbox source");
    let release = src.join("packages/bee-rs/target/release");
    std::fs::create_dir_all(&release).unwrap();
    std::fs::write(src.join("packages/bee-rs/Cargo.toml"), "").unwrap();
    symlink(env!("CARGO_BIN_EXE_bee"), release.join("bee")).unwrap();
    let bin = sandbox.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("cargo"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(bin.join("cargo"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let state = sandbox.join("plugins.json");
    std::fs::write(&state, r#"{"claude":[],"codex":[]}"#).unwrap();
    std::fs::create_dir_all(sandbox.join("home")).unwrap();
    vec![
        repo.join("scripts/install.sh").display().to_string(),
        "--source".into(),
        src.display().to_string(),
        "--directory".into(),
        sandbox.join("host").display().to_string(),
        "--plugin-state-file".into(),
        state.display().to_string(),
        "--no-git-init".into(),
    ]
}

#[cfg(unix)]
fn run_install_sh_args(sandbox: &std::path::Path, args: &[String]) -> (bool, String) {
    let out = std::process::Command::new("bash")
        .args(args)
        .env_clear()
        .env("HOME", sandbox.join("home"))
        .env("PATH", format!("{}:{}", sandbox.join("bin").display(), std::env::var("PATH").unwrap_or_default()))
        .output()
        .unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

#[cfg(unix)]
fn run_install_sh(sandbox: &std::path::Path, extra: &[&str]) -> (bool, String) {
    let mut args = prepare_install_sh_sandbox(sandbox);
    args.push("--yes".into());
    args.extend(extra.iter().map(|a| a.to_string()));
    run_install_sh_args(sandbox, &args)
}

#[cfg(unix)]
#[test]
fn install_sh_replaces_a_linked_binary_and_leaves_the_file_behind_the_link_alone() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let sandbox = tempfile::tempdir().unwrap();
    let bin = sandbox.path().join("host/.bee/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let outside = sandbox.path().join("outside-bee");
    std::fs::write(&outside, "bytes of another checkout\n").unwrap();
    symlink(&outside, bin.join("bee")).unwrap();
    let (ok, output) = run_install_sh(sandbox.path(), &[]);
    assert!(ok, "install.sh failed over a linked binary:\n{output}");
    assert!(
        std::fs::read(&outside).unwrap() == b"bytes of another checkout\n",
        "install.sh wrote through the link and changed the file outside the target"
    );
    let meta = std::fs::symlink_metadata(bin.join("bee")).unwrap();
    assert!(meta.file_type().is_file(), ".bee/bin/bee is not a regular file");
    assert!(meta.permissions().mode() & 0o111 != 0, ".bee/bin/bee is not executable");
    assert!(
        std::fs::read(bin.join("bee")).unwrap() == std::fs::read(env!("CARGO_BIN_EXE_bee")).unwrap(),
        ".bee/bin/bee does not hold the bytes of the built bee"
    );
}

#[cfg(unix)]
#[test]
fn install_sh_breaks_a_hard_link_to_an_outside_file_and_leaves_no_new_file_behind() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let sandbox = tempfile::tempdir().unwrap();
    let bin = sandbox.path().join("host/.bee/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let outside = sandbox.path().join("outside-bee");
    std::fs::write(&outside, "bytes of another checkout\n").unwrap();
    std::fs::hard_link(&outside, bin.join("bee")).unwrap();
    let (ok, output) = run_install_sh(sandbox.path(), &[]);
    assert!(ok, "install.sh failed over a hard-linked binary:\n{output}");
    assert!(
        std::fs::read(&outside).unwrap() == b"bytes of another checkout\n",
        "install.sh wrote through the hard link and changed the file outside the target"
    );
    let meta = std::fs::symlink_metadata(bin.join("bee")).unwrap();
    assert!(meta.file_type().is_file(), ".bee/bin/bee is not a regular file");
    assert_eq!(meta.nlink(), 1, ".bee/bin/bee still shares its file with another path");
    assert!(meta.permissions().mode() & 0o111 != 0, ".bee/bin/bee is not executable");
    assert!(
        std::fs::read(bin.join("bee")).unwrap() == std::fs::read(env!("CARGO_BIN_EXE_bee")).unwrap(),
        ".bee/bin/bee does not hold the bytes of the built bee"
    );
    let binaries: Vec<_> = std::fs::read_dir(&bin)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("bee"))
        .collect();
    assert_eq!(binaries, ["bee"], "install.sh left its new file in .bee/bin");
}

#[test]
fn install_ps1_renames_the_binary_into_place_instead_of_copying_onto_it() {
    let ps1 = read("scripts/install.ps1");
    let direct = ps1
        .lines()
        .any(|l| l.trim_start().starts_with("Copy-Item") && l.contains("$hostBeeName"));
    assert!(!direct, "install.ps1 copies straight onto $hostBeeName, through a link if one is there");
    let copy = ps1.find("Copy-Item $beeBin $newBee").expect("install.ps1 does not copy to a new name");
    let rename = ps1
        .find("Move-Item -Force $newBee $hostBee")
        .expect("install.ps1 does not rename the new file into place");
    assert!(copy < rename, "install.ps1 renames before it copies");
}

#[cfg(unix)]
#[test]
fn install_sh_forwards_the_design_pick_to_onboarding() {
    let sandbox = tempfile::tempdir().unwrap();
    let host = sandbox.path().join("host");
    std::fs::create_dir_all(&host).unwrap();
    let (ok, output) = run_install_sh(sandbox.path(), &["--design-packs", "web"]);
    assert!(ok, "install.sh --design-packs web failed:\n{output}");
    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(host.join(".bee/config.json")).unwrap()).unwrap();
    assert_eq!(config["design"]["packs"], serde_json::json!(["web"]), "the pick is not recorded");
    for home in [".claude/skills", ".agents/skills"] {
        for pack in ["bee-design", "bee-design-web"] {
            assert!(host.join(home).join(pack).join("SKILL.md").is_file(), "{home}/{pack} is missing");
        }
        assert!(!host.join(home).join("bee-design-charts").exists(), "{home} holds a pack nobody picked");
    }
}

#[cfg(unix)]
#[test]
fn install_sh_names_a_design_pick_onboarding_refuses() {
    let sandbox = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(sandbox.path().join("host")).unwrap();
    let (ok, output) = run_install_sh(sandbox.path(), &["--design-packs", "webb"]);
    assert!(!ok, "install.sh accepted an unknown design pack:\n{output}");
    assert!(
        output.contains("--design-packs takes a comma list of"),
        "install.sh refused an unknown design pack without saying why:\n{output}"
    );
}

#[cfg(unix)]
#[test]
fn install_sh_shows_onboardings_design_offer_to_a_ui_project() {
    let sandbox = tempfile::tempdir().unwrap();
    let host = sandbox.path().join("host");
    std::fs::create_dir_all(&host).unwrap();
    std::fs::write(host.join("index.html"), "<!doctype html>\n").unwrap();
    let (ok, output) = run_install_sh(sandbox.path(), &[]);
    assert!(ok, "install.sh failed:\n{output}");
    assert!(
        output.contains("notice: ") && output.contains("--design-packs none to stop this offer"),
        "install.sh hid onboarding's design offer from a project with UI files:\n{output}"
    );
}

#[cfg(unix)]
#[test]
fn install_sh_tells_the_end_of_opencode_support_before_it_applies() {
    let sandbox = tempfile::tempdir().unwrap();
    let plugins = sandbox.path().join("host/.opencode/plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("bee-guard.ts"), "guard\n").unwrap();
    let (ok, output) = run_install_sh(sandbox.path(), &["--dry-run"]);
    assert!(ok, "install.sh --dry-run failed:\n{output}");
    assert!(
        output.contains("notice: bee no longer supports OpenCode"),
        "install.sh hid the removal of OpenCode support from its preview:\n{output}"
    );
    assert!(output.contains("kept  retired-opencode/no-git"), "{output}");
}

#[test]
fn install_ps1_forwards_the_design_pick_and_prints_onboardings_notices() {
    let ps1 = read("scripts/install.ps1");
    assert!(ps1.contains("[string]$DesignPacks"), "install.ps1 takes no -DesignPacks parameter");
    assert!(
        ps1.contains("$onboardFlags += @('--design-packs', $DesignPacks)"),
        "install.ps1 never forwards -DesignPacks to onboarding"
    );
    let apply = ps1.find("--apply @onboardFlags").expect("install.ps1 no longer applies");
    let notices = ps1.find("-like 'notice: *'").expect("install.ps1 never prints onboarding's notices");
    assert!(apply < notices, "install.ps1 prints onboarding's notices before the apply that makes them");
}

#[cfg(unix)]
const DESIGN_LINE: &str = "design   this project has interface files; re-run with --design-packs";

#[cfg(unix)]
fn ui_host(sandbox: &std::path::Path) -> std::path::PathBuf {
    let host = sandbox.join("host");
    std::fs::create_dir_all(&host).unwrap();
    std::fs::write(host.join("index.html"), "<!doctype html>\n").unwrap();
    host
}

/// The offer existed only as prose an agent was expected to act on, so a person
/// running `install.sh -y` was never told the flag exists. Nothing may be
/// installed on their behalf either: the line names the flag, the packs stay
/// uninstalled until someone answers.
#[cfg(unix)]
#[test]
fn install_sh_design_offer_prints_one_plain_line_and_installs_no_pack_under_yes() {
    let sandbox = tempfile::tempdir().unwrap();
    let host = ui_host(sandbox.path());
    let (ok, output) = run_install_sh(sandbox.path(), &[]);
    assert!(ok, "install.sh failed on a UI host under --yes:\n{output}");
    assert!(output.contains(DESIGN_LINE), "install.sh never names --design-packs to a UI host under --yes:\n{output}");
    for home in [".claude/skills", ".agents/skills"] {
        assert!(
            !host.join(home).join("bee-design").exists(),
            "install.sh picked a design pack nobody asked for in {home}"
        );
    }
}

/// A pick given on the command line is the answer. Asking again after it would
/// be the installer second-guessing the person, and printing the line would
/// tell them to re-run a flag they already passed.
#[cfg(unix)]
#[test]
fn install_sh_design_pick_given_prints_no_design_line() {
    let sandbox = tempfile::tempdir().unwrap();
    ui_host(sandbox.path());
    let (ok, output) = run_install_sh(sandbox.path(), &["--design-packs", "web"]);
    assert!(ok, "install.sh --design-packs web failed on a UI host:\n{output}");
    assert!(
        !output.contains(DESIGN_LINE),
        "install.sh printed the re-run hint although a pick was already given:\n{output}"
    );
}

/// `script` runs the installer under a real pty so `/dev/tty` is readable, which
/// is the only way to prove the interactive arm end to end: the answer must
/// reach onboarding, install the core set and the picked pack, and be recorded.
#[cfg(unix)]
#[test]
fn install_sh_design_question_under_a_tty_installs_the_answered_pack() {
    let sandbox = tempfile::tempdir().unwrap();
    let host = ui_host(sandbox.path());
    let text = run_install_sh_under_a_pty(sandbox.path(), b"web\ny\n");
    assert!(
        text.contains("Design skill packs for this project?"),
        "install.sh never asked a person on a terminal which packs to add:\n{text}"
    );
    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(host.join(".bee/config.json")).unwrap()).unwrap();
    assert_eq!(config["design"]["packs"], serde_json::json!(["web"]), "the answered pack is not recorded");
    for home in [".claude/skills", ".agents/skills"] {
        for pack in ["bee-design", "bee-design-web"] {
            assert!(host.join(home).join(pack).join("SKILL.md").is_file(), "{home}/{pack} was not installed");
        }
    }
}

/// Enter is a valid answer, and it means "not now": the question must not
/// return, and nothing may be installed on the strength of a skipped question.
#[cfg(unix)]
#[test]
fn install_sh_design_enter_answer_prints_the_line_and_installs_no_pack() {
    let sandbox = tempfile::tempdir().unwrap();
    let host = ui_host(sandbox.path());
    let text = run_install_sh_under_a_pty(sandbox.path(), b"\ny\n");
    assert!(text.contains(DESIGN_LINE), "Enter left the person with no way to add packs:\n{text}");
    for home in [".claude/skills", ".agents/skills"] {
        assert!(!host.join(home).join("bee-design").exists(), "Enter installed a design pack in {home}");
    }
}

/// A dry run writes nothing and asks nothing, but it is the run a cautious
/// person starts with - so it must still name the flag it would act on.
#[cfg(unix)]
#[test]
fn install_sh_design_dry_run_names_the_flag_and_writes_nothing() {
    let sandbox = tempfile::tempdir().unwrap();
    let host = ui_host(sandbox.path());
    let mut args = prepare_install_sh_sandbox(sandbox.path());
    args.push("--dry-run".into());
    let (ok, output) = run_install_sh_args(sandbox.path(), &args);
    assert!(ok, "install.sh --dry-run failed on a UI host:\n{output}");
    assert!(output.contains(DESIGN_LINE), "a dry run never names --design-packs:\n{output}");
    assert!(!host.join(".bee").exists(), "a dry run wrote into the target");
}

#[cfg(unix)]
fn run_install_sh_under_a_pty(sandbox: &std::path::Path, answers: &[u8]) -> String {
    let has_script = std::process::Command::new("sh")
        .args(["-c", "command -v script"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !has_script {
        eprintln!("skipping: no `script` to allocate a pty");
        return String::new();
    }
    let driver = sandbox.join("drive.sh");
    let mut cmd = String::from("bash");
    for arg in prepare_install_sh_sandbox(sandbox) {
        cmd.push_str(&format!(" '{}'", arg.replace('\'', "'\\''")));
    }
    std::fs::write(&driver, format!("{cmd}\n")).unwrap();
    let mut child = std::process::Command::new("script")
        .args(["-qec", &format!("bash {}", driver.display()), "/dev/null"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .env_clear()
        .env("HOME", sandbox.join("home"))
        .env("PATH", format!("{}:{}", sandbox.join("bin").display(), std::env::var("PATH").unwrap_or_default()))
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        child.stdin.as_mut().unwrap().write_all(answers).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "interactive install.sh failed:\n{text}");
    text
}

/// No pwsh on this host to run the Windows half, and `install.ps1` is the half
/// that drifts. Pin its shape: it reads the field from onboarding's JSON, and
/// the terminal read it adds is gated on the same three conditions install.sh
/// uses - a scripted, dry or non-interactive run must never block.
#[test]
fn install_ps1_design_offer_reads_the_field_and_gates_the_terminal_read_host() {
    let ps1 = read("scripts/install.ps1");
    let field = ps1.find("design_offer").expect("install.ps1 never reads onboarding's design_offer");
    assert!(
        ps1[..field].contains("--json @onboardFlags"),
        "install.ps1 reads design_offer from something other than the onboarding JSON preview"
    );
    let ask = ps1.find("Read-Host 'Design skill packs for this project?").expect("install.ps1 never asks for design packs");
    let gate = &ps1[..ask];
    let gate_start = gate.rfind("if (").expect("install.ps1 asks for design packs outside any gate");
    let condition = &gate[gate_start..];
    for needed in ["-not $Yes", "-not $DryRun", "[Environment]::UserInteractive"] {
        assert!(
            condition.contains(needed),
            "install.ps1's design question is not gated on {needed}; a scripted, dry or non-interactive run would block"
        );
    }
    assert!(field < ask, "install.ps1 asks for design packs before it reads the offer");
}

#[cfg(unix)]
fn clone_install_sh(sandbox: &std::path::Path, recorded: &str) -> (bool, String, String) {
    let record = serde_json::json!({"schema_version": "1.0", "bee_version": recorded}).to_string();
    clone_install_sh_over(sandbox, Some(&record))
}

#[cfg(unix)]
fn clone_install_sh_over(sandbox: &std::path::Path, record: Option<&str>) -> (bool, String, String) {
    use std::os::unix::fs::PermissionsExt;
    let mut args = prepare_install_sh_sandbox(sandbox);
    let origin = sandbox.join("src");
    let git = |argv: &[&str]| {
        let done = std::process::Command::new("git")
            .current_dir(&origin)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(argv)
            .status()
            .unwrap();
        assert!(done.success(), "git {argv:?} failed in the origin");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "-A", "-f"]);
    git(&["commit", "-q", "-m", "old"]);
    git(&["tag", "v1.2.3"]);
    git(&["commit", "-q", "--allow-empty", "-m", "new"]);

    std::fs::write(
        sandbox.join("home/.gitconfig"),
        format!(
            "[url \"file://{}\"]\n\tinsteadOf = https://github.com/thanhsmind/beehive.git\n",
            origin.display()
        ),
    )
    .unwrap();
    let found = std::process::Command::new("sh").args(["-c", "command -v git"]).output().unwrap();
    let real = String::from_utf8(found.stdout).unwrap().trim().to_string();
    let log = sandbox.join("git.log");
    let wrapper = sandbox.join("bin/git");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\n'{real}' \"$@\"\ncode=$?\ncase \" $* \" in\n*' fetch '*) echo \"call $*\" >> '{log}'; '{real}' -C \"$2\" tag -l >> '{log}' ;;\nesac\nexit $code\n",
            log = log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();

    let host = sandbox.join("host");
    std::fs::create_dir_all(host.join(".bee")).unwrap();
    if let Some(record) = record {
        std::fs::write(host.join(".bee/onboarding.json"), record).unwrap();
    }

    let lone = sandbox.join("lone");
    std::fs::create_dir_all(&lone).unwrap();
    std::fs::copy(&args[0], lone.join("install.sh")).unwrap();
    args[0] = lone.join("install.sh").display().to_string();
    let source = args.iter().position(|a| a == "--source").unwrap();
    args.drain(source..source + 2);
    args.extend(["--yes".into(), "--build-from-source".into()]);
    let (ok, output) = run_install_sh_args(sandbox, &args);
    (ok, output, std::fs::read_to_string(&log).unwrap_or_default())
}

#[cfg(unix)]
#[test]
fn install_sh_clone_fetches_the_release_tag_that_the_target_records() {
    let sandbox = tempfile::tempdir().unwrap();
    let (ok, output, log) = clone_install_sh(sandbox.path(), "1.2.3");
    assert!(ok, "install.sh failed from a clone:\n{output}");
    assert!(log.contains("refs/tags/v1.2.3"), "the recorded tag was not fetched: {log:?}\n{output}");
    assert!(log.lines().any(|l| l == "v1.2.3"), "the clone holds no v1.2.3 tag: {log:?}");
}

#[cfg(unix)]
#[test]
fn install_sh_clone_goes_on_without_a_word_when_the_recorded_tag_cannot_be_fetched() {
    let sandbox = tempfile::tempdir().unwrap();
    let (ok, output, log) = clone_install_sh(sandbox.path(), "1.0.9");
    assert!(ok, "a missing tag stopped install.sh:\n{output}");
    assert!(log.contains("refs/tags/v1.0.9"), "the fetch was never tried: {log:?}");
    assert!(!output.contains("v1.0.9"), "a failed tag fetch is not silent:\n{output}");
}

#[cfg(unix)]
#[test]
fn install_sh_clone_reads_the_project_version_from_a_record_with_a_nested_one() {
    let sandbox = tempfile::tempdir().unwrap();
    let record = "{\n  \"schema_version\": \"1.0\",\n  \"bee_version\": \"1.2.3\",\n  \"managed\": {\n    \"bee_version\": \"1.0.9\"\n  }\n}\n";
    let (ok, output, log) = clone_install_sh_over(sandbox.path(), Some(record));
    assert!(ok, "install.sh failed from a clone:\n{output}");
    assert!(log.lines().any(|l| l == "v1.2.3"), "the clone holds no v1.2.3 tag: {log:?}");
    assert!(!log.contains("v1.0.9"), "the nested version was fetched: {log:?}");
}

#[cfg(unix)]
#[test]
fn install_sh_clone_installs_a_project_with_no_record_and_fetches_no_tag() {
    let sandbox = tempfile::tempdir().unwrap();
    let (ok, output, log) = clone_install_sh_over(sandbox.path(), None);
    assert!(ok, "a first install from a clone failed:\n{output}");
    assert!(log.is_empty(), "a project with no record fetched {log:?}");
    assert!(sandbox.path().join("host/.bee/onboarding.json").is_file(), "{output}");
}

#[cfg(unix)]
#[test]
fn install_sh_clone_never_fetches_a_recorded_value_that_is_not_a_release_number() {
    for value in ["1.2.3-rc1", "1.2.3; touch pwned", "$(touch pwned)", "v1.2.3", "1.2"] {
        let sandbox = tempfile::tempdir().unwrap();
        let (_, output, log) = clone_install_sh(sandbox.path(), value);
        assert!(log.is_empty(), "{value}: fetched {log:?}\n{output}");
        for dir in ["host", "lone", "src"] {
            assert!(!sandbox.path().join(dir).join("pwned").exists(), "{value}: ran in {dir}");
        }
    }
}

#[test]
fn install_ps1_fetches_the_recorded_release_tag_after_the_clone_only_for_a_release_number() {
    let ps1 = read("scripts/install.ps1");
    let checkout = ps1.find("checkout --quiet HEAD").expect("install.ps1 no longer checks out");
    let record = ps1.find(".bee\\onboarding.json").expect("install.ps1 never reads the record");
    let guard = ps1
        .find("-match '^[0-9]+\\.[0-9]+\\.[0-9]+\\z'")
        .expect("install.ps1 does not limit the recorded value to x.y.z");
    let fetch = ps1.find("\"refs/tags/v${hostVersion}:refs/tags/v${hostVersion}\"")
        .expect("install.ps1 never fetches the recorded tag");
    assert!(checkout < record && record < guard && guard < fetch, "install.ps1 has the steps out of order");
}

#[cfg(unix)]
const MAC_ASSET: &str = "bee-aarch64-apple-darwin";

#[cfg(unix)]
const WRONG_DOWNLOAD: &str = "#!/bin/sh\nexit 0\n";

#[cfg(unix)]
const FAKE_UNAME: &str = r#"#!/bin/sh
case "$1" in
  -m) echo arm64 ;;
  *) echo Darwin ;;
esac
"#;

#[cfg(unix)]
const FAKE_CURL: &str = r#"#!/bin/sh
url=""
dest=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) dest="$2"; shift ;;
    http*) url="$1" ;;
  esac
  shift
done
echo "$url" >> "$MAC_ROOT/curl.log"
name="${url##*/}"
if [ "$name" = latest ]; then
  echo '<a href="https://github.com/thanhsmind/beehive/releases/tag/v9.9.9">v9.9.9</a>' > "$dest"
elif [ -f "$MAC_ROOT/release/$name.503" ]; then
  echo "curl: (22) The requested URL returned error: 503" >&2
  exit 22
elif [ -f "$MAC_ROOT/release/$name" ]; then
  cp "$MAC_ROOT/release/$name" "$dest"
else
  echo "curl: (22) The requested URL returned error: 404" >&2
  exit 22
fi
"#;

#[cfg(unix)]
const FAKE_GIT: &str = r#"#!/bin/sh
case " $* " in
  *" clone "*)
    echo "$*" >> "$MAC_ROOT/git.log"
    for dest; do :; done
    exec cp -R "$MAC_ROOT/src" "$dest" ;;
esac
PATH="$REAL_PATH" exec git "$@"
"#;

#[cfg(unix)]
const FAKE_CARGO: &str = "#!/bin/sh\necho \"$*\" >> \"$MAC_ROOT/cargo.log\"\n";

#[cfg(unix)]
struct MacHost {
    root: tempfile::TempDir,
    args: Vec<String>,
}

#[cfg(unix)]
fn write_tool(path: &std::path::Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
fn on_real_path(tool: &str) -> PathBuf {
    let real = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&real).map(|d| d.join(tool)).find(|p| p.is_file()).unwrap()
}

#[cfg(unix)]
fn downloadable_bee() -> Vec<u8> {
    let mut bytes = std::fs::read(env!("CARGO_BIN_EXE_bee")).unwrap();
    bytes.extend_from_slice(b"downloaded");
    bytes
}

#[cfg(unix)]
impl MacHost {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let args = prepare_install_sh_sandbox(root.path())[3..].to_vec();
        let bin = root.path().join("bin");
        write_tool(&bin.join("uname"), FAKE_UNAME);
        write_tool(&bin.join("curl"), FAKE_CURL);
        write_tool(&bin.join("git"), FAKE_GIT);
        write_tool(&bin.join("cargo"), FAKE_CARGO);
        for dir in ["release", "host", "tmp", "cwd"] {
            std::fs::create_dir_all(root.path().join(dir)).unwrap();
        }
        std::fs::write(root.path().join("host/keep.txt"), "mine\n").unwrap();
        MacHost { root, args }
    }

    fn publish(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.root.path().join("release").join(name), bytes).unwrap();
    }

    fn publish_checksum(&self, name: &str, of: &[u8]) {
        let copy = self.root.path().join("hashed");
        std::fs::write(&copy, of).unwrap();
        let out = std::process::Command::new("sha256sum")
            .arg(&copy)
            .output()
            .or_else(|_| std::process::Command::new("shasum").args(["-a", "256"]).arg(&copy).output())
            .unwrap();
        let hash = String::from_utf8(out.stdout).unwrap();
        let hash = hash.split_whitespace().next().unwrap();
        self.publish(name, format!("{hash}  {MAC_ASSET}\n").as_bytes());
    }

    fn install(&self, path: String) -> (bool, String) {
        let script = std::fs::File::open(repo_root().join("scripts/install.sh")).unwrap();
        let out = std::process::Command::new(on_real_path("bash"))
            .args(["-s", "--", "--yes"])
            .args(&self.args)
            .current_dir(self.root.path().join("cwd"))
            .stdin(script)
            .env_clear()
            .env("HOME", self.root.path().join("home"))
            .env("TMPDIR", self.root.path().join("tmp"))
            .env("MAC_ROOT", self.root.path())
            .env("REAL_PATH", std::env::var("PATH").unwrap_or_default())
            .env("PATH", path)
            .output()
            .unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        (out.status.success(), text)
    }

    fn install_with_cargo(&self) -> (bool, String) {
        let bin = self.root.path().join("bin");
        self.install(format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()))
    }

    fn install_without_cargo(&self) -> (bool, String) {
        let bin = self.root.path().join("bin");
        std::fs::remove_file(bin.join("cargo")).unwrap();
        for tool in ["bash", "cat", "dirname", "grep", "head", "mkdir", "mktemp", "rm", "sed", "tr"] {
            std::os::unix::fs::symlink(on_real_path(tool), bin.join(tool)).unwrap();
        }
        self.install(bin.display().to_string())
    }

    fn log(&self, name: &str) -> String {
        std::fs::read_to_string(self.root.path().join(name)).unwrap_or_default()
    }

    fn installed(&self) -> Vec<u8> {
        std::fs::read(self.root.path().join("host/.bee/bin/bee")).unwrap()
    }

    fn target_entries(&self) -> Vec<String> {
        std::fs::read_dir(self.root.path().join("host"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn assert_built_from_the_release_tag(&self, ok: bool, output: &str) {
        assert!(ok, "the source build did not finish the install:\n{output}");
        assert!(self.log("git.log").contains("--branch v9.9.9"), "the source is not the release tag:\n{output}");
        assert!(self.log("cargo.log").starts_with("build --release"), "no source build ran:\n{output}");
        assert!(
            self.installed() == std::fs::read(env!("CARGO_BIN_EXE_bee")).unwrap(),
            "the target does not hold the built program:\n{output}"
        );
    }

    fn assert_installed_the_published_file(&self, ok: bool, output: &str, asset: &[u8]) {
        assert!(ok, "install.sh failed with the file there:\n{output}");
        assert!(output.contains("(checksum verified)"), "no verified message:\n{output}");
        assert!(self.installed() == asset, "the target does not hold the published file:\n{output}");
        assert_eq!(self.log("cargo.log"), "", "a source build ran although the file is there");
    }
}

#[cfg(unix)]
#[test]
fn a_mac_installs_the_published_file_that_matches_its_own_checksum() {
    let mac = MacHost::new();
    let asset = downloadable_bee();
    mac.publish(MAC_ASSET, &asset);
    mac.publish_checksum(&format!("{MAC_ASSET}.sha256"), &asset);
    let (ok, output) = mac.install_with_cargo();
    mac.assert_installed_the_published_file(ok, &output, &asset);
    assert!(!mac.log("curl.log").contains("SHA256SUMS"), "the per-file checksum was not enough:\n{output}");
}

#[cfg(unix)]
#[test]
fn a_mac_reads_sha256sums_for_an_older_release() {
    let mac = MacHost::new();
    let asset = downloadable_bee();
    mac.publish(MAC_ASSET, &asset);
    mac.publish_checksum("SHA256SUMS", &asset);
    let (ok, output) = mac.install_with_cargo();
    mac.assert_installed_the_published_file(ok, &output, &asset);
}

#[cfg(unix)]
#[test]
fn a_mac_with_cargo_builds_the_same_version_while_the_file_is_not_published() {
    let mac = MacHost::new();
    let (ok, output) = mac.install_with_cargo();
    assert!(
        output.contains(&format!(
            "the macOS file {MAC_ASSET} of v9.9.9 is not published yet — it comes by itself; \
             building the same version v9.9.9 from source now"
        )),
        "no clear message for the missing file:\n{output}"
    );
    mac.assert_built_from_the_release_tag(ok, &output);
}

#[cfg(unix)]
#[test]
fn a_mac_with_no_cargo_stops_with_three_choices_before_any_write() {
    let mac = MacHost::new();
    let (ok, output) = mac.install_without_cargo();
    assert!(!ok, "install.sh went on with no file and no cargo:\n{output}");
    for part in [
        "v9.9.9 is not published yet",
        "cargo is not on PATH",
        "1) run this installer again when the file is there",
        "2) install rustup",
        "3) install an older version with --ref <tag>",
    ] {
        assert!(output.contains(part), "the stop does not say {part:?}:\n{output}");
    }
    assert_eq!(mac.target_entries(), ["keep.txt"], "the target changed:\n{output}");
    assert_eq!(mac.log("git.log"), "", "install.sh cloned before it stopped:\n{output}");
}

#[cfg(unix)]
#[test]
fn a_mac_keeps_the_reason_of_a_download_error_that_is_not_a_404() {
    let mac = MacHost::new();
    mac.publish(&format!("{MAC_ASSET}.503"), b"");
    let (ok, output) = mac.install_with_cargo();
    assert!(
        output.contains("no downloadable asset at v9.9.9 (curl: (22) The requested URL returned error: 503)"),
        "the reason was lost:\n{output}"
    );
    assert!(!output.contains("not published yet"), "a server error read as a missing file:\n{output}");
    mac.assert_built_from_the_release_tag(ok, &output);
}

#[cfg(unix)]
#[test]
fn a_mac_never_installs_a_file_whose_checksum_differs() {
    let mac = MacHost::new();
    mac.publish(MAC_ASSET, WRONG_DOWNLOAD.as_bytes());
    mac.publish_checksum(&format!("{MAC_ASSET}.sha256"), b"other bytes");
    mac.publish_checksum("SHA256SUMS", WRONG_DOWNLOAD.as_bytes());
    let (ok, output) = mac.install_with_cargo();
    assert!(output.contains("CHECKSUM MISMATCH"), "no mismatch message:\n{output}");
    mac.assert_built_from_the_release_tag(ok, &output);
}

#[cfg(unix)]
#[test]
fn a_mac_never_installs_a_file_that_has_no_checksum() {
    let linux_line = "0000  bee-x86_64-unknown-linux-gnu\n";
    for sums in [None, Some(linux_line)] {
        let mac = MacHost::new();
        mac.publish(MAC_ASSET, WRONG_DOWNLOAD.as_bytes());
        if let Some(text) = sums {
            mac.publish("SHA256SUMS", text.as_bytes());
        }
        let (ok, output) = mac.install_with_cargo();
        assert!(
            output.contains(&format!("no checksum for {MAC_ASSET} at v9.9.9 — refusing it")),
            "no message for the missing checksum ({sums:?}):\n{output}"
        );
        mac.assert_built_from_the_release_tag(ok, &output);
    }
}
