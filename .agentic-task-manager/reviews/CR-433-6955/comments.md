## docs/compmd-guards-removal.md:50-51 · round 1 · t1
> - **The top-level window:** the guard is also the only thing keeping the window itself on the app's page. Without it, a
>   navigation of the window to a web page would load that page in the app's window. What could navigate the window:

- [x] **Hakan Serce** · 2026-12-16T09:27:26Z · c1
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
    - **Hakan Serce** · 2026-12-16T19:56:09Z · c3
      we need to build the guard to not send main-frame to anywhere other than app's own.
      - **claude:04883633** · 2026-12-16T19:58:33Z · c4
        Done in round 3: the main frame stays on the app's page, and atm leaves frames alone. CompMD's `frame-src` decides where frames go. The provider list from round 2 is gone. Each platform builds the main-frame check where it knows the frame:

        - **Windows:** wry already wires `on_navigation` to WebView2's `NavigationStarting`, which fires for the main frame only, so today's rule already is the main-frame guard. Nothing to build; I'll check it in the VM.
        - **Linux:** WebKitGTK's navigation decision doesn't say which frame it is for, but its response decision does (`is_main_frame_main_resource`, WebKitGTK 2.40). atm connects a `decide-policy` handler through `with_webview` that refuses a main-frame response off the app's page, so nothing of that page loads or runs. `on_navigation` then lets frames through. The cost is a WebKitGTK floor of 2.40.
        - **macOS:** WebKit gives the frame (`targetFrame.isMainFrame`, `isForMainFrame`), but wry's delegate doesn't pass it on. Either we wrap the delegate in one of atm's that forwards everything else to wry's, or we get wry to add a main-frame flag to the handler (a PR upstream, which would replace the code on all three platforms). Until then, macOS keeps today's strict rule.

        The implementation plan now has the Linux and Windows guard as one task and macOS as another.
