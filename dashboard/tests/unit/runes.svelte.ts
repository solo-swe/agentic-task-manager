/** `make` run inside an effect root, as a component would; what it made, and what ends the root */
export function inRoot<T>(make: () => T): { made: T; stop: () => void } {
  let made!: T;
  const stop = $effect.root(() => {
    made = make();
  });
  return { made, stop };
}

/** `value` as deep state: a fake whose changes the module's effects see */
export function reactive<T extends object>(value: T): T {
  const state = $state(value);
  return state;
}
