## docs/compmd-guards-removal.md:50-51 · round 1 · t1
> - **The top-level window:** the guard is also the only thing keeping the window itself on the app's page. Without it, a
>   navigation of the window to a web page would load that page in the app's window. What could navigate the window:

- [ ] **Hakan Serce** · 2026-12-16T09:27:26Z · c1
  this is unacceptable. what is the proper way to do this so that compmd can do whatever it needs, while not allowing this kinds of behavior?
  - **claude:04883633** · 2026-12-16T09:31:58Z · c2
    Agreed. Opening the guard wide was the wrong answer. Section 1 is rewritten in round 2.

    **The proper way: CompMD's own policy decides where a frame goes.** The bundle the app ships has, in its manifest's policy, each pack's `network`: the origins its frames may reach. For atm's config, that is the seven embed providers (`www.youtube-nocookie.com`, `open.spotify.com`, `player.vimeo.com`, …). `build.rs` reads them from the bundle, and `may_load` allows exactly those origins, on top of the app's own.
    - **What it allows:** the players draw.
    - **What it refuses:** any other web page, and `file:`, `data:`, `javascript:` and `blob:`, in frames and in the window alike.
    - **It isn't a list of atm's own.** It changes when `compmd.config.json` or a CompMD release changes the packs.

    **Why not a frame-only rule.** I checked wry 0.57.1's source and the vendors' docs:
    - The navigation hook gets only the URL, never the frame, on every platform.
    - **Windows** wires it to `NavigationStarting`, which is the main frame's only. So on Windows the players likely already draw, and the window is still guarded. That's to be checked in the VM.
    - **Linux, and likely macOS,** pass frames' navigations too, as ATM-1017's log shows.

    A main-frame-only rule would need a native policy per platform, or a change to wry. The doc lists that as a later option.

    **What's left:** the window could still be sent to one of those seven embed pages. Only atm's own page script could do it: pack code and provider pages have no `allow-top-navigation`, and links go to the browser. Such a page would get no commands (guard 4).
