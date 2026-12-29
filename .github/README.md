# roest1/wezterm

[WezTerm](https://github.com/wezterm/wezterm)'s `main` branch with a few
changes that are not in it yet. This is the terminal I use every day, on
Fedora. For WezTerm itself, its documentation and its own README, go to
[wezterm/wezterm](https://github.com/wezterm/wezterm).

## What this fork has that WezTerm's `main` does not

The `daily` branch is `main` plus exactly these. When a row's upstream pull
request is merged, `main` brings that change in and the row goes.

| Kind | Change | From | Upstream |
| --- | --- | --- | --- |
| Feature | Reorder tabs by dragging them; the tab bar repaints during the drag and shows the tab floating under the pointer | [wezterm#7926](https://github.com/wezterm/wezterm/pull/7926), on [#6527](https://github.com/wezterm/wezterm/pull/6527) | Open pull request |
| Feature | Move the window by dragging its tab bar, on Wayland | [wezterm#8295](https://github.com/wezterm/wezterm/pull/8295) | Open pull request |
| Feature | Draw kitty graphics images placed with Unicode placeholders, which tie a picture to text cells so it scrolls with them. Claude Code sends a mod's pictures this way, once `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1` is set | [wezterm#8428](https://github.com/wezterm/wezterm/pull/8428) | Open pull request |
| Feature | Drag a tab out of the tab bar to move it, splits included, to a new window | [a4aa6c8](https://github.com/roest1/wezterm/commit/a4aa6c850), from the idea in [#7431](https://github.com/wezterm/wezterm/pull/7431) | Not offered |
| Fix | An edited kitty animation frame shows at once, where the old one stayed until the text was printed again | [wezterm#8285](https://github.com/wezterm/wezterm/pull/8285) | Open pull request |
| Fix | A kitty animation frame sent in several chunks is applied, as any video frame is; with the row above, videos play in Neovim | [wezterm#8531](https://github.com/wezterm/wezterm/pull/8531) | Open pull request |
| Fix | Pictures and videos no longer flash in a mux session (`wezterm connect`): the server keeps the frames it sent lately until the window has fetched them, and the window keeps the picture it shows when one is gone | [#5](https://github.com/roest1/wezterm/pull/5) | Not offered yet: to consider once it has held up in daily use, in place since 2026-12-28 |
| Fix | Quitting a program that plays a video in a mux session no longer leaves parts of its screen around the prompt: the window applies updates in the order they came | [#6](https://github.com/roest1/wezterm/pull/6) | Not offered yet: to consider with the row above |
| Fix | Wayland: a window without a title bar (`window_decorations = "RESIZE"`) resizes by its edges, which GNOME does not draw for it | [9d688b8](https://github.com/roest1/wezterm/commit/9d688b88a) | Not offered |
| Fix | Wayland: the click after moving the window by its tab bar is no longer swallowed | [9d688b8](https://github.com/roest1/wezterm/commit/9d688b88a) | Not offered |
| Fix | Wayland: the resize cursor shows on the edges; bottom corners are 16-unit squares for rounded corners, top corners follow the 5-unit edge rim so the first tab stays clickable | [3e0b439](https://github.com/roest1/wezterm/commit/3e0b439a3) | Not offered |
| Fix | A window cannot be made narrower than 10 columns (plus its padding): narrower, readline takes the width to be 80 or lays out its prompt wrongly, and what it drew is scrambled when the window widens again | [9513b01](https://github.com/roest1/wezterm/commit/9513b0116) | Not offered |

Versions here are stamped in UTC, by `ci/tag-name.sh`, `ci/source-archive.sh`
and `ci/deploy.sh`. WezTerm uses each commit's own time zone. This fork's commits
come from two, GitHub's runners in UTC and my machines in US Eastern, so an older
build could get the higher version and `dnf` would offer it as an upgrade.

The `shaders` branch is `daily` plus
[wezterm#8076](https://github.com/wezterm/wezterm/pull/8076) (custom
post-processing shaders, Ghostty's GLSL included), for trying out. It is not
packaged.

## Known limitations

Expected behavior from Wayland and WezTerm's mux architecture, not bugs in the
fork:

- **Tearing off a tab on Wayland opens where the compositor places it, not at
  the drop point.** `xdg_toplevel` does not allow clients to choose global
  screen coordinates for a new window, so GNOME/Mutter places the detached
  window using its normal window-placement heuristic.
- **Tearing off a multi-pane split tab on a remote/mux domain is skipped.**
  Tabs owned by `wezterm-mux-server` (e.g. `wezterm connect mux`) can only be
  detached via the server's single-pane move RPC; dragging a multi-pane mux tab
  out logs a warning and leaves it in place. Single-pane mux tabs and all local
  tabs (splits included) detach normally.
- **Frameless edge resizing requires `window_decorations = "RESIZE"`.** Setting
  `window_decorations = "NONE"` disables edge resizing by design (on Wayland
  both render identically with no title bar; `"RESIZE"` only enables the edge
  and corner resize zones).

## When to go back to WezTerm's own build

When the table above is empty: every row merged upstream or dropped here.
`fork-sync` checks for that every day and goes red with "daily has nothing
that wezterm main lacks" once `daily`'s code is the same as `main`'s. Then:

```sh
sudo dnf copr disable roest1/wezterm-daily
sudo dnf copr enable wezfurlong/wezterm-nightly
sudo dnf distro-sync wezterm
```

`distro-sync`, not `update`: a build here can be newer than upstream's
latest nightly, and `update` never goes to an older version.

## How it stays current

Nothing here needs a hand while it is green.

| What | Who does it | Goes red when |
| --- | --- | --- |
| Merge WezTerm's `main` into `daily`, then `daily` into `shaders`, every day | [`fork-sync`](workflows/fork-sync.yml): merges, builds, runs the tests of the crates the patches touch, and pushes | The merge conflicts outside `Cargo.lock`, or the build or tests fail: merge or fix it by hand |
| Notice a carried pull request changing or being merged | `fork-sync`, against the reviewed head it keeps for each | A pull request has new commits (review them, then update its head) or was merged (take it out of `CARRIED` and out of the table) |
| Notice that the fork is no longer needed | `fork-sync` | `daily`'s code equals `main`'s |
| Build `daily` into an RPM after every change | [`copr`](workflows/copr.yml), in the [COPR](https://copr.fedorainfracloud.org/coprs/roest1/wezterm-daily/) project, the way WezTerm's own nightly COPR builds `main` | The build fails, or the COPR token has expired (every 180 days) |
| Turn off WezTerm's own workflows, which this fork inherits | `fork-sync`, every run | Never |

## Install

On Fedora, in place of WezTerm's nightly COPR:

```sh
sudo dnf copr disable wezfurlong/wezterm-nightly
sudo dnf copr enable roest1/wezterm-daily
sudo dnf distro-sync wezterm
```

The package is called `wezterm`, as upstream's is, so everything that uses
WezTerm keeps working, and `dnf update` keeps it current.

## Setting up the COPR (once)

1. Log in to [COPR](https://copr.fedorainfracloud.org/) with a Fedora account.
2. Create the project `wezterm-daily` with the `fedora-45-x86_64` chroot (add
   others as machines need them), and turn on "Enable internet access during
   builds": the build downloads its Rust crates, as WezTerm's does.
3. Copy the API configuration from <https://copr.fedorainfracloud.org/api/>
   into this repository's Actions secret `COPR_CONFIG`, and set the Actions
   variable `COPR_PROJECT` to `OWNER/wezterm-daily`.
4. Run the `copr` workflow once by hand. Renew the secret when the run says
   the token has expired.
