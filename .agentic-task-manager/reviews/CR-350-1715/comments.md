## README.md:174-175 · round 1 · t1
> 4. **Let the agents work.** `/atm-do-task` does one task, and `/atm-loop-tasks` works through all of them. Watch
>    tasks move on the dashboard as the agent goes. It asks for you when it needs a review or a decision. You can also

- [x] **Hakan Serce** · 2026-12-13T03:53:04Z · c1
  Good, now we are only missing the final step, where they will need to open either the webapp (if they only have atm installed) or the desktop app (if they installed the atm-app).
  - **claude:04883633** · 2026-12-13T03:53:45Z · c2
    Added as step 5 of *Your first project* (ec2d636): open the dashboard. With the `atm` command only, `/atm-serve --open` in the harness (or `atm service --open` in a terminal) opens it in the browser. With the desktop app, open Agentic Task Manager, where the project is already listed. Both quick starts' step 3 now say that the first project's last step opens the dashboard, instead of repeating it.
