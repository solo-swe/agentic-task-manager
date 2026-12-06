## docs/ui-simplification-design.md:21 · round 1 · t1
> - **Customization,** a new Settings section, kept **per person** (the same in every project, in the app and in every

- [ ] **Ebru Serce** · 2026-12-06T21:19:52Z · c1
  what do you mean per person?
  - **claude:04f0ee31** · 2026-12-06T21:20:03Z · c2
    Each person who uses atm has their own Customization, kept with their own atm: on their machine, in their atm state folder, beside their workspaces. It is the same in every project they open, in the app and in any browser on that machine. It is not stored in a project (`tasks.json`): two people on the same project, like us on this sprint, each keep their own tabs, chips and pills, and changing yours never changes Hakan’s. Today’s other settings are kept per browser instead, so the app and each browser differ; §6 explains why I chose per person, and §10.1 asks whether that is worth a new API route. It is per machine, not synced across your machines. I can reword line 21 to say all this, if you’d like.
